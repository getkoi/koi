//! Central redaction at the Tori boundary (TORI-NOTES decision 1: Tori neither
//! retains nor re-emits secrets).
//!
//! [`redact`] is pure text-in/text-out. It
//!
//! 1. strips terminal control sequences (CSI, OSC, DCS/APC/PM/SOS, two-byte
//!    escapes, C1 controls and stray C0 controls), keeping `\n` and `\t`;
//! 2. masks the values of environment variables whose *name* looks like a secret
//!    (contains `KEY`, `TOKEN`, `SECRET`, `PASSWORD`, `PASS` or `CREDENTIALS`),
//!    read once from the process environment; values shorter than
//!    [`MIN_SECRET_LEN`] are ignored so common words are never masked;
//! 3. masks common token shapes: `sk-…`, `ghp_`/`gho_`/`ghu_`/`ghs_`/`ghr_…`,
//!    `github_pat_…`, `xox[baprs]-…`, `glpat-…`, `npm_…`, AWS access key ids
//!    (`AKIA…`/`ASIA…`) and `Bearer <token>`.
//!
//! What it does not cover is listed in `crates/tori/SECURITY.md`.

use std::sync::OnceLock;

/// What a masked secret is replaced with.
pub const REDACTED: &str = "[redacted]";

/// Environment values shorter than this are never masked (avoids masking
/// `true`, `1`, short words and the like).
pub const MIN_SECRET_LEN: usize = 8;

/// Name fragments that mark an environment variable as secret.
const SECRET_NAME_PARTS: &[&str] = &["KEY", "TOKEN", "SECRET", "PASSWORD", "PASS", "CREDENTIALS"];

/// Does an environment variable name look like it holds a secret?
pub fn is_secret_name(name: &str) -> bool {
    let upper = name.to_ascii_uppercase();
    SECRET_NAME_PARTS.iter().any(|p| upper.contains(p))
}

/// A redaction policy: a fixed list of secret values plus the built-in token
/// shapes and control-sequence stripping. [`redact`] uses one built from the
/// process environment; tests build their own.
#[derive(Debug, Clone, Default)]
pub struct Redactor {
    /// Secret values, longest first so a value never leaves a masked prefix behind.
    secrets: Vec<String>,
}

impl Redactor {
    /// Build from `(name, value)` pairs, keeping values whose name looks secret.
    pub fn from_vars<I, K, V>(vars: I) -> Self
    where
        I: IntoIterator<Item = (K, V)>,
        K: AsRef<str>,
        V: AsRef<str>,
    {
        let mut secrets: Vec<String> = vars
            .into_iter()
            .filter(|(k, _)| is_secret_name(k.as_ref()))
            .map(|(_, v)| v.as_ref().trim().to_string())
            .filter(|v| v.chars().count() >= MIN_SECRET_LEN)
            .collect();
        secrets.sort_by_key(|s| std::cmp::Reverse(s.len()));
        secrets.dedup();
        Self { secrets }
    }

    /// Build from the current process environment (non-UTF-8 entries skipped).
    pub fn from_env() -> Self {
        Self::from_vars(
            std::env::vars_os()
                .filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?))),
        )
    }

    /// Strip control sequences, then mask secret values and token shapes.
    pub fn redact(&self, text: &str) -> String {
        let mut out = strip_controls(text);
        for secret in &self.secrets {
            if out.contains(secret.as_str()) {
                out = out.replace(secret.as_str(), REDACTED);
            }
        }
        mask_token_shapes(&out)
    }
}

/// The process-wide redactor, built from the environment on first use.
fn global() -> &'static Redactor {
    static GLOBAL: OnceLock<Redactor> = OnceLock::new();
    GLOBAL.get_or_init(Redactor::from_env)
}

/// Redact `text` with the process-wide policy (environment read once).
pub fn redact(text: &str) -> String {
    global().redact(text)
}

/// Byte index up to which a *streamed* buffer can be redacted and emitted now;
/// the rest is held for the next chunk. Keeps a secret, token or escape sequence
/// that may continue in the next chunk out of the emitted part:
///
/// - cut just after the last whitespace (tokens and env values have none);
/// - never cut right after a `Bearer` keyword (its token follows);
/// - never cut inside an unterminated escape sequence (OSC titles hold spaces).
///
/// When the held tail would exceed `max_hold` bytes, everything is released
/// (a whitespace-free run that long is not a plausible token).
pub fn stream_cut(buf: &str, max_hold: usize) -> usize {
    let mut cut = match buf.rfind(char::is_whitespace) {
        Some(i) => i + buf[i..].chars().next().map_or(1, char::len_utf8),
        None => 0,
    };
    // `Bearer ` at the very end: hold it back with whatever follows.
    let head = buf[..cut].trim_end();
    let last_word_start = head.rfind(char::is_whitespace).map_or(0, |i| {
        i + head[i..].chars().next().map_or(1, char::len_utf8)
    });
    if head[last_word_start..].eq_ignore_ascii_case("bearer") {
        cut = last_word_start;
    }
    if let Some(esc) = incomplete_escape_start(&buf[..cut]) {
        cut = esc;
    }
    if buf.len() - cut > max_hold {
        return buf.len();
    }
    cut
}

