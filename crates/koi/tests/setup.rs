//! `koi setup --yes`, `koi setup --sync` and `koi doctor` in a temporary HOME, with skills copied
//! from an archive built by `scripts/package-skills.sh` (the release's extra artifact).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn archive(dir: &Path) -> PathBuf {
    let out = dir.join("koi-skills.tar.gz");
    let status = Command::new("bash")
        .arg(repo().join("scripts/package-skills.sh"))
        .arg(&out)
        .output()
        .unwrap();
    assert!(status.status.success(), "{status:?}");
    out
}

fn koi(home: &Path, cwd: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_koi"))
        .args(args)
        .current_dir(cwd)
        .env("HOME", home)
        .env("PATH", home.join("bin"))
        .env_remove("CLAUDE_CONFIG_DIR")
        .env_remove("CODEX_HOME")
        .env_remove("KOI_SKILLS_ARCHIVE")
        .env("KOI_NO_UPDATE_CHECK", "1")
        .output()
        .unwrap()
}

fn text(out: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

#[test]
fn setup_installs_skills_for_detected_agents_and_doctor_reports_them() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(home.join(".claude")).unwrap();
    fs::create_dir_all(home.join(".codex")).unwrap();
    fs::create_dir_all(home.join("bin")).unwrap();
    let work = tmp.path().join("work");
    fs::create_dir_all(&work).unwrap();

    // Before setup: doctor fails on the missing method skill and points at koi setup.
    let before = koi(&home, &work, &["doctor"]);
    assert_eq!(before.status.code(), Some(1), "{}", text(&before));
    assert!(text(&before).contains("koi setup"), "{}", text(&before));

    // Without a terminal and without --yes, setup refuses to guess.
    let refused = koi(&home, &work, &["setup"]);
    assert_eq!(refused.status.code(), Some(1));
    assert!(text(&refused).contains("--yes"), "{}", text(&refused));

    let archive = archive(tmp.path());
    let out = koi(
        &home,
        &work,
        &[
            "setup",
            "--yes",
            "--no-yokai",
            "--skills-archive",
            archive.to_str().unwrap(),
        ],
    );
    assert!(out.status.success(), "{}", text(&out));
    for dir in [".claude/skills", ".agents/skills"] {
        for skill in ["junji", "yokai"] {
            let skill_md = fs::read_to_string(home.join(dir).join(skill).join("SKILL.md")).unwrap();
            assert!(skill_md.contains(VERSION), "{dir}/{skill}");
        }
    }
    assert!(
        !home.join(".cursor").exists(),
        "undetected agents are left alone"
    );

    let doctor = koi(&home, &work, &["doctor"]);
    let report = text(&doctor);
    assert_eq!(doctor.status.code(), Some(0), "{report}");
    for copy in [
        "Claude Code, OpenCode · ~/.claude/skills/junji",
        "Codex, Cursor, Gemini CLI · ~/.agents/skills/junji",
    ] {
        let row = report.lines().find(|l| l.ends_with(copy));
        assert!(
            row.is_some_and(|l| l.starts_with("    ✓ junji ") && l.contains(VERSION)),
            "{copy}\n{report}"
        );
    }
    assert!(report.contains("⚠ Ready"), "{report}");
    assert!(!report.contains('\x1b'), "plain text away from a terminal");
    assert!(report.contains("not on PATH"), "{report}");

    // An older copy is refreshed by --sync; already-current copies are left alone.
    let skill_md = home.join(".claude/skills/junji/SKILL.md");
    fs::write(&skill_md, "---\nmetadata:\n  version: \"0.0.1\"\n---\n").unwrap();
    let doctor = koi(&home, &work, &["doctor"]);
    let report = text(&doctor);
    assert!(
        report.lines().any(|l| l.starts_with("    ↑ junji ")
            && l.contains("0.0.1")
            && l.contains("behind koi")),
        "{report}"
    );
    assert!(report.contains("koi setup --sync"), "{report}");
    let sync = koi(
        &home,
        &work,
        &[
            "setup",
            "--sync",
            "--skills-archive",
            archive.to_str().unwrap(),
        ],
    );
    assert!(sync.status.success(), "{}", text(&sync));
    assert!(
        text(&sync).contains("refreshed ~/.claude/skills/junji"),
        "{}",
        text(&sync)
    );
    assert!(fs::read_to_string(&skill_md).unwrap().contains(VERSION));
}

