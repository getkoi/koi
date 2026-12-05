//! Output sanitizing at the Tori boundary.
//!
//! [`sanitize`] is pure text-in/text-out: it strips terminal control sequences
//! (CSI, OSC, DCS/APC/PM/SOS, two-byte and nF escapes, C1 controls and stray C0
//! controls), keeping `\n` and `\t`, so agent text can never drive the
//! developer's terminal or pollute a CI log. It is deterministic.
//!
//! It does **not** filter content: koi does not look for or mask secrets in what
//! the agent says or writes (see `crates/tori/SECURITY.md`).

/// Strip terminal control sequences from `text` (see the module docs).
pub fn sanitize(text: &str) -> String {
    strip_controls(text)
}

/// Byte index up to which a *streamed* buffer can be sanitized and emitted now;
/// the rest is held for the next chunk. Only an escape sequence that runs to the
/// end of `buf` without terminating is held, so a sequence split across chunks
/// is stripped whole and never reaches a terminal.
///
/// When the held tail would exceed `max_hold` bytes, everything is released (and
/// the unterminated sequence is stripped to the end of `buf`).
pub fn stream_cut(buf: &str, max_hold: usize) -> usize {
    match incomplete_escape_start(buf) {
        Some(esc) if buf.len() - esc <= max_hold => esc,
        _ => buf.len(),
    }
}

// ── control sequences ─────────────────────────────────────────────────────────

const ESC: char = '\u{1b}';
const BEL: char = '\u{07}';