// ── control sequences ─────────────────────────────────────────────────────────

const ESC: char = '\u{1b}';
const BEL: char = '\u{07}';

/// Remove terminal control sequences; keep `\n` and `\t`. `\r\n` becomes `\n`
/// and a lone `\r` becomes `\n` so progress-bar overwrites stay readable.
pub fn strip_controls(text: &str) -> String {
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

// ── token shapes ──────────────────────────────────────────────────────────────

fn is_word_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// Length of the run at `s` whose bytes satisfy `ok`.
fn run_len(s: &[u8], ok: impl Fn(u8) -> bool) -> usize {
    s.iter().take_while(|&&b| ok(b)).count()
}

/// If a token shape starts at `s` (already at a word boundary), its byte length
/// and how many leading bytes to keep visible (`Bearer ` keeps the keyword).
fn token_at(s: &[u8]) -> Option<(usize, usize)> {
    let tok = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'-';
    let prefixed = |prefix: &[u8], min: usize, ok: &dyn Fn(u8) -> bool| -> Option<usize> {
        let rest = s.strip_prefix(prefix)?;
        let n = run_len(rest, ok);
        (n >= min).then_some(prefix.len() + n)
    };
    if let Some(n) = prefixed(b"sk-", 20, &tok) {
        return Some((n, 0));
    }
    for p in [b"ghp_", b"gho_", b"ghu_", b"ghs_", b"ghr_"] {
        if let Some(n) = prefixed(p, 20, &|b: u8| b.is_ascii_alphanumeric()) {
            return Some((n, 0));
        }
    }
    if let Some(n) = prefixed(b"github_pat_", 20, &is_word_byte) {
        return Some((n, 0));
    }
    if s.len() > 5 && s.starts_with(b"xox") && b"baprs".contains(&s[3]) && s[4] == b'-' {
        let n = run_len(&s[5..], |b| b.is_ascii_alphanumeric() || b == b'-');
        if n >= 10 {
            return Some((5 + n, 0));
        }
    }
    if let Some(n) = prefixed(b"glpat-", 20, &tok) {
        return Some((n, 0));
    }
    if let Some(n) = prefixed(b"npm_", 36, &|b: u8| b.is_ascii_alphanumeric()) {
        return Some((n, 0));
    }
    if s.starts_with(b"AKIA") || s.starts_with(b"ASIA") {
        let n = run_len(&s[4..], |b| b.is_ascii_uppercase() || b.is_ascii_digit());
        if n == 16 && !s.get(20).copied().is_some_and(is_word_byte) {
            return Some((20, 0));
        }
    }
    if s.len() > 7 && s[..6].eq_ignore_ascii_case(b"bearer") && s[6] == b' ' {
        let rest = &s[7..];
        let n = run_len(rest, |b| {
            b.is_ascii_alphanumeric() || b"-._~+/=".contains(&b)
        });
        if n >= 8 {
            return Some((7 + n, 7));
        }
    }
    None
}

fn mask_token_shapes(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    let mut i = 0;
    while i < bytes.len() {
        let boundary = i == 0 || !is_word_byte(bytes[i - 1]);
        if boundary {
            if let Some((len, keep)) = token_at(&bytes[i..]) {
                // Token shapes are ASCII, so these are char boundaries.
                out.push_str(&text[last..i + keep]);
                out.push_str(REDACTED);
                i += len;
                last = i;
                continue;
            }
        }
        i += 1;
    }
    out.push_str(&text[last..]);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r() -> Redactor {
        Redactor::from_vars([
            ("OPENAI_API_KEY", "abcdEFGH12345678xyz"),
            ("MY_PASSWORD", "hunter2hunter2"),
            ("GITHUB_TOKEN", "short"),
            ("HOME", "/Users/someone/projects"),
            ("DB_CREDENTIALS", "user:pa ss@host"),
        ])
    }

    #[test]
    fn secret_names() {
        for n in [
            "OPENAI_API_KEY",
            "GH_TOKEN",
            "AWS_SECRET_ACCESS_KEY",
            "PGPASSWORD",
            "db_pass",
            "GOOGLE_APPLICATION_CREDENTIALS",
        ] {
            assert!(is_secret_name(n), "{n}");
        }
        for n in ["HOME", "PATH", "TERM", "LANG", "SHELL"] {
            assert!(!is_secret_name(n), "{n}");
        }
    }

    #[test]
    fn masks_env_secret_values_only_by_name_and_length() {
        let out = r()
            .redact("key=abcdEFGH12345678xyz pw hunter2hunter2 short in /Users/someone/projects");
        assert_eq!(
            out,
            "key=[redacted] pw [redacted] short in /Users/someone/projects"
        );
        assert_eq!(
            r().redact("login user:pa ss@host ok"),
            "login [redacted] ok"
        );
    }

    #[test]
    fn masks_token_shapes() {
        let none = Redactor::default();
        let cases = [
            (
                "use sk-ant-api03-AAAAAAAAAAAAAAAAAAAAAAAA now",
                "use [redacted] now",
            ),
            ("ghp_0123456789abcdefghijABCDEFGHIJ", "[redacted]"),
            (
                "x github_pat_11ABCDEFG0123456789_abcdefghijklmnop y",
                "x [redacted] y",
            ),
            ("slack xoxb-1234567890-abcdefghij", "slack [redacted]"),
            ("id AKIAIOSFODNN7EXAMPLE.", "id [redacted]."),
            (
                "Authorization: Bearer eyJhbGciOiJIUzI1NiJ9.e30.abc",
                "Authorization: Bearer [redacted]",
            ),
            ("glpat-abcdefghij0123456789", "[redacted]"),
        ];
        for (input, want) in cases {
            assert_eq!(none.redact(input), want, "{input}");
        }
    }

    #[test]
    fn leaves_lookalikes_alone() {
        let none = Redactor::default();
        for s in [
            "task-0123456789abcdefghijklmnop",
            "sk-short",
            "the bearer of news",
            "AKIASHORT",
            "XAKIAIOSFODNN7EXAMPLE",
            "risk-0123456789abcdefghijklmnop",
        ] {
            assert_eq!(none.redact(s), s, "{s}");
        }
    }

    #[test]
    fn strips_ansi_osc_and_controls_keeping_newlines_and_tabs() {
        let none = Redactor::default();
        let input = "\u{1b}[31mred\u{1b}[0m\tok\n\u{1b}]0;title here\u{07}after\u{1b}]8;;http://x\u{1b}\\link\u{1b}]8;;\u{1b}\\ \u{7}bell\u{0}nul\r\nline\rover";
        assert_eq!(none.redact(input), "red\tok\nafterlink bellnul\nline\nover");
        assert_eq!(none.redact("a\u{9b}2Jb\u{1b}(Bc"), "abc");
        // A malformed CSI never eats the newline.
        assert_eq!(none.redact("x\u{1b}[12\ny"), "x\ny");
    }

    #[test]
    fn stream_cut_holds_partial_words_bearer_and_escapes() {
        assert_eq!(stream_cut("hello wor", 4096), 6);
        assert_eq!(stream_cut("hello world ", 4096), 12);
        assert_eq!(stream_cut("nospace", 4096), 0);
        assert_eq!(stream_cut("auth: Bearer ", 4096), 6);
        assert_eq!(stream_cut("auth: bearer\n", 4096), 6);
        let osc = "ok \u{1b}]0;my title ";
        assert_eq!(stream_cut(osc, 4096), 3);
        assert_eq!(stream_cut("a \u{1b}", 4096), 2);
        let long = "x".repeat(5000);
        assert_eq!(stream_cut(&long, 4096), 5000);
    }

    /// Feed `chunks` through the stream cut + redaction like the emitter does.
    fn stream(red: &Redactor, chunks: &[&str]) -> String {
        let mut carry = String::new();
        let mut out = String::new();
        for c in chunks {
            carry.push_str(c);
            let cut = stream_cut(&carry, 4096);
            out.push_str(&red.redact(&carry[..cut]));
            carry.drain(..cut);
        }
        out.push_str(&red.redact(&carry));
        out
    }

    #[test]
    fn split_chunks_never_leak_a_secret_or_escape() {
        let red = r();
        let secret = "abcdEFGH12345678xyz";
        let token = "ghp_0123456789abcdefghijABCDEFGHIJ";
        let line = format!("the key {secret} and {token} then Bearer eyJabcdefghijk.x and \u{1b}]0;win title\u{7}done\n");
        // Every two-way split of the line.
        for i in 1..line.len() {
            if !line.is_char_boundary(i) {
                continue;
            }
            let out = stream(&red, &[&line[..i], &line[i..]]);
            assert!(!out.contains(secret), "split {i}: {out}");
            assert!(!out.contains("ghp_0123"), "split {i}: {out}");
            assert!(!out.contains("eyJabc"), "split {i}: {out}");
            assert!(
                !out.contains('\u{1b}') && !out.contains("win title"),
                "split {i}: {out:?}"
            );
            assert!(out.ends_with("done\n"), "split {i}: {out:?}");
        }
        // Byte-by-byte streaming.
        let chars: Vec<String> = line.chars().map(String::from).collect();
        let refs: Vec<&str> = chars.iter().map(String::as_str).collect();
        let out = stream(&red, &refs);
        assert!(!out.contains(secret) && !out.contains("ghp_0123") && !out.contains("eyJabc"));
    }
}