#[test]
fn setup_with_no_detected_agent_asks_for_one() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(home.join("bin")).unwrap();
    let out = koi(&home, tmp.path(), &["setup", "--yes", "--no-yokai"]);
    assert_eq!(out.status.code(), Some(1));
    let message = text(&out);
    for expected in [
        "no coding agent detected",
        "~/.claude, ~/.codex, ~/.cursor, ~/.config/opencode, ~/.gemini",
        "koi setup --agent claude",
        "koi setup --yes --agent claude --agent codex",
    ] {
        assert!(message.contains(expected), "{expected}: {message}");
    }
    assert!(
        fs::read_dir(&home).unwrap().count() == 1,
        "nothing but bin/ was created"
    );
    let bad = koi(&home, tmp.path(), &["setup", "--yes", "--agent", "aider"]);
    assert_eq!(bad.status.code(), Some(2));
}

/// `koi setup --agent codex` creates no `~/.codex`; doctor still reports the Codex copy, once,
/// with every agent that reads the shared `~/.agents/skills`.
#[test]
fn doctor_reports_skills_of_named_agents_without_config_folders() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(home.join("bin")).unwrap();
    let archive = archive(tmp.path());
    let out = koi(
        &home,
        tmp.path(),
        &[
            "setup",
            "--yes",
            "--no-yokai",
            "--agent",
            "claude",
            "--agent",
            "codex",
            "--skills-archive",
            archive.to_str().unwrap(),
        ],
    );
    assert!(out.status.success(), "{}", text(&out));
    assert!(!home.join(".codex").exists());

    let doctor = koi(&home, tmp.path(), &["doctor"]);
    let report = text(&doctor);
    assert_eq!(doctor.status.code(), Some(0), "{report}");
    for skill in ["junji", "yokai"] {
        for copy in [
            format!("Claude Code, OpenCode · ~/.claude/skills/{skill}"),
            format!("Codex, Cursor, Gemini CLI · ~/.agents/skills/{skill}"),
        ] {
            let row = report.lines().find(|l| l.ends_with(&copy));
            assert!(
                row.is_some_and(|l| l.starts_with("    ✓ ") && l.contains(VERSION)),
                "{copy}\n{report}"
            );
        }
        assert_eq!(
            report.matches(&format!("~/.agents/skills/{skill}")).count(),
            1,
            "{report}"
        );
    }
}

/// `koi update` runs `koi setup --sync`; with nothing installed it must not claim the skills match.
#[test]
fn sync_without_installed_skills_points_at_setup() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(home.join("bin")).unwrap();
    let out = koi(
        &home,
        tmp.path(),
        &["setup", "--sync", "--skills-archive", "/nonexistent.tar.gz"],
    );
    let message = text(&out);
    assert!(out.status.success(), "{message}");
    assert!(
        message.contains("no koi skills are installed — run `koi setup`"),
        "{message}"
    );
    assert!(!message.contains('✓'), "{message}");

    // A skill koi does not manage (a symlink into a checkout) is named, not refreshed.
    #[cfg(unix)]
    {
        let checkout = tmp.path().join("checkout/junji");
        fs::create_dir_all(&checkout).unwrap();
        fs::write(checkout.join("SKILL.md"), "---\nversion: \"0.0.1\"\n---\n").unwrap();
        fs::create_dir_all(home.join(".claude/skills")).unwrap();
        std::os::unix::fs::symlink(&checkout, home.join(".claude/skills/junji")).unwrap();
        let out = koi(
            &home,
            tmp.path(),
            &["setup", "--sync", "--skills-archive", "/nonexistent.tar.gz"],
        );
        let message = text(&out);
        assert!(out.status.success(), "{message}");
        assert!(
            message.contains("~/.claude/skills/junji is managed outside koi"),
            "{message}"
        );
        assert!(!message.contains('✓'), "{message}");
    }
}

/// Bare `koi` is a status panel only for a person at a terminal; a script still gets the help
/// and a usage exit code.
#[test]
fn bare_koi_without_a_terminal_prints_the_help_and_exits_2() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(home.join("bin")).unwrap();
    let out = koi(&home, tmp.path(), &[]);
    assert_eq!(out.status.code(), Some(2), "{}", text(&out));
    assert!(out.stdout.is_empty(), "{}", text(&out));
    for expected in ["Usage: koi", "setup", "doctor", "With no command"] {
        assert!(text(&out).contains(expected), "{expected}: {}", text(&out));
    }
}