/// Remove terminal control sequences; keep `\n` and `\t`. `\r\n` becomes `\n`
/// and a lone `\r` becomes `\n` so progress-bar overwrites stay readable.
fn strip_controls(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut it = text.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '\n' | '\t' => out.push(c),
            '\r' => {
                if it.peek() != Some(&'\n') {
                    out.push('\n');
                }
            }
            ESC => match it.peek().copied() {
                Some('[') => {
                    it.next();
                    skip_csi(&mut it);
                }
                Some(']' | 'P' | '_' | '^' | 'X') => {
                    it.next();
                    skip_string(&mut it);
                }
                Some(n) if (' '..='/').contains(&n) => {
                    // nF escape (`ESC ( B`): intermediates, then one final byte.
                    while it.peek().is_some_and(|c| (' '..='/').contains(c)) {
                        it.next();
                    }
                    if it.peek().is_some_and(|c| ('0'..='~').contains(c)) {
                        it.next();
                    }
                }
                Some(n) if ('0'..='~').contains(&n) => {
                    it.next();
                }
                _ => {}
            },
            '\u{9b}' => skip_csi(&mut it),
            '\u{9d}' | '\u{90}' | '\u{9e}' | '\u{9f}' | '\u{98}' => skip_string(&mut it),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

/// CSI body: parameter/intermediate bytes, then one final byte. Stops (without
/// consuming) at anything else, so a malformed sequence never eats a newline.
fn skip_csi(it: &mut std::iter::Peekable<std::str::Chars<'_>>) {
    while let Some(&c) = it.peek() {
        if ('\u{20}'..='\u{3f}').contains(&c) {
            it.next();
        } else {
            if ('\u{40}'..='\u{7e}').contains(&c) {
                it.next();
            }
            return;
        }
    }
}

/// OSC/DCS/APC/PM/SOS body: up to BEL, ST (`ESC \` or U+009C), or a newline
/// (kept for the caller).
fn skip_string(it: &mut std::iter::Peekable<std::str::Chars<'_>>) {
    while let Some(&c) = it.peek() {
        match c {
            BEL | '\u{9c}' => {
                it.next();
                return;
            }
            '\n' => return,
            ESC => {
                it.next();
                if it.peek() == Some(&'\\') {
                    it.next();
                }
                return;
            }
            _ => {
                it.next();
            }
        }
    }
}

/// Start of an escape sequence that runs to the end of `s` without terminating.
fn incomplete_escape_start(s: &str) -> Option<usize> {
    let mut it = s.char_indices().peekable();
    let mut open = None;
    while let Some((i, c)) = it.next() {
        let string_seq = match c {
            ESC => match it.peek().map(|&(_, n)| n) {
                None => return Some(i),
                Some('[') => {
                    it.next();
                    false
                }
                Some(']' | 'P' | '_' | '^' | 'X') => {
                    it.next();
                    true
                }
                Some(n) if (' '..='/').contains(&n) => {
                    // nF escape: incomplete until its final byte arrives.
                    while it.peek().is_some_and(|&(_, c)| (' '..='/').contains(&c)) {
                        it.next();
                    }
                    match it.next() {
                        None => return Some(i),
                        Some(_) => continue,
                    }
                }
                Some(_) => {
                    it.next();
                    continue;
                }
            },
            '\u{9b}' => false,
            '\u{9d}' | '\u{90}' | '\u{9e}' | '\u{9f}' | '\u{98}' => true,
            _ => continue,
        };
        open = Some(i);
        let mut done = false;
        while let Some(&(_, n)) = it.peek() {
            if string_seq {
                match n {
                    BEL | '\u{9c}' | '\n' => {
                        it.next();
                        done = true;
                        break;
                    }
                    ESC => {
                        it.next();
                        match it.peek() {
                            Some(&(_, '\\')) => {
                                it.next();
                                done = true;
                            }
                            // `ESC` at the very end may still become `ESC \`.
                            None => {}
                            Some(_) => done = true,
                        }
                        break;
                    }
                    _ => {
                        it.next();
                    }
                }
            } else if ('\u{20}'..='\u{3f}').contains(&n) {
                it.next();
            } else {
                if ('\u{40}'..='\u{7e}').contains(&n) {
                    it.next();
                }
                done = true;
                break;
            }
        }
        if done {
            open = None;
        }
    }
    open
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_ansi_osc_and_controls_keeping_newlines_and_tabs() {
        let input = "\u{1b}[31mred\u{1b}[0m\tok\n\u{1b}]0;title here\u{07}after\u{1b}]8;;http://x\u{1b}\\link\u{1b}]8;;\u{1b}\\ \u{7}bell\u{0}nul\r\nline\rover";
        assert_eq!(sanitize(input), "red\tok\nafterlink bellnul\nline\nover");
        assert_eq!(sanitize("a\u{9b}2Jb\u{1b}(Bc"), "abc");
        // A malformed CSI never eats the newline.
        assert_eq!(sanitize("x\u{1b}[12\ny"), "x\ny");
    }

    #[test]
    fn leaves_ordinary_text_alone() {
        // No content filtering: words, paths and token-looking strings pass through.
        for s in [
            "plain words, unicode — ok",
            "sk-ant-api03-AAAAAAAAAAAAAAAAAAAAAAAA",
            "Authorization: Bearer eyJhbGciOiJIUzI1NiJ9.e30.abc",
            "/Users/someone/projects",
        ] {
            assert_eq!(sanitize(s), s, "{s}");
        }
    }

    #[test]
    fn stream_cut_holds_only_unterminated_escapes() {
        assert_eq!(stream_cut("hello wor", 4096), 9);
        assert_eq!(stream_cut("nospace", 4096), 7);
        assert_eq!(stream_cut("auth: Bearer ", 4096), 13);
        let osc = "ok \u{1b}]0;my title ";
        assert_eq!(stream_cut(osc, 4096), 3);
        assert_eq!(stream_cut("a \u{1b}", 4096), 2);
        assert_eq!(stream_cut("a \u{1b}[3", 4096), 2);
        let closed = "a \u{1b}[31m done";
        assert_eq!(stream_cut(closed, 4096), closed.len());
        // A held tail longer than the cap is released.
        let long = format!("\u{1b}]0;{}", "x".repeat(5000));
        assert_eq!(stream_cut(&long, 4096), long.len());
    }

    /// Feed `chunks` through the stream cut + sanitizer like the emitter does.
    fn stream(chunks: &[&str]) -> String {
        let mut carry = String::new();
        let mut out = String::new();
        for c in chunks {
            carry.push_str(c);
            let cut = stream_cut(&carry, 4096);
            out.push_str(&sanitize(&carry[..cut]));
            carry.drain(..cut);
        }
        out.push_str(&sanitize(&carry));
        out
    }

    #[test]
    fn split_chunks_never_leak_an_escape() {
        let line = "a \u{1b}[1;31mred\u{1b}[0m and \u{1b}]0;win title\u{7}then \u{1b}]8;;http://x\u{1b}\\link\u{1b}(B \u{9b}2Jdone\n";
        let want = sanitize(line);
        assert_eq!(want, "a red and then link done\n");
        // Every two-way split of the line.
        for i in 1..line.len() {
            if !line.is_char_boundary(i) {
                continue;
            }
            let out = stream(&[&line[..i], &line[i..]]);
            assert_eq!(out, want, "split {i}: {out:?}");
        }
        // Char-by-char streaming.
        let chars: Vec<String> = line.chars().map(String::from).collect();
        let refs: Vec<&str> = chars.iter().map(String::as_str).collect();
        assert_eq!(stream(&refs), want);
    }
}
