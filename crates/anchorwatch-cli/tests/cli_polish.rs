//! Integration tests for CLI polish: --help, -V, completions,
//! --format sarif|github, --fail-on exit codes, and `anchorwatch queue`.

use std::path::PathBuf;
use std::process::Command;

fn bin() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_anchorwatch"))
}

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("anchorwatch-cli-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn help_and_version_exit_zero() {
    let help = Command::new(bin()).arg("--help").output().unwrap();
    assert!(help.status.success());
    let stdout = String::from_utf8_lossy(&help.stdout);
    assert!(stdout.contains("upkeep"));
    assert!(stdout.contains("queue"));
    assert!(stdout.contains("mcp"));

    let ver = Command::new(bin()).arg("-V").output().unwrap();
    assert!(ver.status.success());
    assert!(
        String::from_utf8_lossy(&ver.stdout)
            .contains(concat!("anchorwatch ", env!("CARGO_PKG_VERSION")))
    );
}

#[test]
fn completions_emits_supported_shells_and_refuses_unknown() {
    for shell in ["bash", "zsh", "fish", "powershell"] {
        let out = Command::new(bin())
            .args(["completions", shell])
            .output()
            .unwrap();
        assert!(out.status.success(), "shell {shell} failed");
        assert!(!out.stdout.is_empty());
    }
    let bad = Command::new(bin())
        .args(["completions", "tcsh"])
        .output()
        .unwrap();
    assert_eq!(bad.status.code(), Some(2));
}

#[test]
fn upkeep_sarif_github_fail_on_and_queue_command_work() {
    let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    let example_bundle = repo_root.join("examples/bundle");

    // Default upkeep exits 0 even with findings.
    let sarif = Command::new(bin())
        .args([
            "upkeep",
            "--bundle",
            example_bundle.to_str().unwrap(),
            "--as-of",
            "2026-11-24T00:00:00Z",
            "--format",
            "sarif",
        ])
        .output()
        .unwrap();
    assert_eq!(sarif.status.code(), Some(0));
    let sarif_str = String::from_utf8_lossy(&sarif.stdout);
    assert!(sarif_str.contains("\"version\": \"2.1.0\""));
    assert!(
        sarif_str.contains("DANGLING_SUPERSEDED_BY") || sarif_str.contains("SUPERSESSION_DEFECT")
    );

    // With --fail-on error, exits 1.
    let fail = Command::new(bin())
        .args([
            "upkeep",
            "--bundle",
            example_bundle.to_str().unwrap(),
            "--as-of",
            "2026-11-24T00:00:00Z",
            "--fail-on",
            "error",
        ])
        .output()
        .unwrap();
    assert_eq!(fail.status.code(), Some(1));

    // Apply in a scratch copy, write GITHUB_STEP_SUMMARY, and inspect via `anchorwatch queue`.
    let scratch = temp_dir("apply-queue");
    let summary_file = scratch.join("summary.md");
    let copy_bundle = scratch.join("bundle");
    std::fs::create_dir_all(copy_bundle.join("concepts")).unwrap();
    for rel in [
        "index.md",
        "log.md",
        "concepts/index.md",
        "concepts/old-pricing.md",
        "concepts/refund-window.md",
        "concepts/support-hours.md",
    ] {
        std::fs::copy(example_bundle.join(rel), copy_bundle.join(rel)).unwrap();
    }

    let gh_run = Command::new(bin())
        .env("GITHUB_STEP_SUMMARY", &summary_file)
        .args([
            "upkeep",
            "--bundle",
            copy_bundle.to_str().unwrap(),
            "--as-of",
            "2026-11-24T00:00:00Z",
            "--apply",
            "--format",
            "github",
        ])
        .output()
        .unwrap();
    assert_eq!(gh_run.status.code(), Some(0));
    let gh_out = String::from_utf8_lossy(&gh_run.stdout);
    assert!(gh_out.contains("::error file="));
    assert!(
        std::fs::read_to_string(&summary_file)
            .unwrap()
            .contains("anchorwatch upkeep")
    );

    let q_out = Command::new(bin())
        .args(["queue", "--bundle", copy_bundle.to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(q_out.status.code(), Some(0));
    let q_str = String::from_utf8_lossy(&q_out.stdout);
    assert!(q_str.contains("\"schema_version\": \"1\""));
    assert!(q_str.contains("\"id\": \"qi-"));
    assert!(q_str.contains("\"concept_id\": \"concepts/old-pricing\""));
}

#[test]
fn migrate_unknown_okf_version_exits_two() {
    let dir = temp_dir("bad-okf");
    let src = dir.join("src");
    let out = dir.join("out");
    std::fs::create_dir_all(&src).unwrap();
    std::fs::write(
        src.join("index.md"),
        "---\nokf_version: \"0.9\"\ntitle: \"Future\"\n---\n",
    )
    .unwrap();
    let res = Command::new(bin())
        .args([
            "migrate",
            "--profile",
            "okf-native",
            "--source",
            src.to_str().unwrap(),
            "--out",
            out.to_str().unwrap(),
            "--as-of",
            "2026-11-24T00:00:00Z",
        ])
        .output()
        .unwrap();
    assert_eq!(res.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&res.stderr).contains("UNSUPPORTED_OKF_VERSION"));
}
