#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test code may unwrap; clippy.toml exempts only #[test] functions, not the shared helpers"
)]

use std::fs;

use assert_cmd::Command;
use predicates::prelude::*;
use tempfile::TempDir;

fn setup() -> TempDir {
    let dir = TempDir::new().unwrap();
    for status in ["open", "pending", "in-progress", "done", "unknown"] {
        fs::create_dir_all(dir.path().join(format!("issues/{status}"))).unwrap();
    }
    dir
}

fn renga(dir: &TempDir) -> Command {
    let mut cmd = Command::cargo_bin("renga").unwrap();
    cmd.current_dir(dir.path());
    cmd
}

/// `path`, written with `/`, in the form renga prints it: with the
/// platform's separator.
fn native(path: &str) -> String {
    path.replace('/', std::path::MAIN_SEPARATOR_STR)
}

/// `content` with the times renga records (`created_at`, `started_at`,
/// `closed_at`) replaced by `<now>` when they fall within the last hour, so a
/// test can compare a whole issue file. Times written by the test itself stay
/// as they are.
fn masked(content: &str) -> String {
    let now = jiff::Timestamp::now();
    content
        .split_inclusive('\n')
        .map(|line| {
            for field in ["created_at", "started_at", "closed_at"] {
                let Some(value) = line.strip_prefix(field).and_then(|r| r.strip_prefix(": "))
                else {
                    continue;
                };
                let trimmed = value.trim_end_matches(['\r', '\n']);
                let (value, end) = (trimmed, &value[trimmed.len()..]);
                let recent = value.parse::<jiff::Timestamp>().is_ok_and(|t| {
                    now.duration_since(t).abs() < jiff::SignedDuration::from_hours(1)
                });
                if recent {
                    return format!("{field}: <now>{end}");
                }
            }
            line.to_string()
        })
        .collect()
}

// ── project root ──────────────────────────────────────────────────────────────

#[test]
fn issues_dir_ignores_a_trailing_comment_in_renga_yml() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join(".renga.yml"),
        "issues_dir: tickets  # where issues live\n",
    )
    .unwrap();
    renga(&dir).arg("init").assert().success();
    assert!(dir.path().join("tickets/open").is_dir());
    renga(&dir).args(["create", "Task"]).assert().success();
    assert!(dir.path().join("tickets/open/1-task.md").is_file());
}

#[test]
fn an_empty_issues_dir_in_renga_yml_is_an_error() {
    for yml in ["issues_dir: ''\n", "issues_dir:\n"] {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join(".renga.yml"), yml).unwrap();
        renga(&dir)
            .arg("list")
            .assert()
            .failure()
            .stderr(predicate::str::contains("it must not be empty"));
    }
}

// ── create ────────────────────────────────────────────────────────────────────

#[test]
fn create_writes_file() {
    let dir = setup();
    renga(&dir)
        .args(["create", "My Issue", "--area", "core"])
        .assert()
        .success()
        .stdout(predicate::str::contains("1-my-issue.md"));

    let content = fs::read_to_string(dir.path().join("issues/open/1-my-issue.md")).unwrap();

    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: medium\n",
            "area: core\n",
            "labels: []\n",
            "created_at: <now>\n",
            "---\n",
            "\n",
            "# My Issue\n",
        )
    );
}

#[test]
fn create_with_priority_and_body() {
    let dir = setup();
    renga(&dir)
        .args([
            "create",
            "Bug",
            "--priority",
            "high",
            "--body",
            "details here",
        ])
        .assert()
        .success();

    let content = fs::read_to_string(dir.path().join("issues/open/1-bug.md")).unwrap();

    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: high\n",
            "area:\n",
            "labels: []\n",
            "created_at: <now>\n",
            "---\n",
            "\n",
            "# Bug\n",
            "\n",
            "details here\n",
        )
    );
}

#[test]
fn create_with_explicit_slug() {
    let dir = setup();
    renga(&dir)
        .args(["create", "My Issue", "--slug", "custom-slug"])
        .assert()
        .success()
        .stdout(predicate::str::contains("1-custom-slug.md"));
}

#[test]
fn create_sequential_ids() {
    let dir = setup();
    renga(&dir).args(["create", "First"]).assert().success();
    renga(&dir)
        .args(["create", "Second"])
        .assert()
        .success()
        .stdout(predicate::str::contains("2-second.md"));
}

#[test]
fn create_without_issues_dir_fails() {
    let dir = TempDir::new().unwrap();
    renga(&dir)
        .args(["create", "Issue"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("issues directory not found"));
}

// ── list ─────────────────────────────────────────────────────────────────────

fn labelled_issues(dir: &TempDir) {
    for (title, labels) in [
        ("Both", &["bug", "found_at:0.17.0"][..]),
        ("Bug only", &["bug"][..]),
        ("Inbox bug", &["bug", "inbox"][..]),
        ("No labels", &[][..]),
    ] {
        let mut cmd = renga(dir);
        cmd.arg("create").arg(title);
        for l in labels {
            cmd.args(["--label", l]);
        }
        cmd.assert().success();
    }
}

#[test]
fn list_label_repeated_requires_all_labels() {
    let dir = setup();
    labelled_issues(&dir);
    renga(&dir)
        .args(["list", "--label", "bug", "--label", "found_at:0.17.0"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Both"))
        .stdout(predicate::str::contains("Bug only").not());
}

#[test]
fn list_count_prints_only_the_number_and_exits_zero_when_empty() {
    let dir = setup();
    labelled_issues(&dir);
    renga(&dir)
        .args(["list", "--label", "bug", "--count"])
        .assert()
        .success()
        .stdout("3\n");
    renga(&dir)
        .args(["list", "--label", "missing", "--count"])
        .assert()
        .success()
        .stdout("0\n");
}

#[test]
fn list_count_conflicts_with_json() {
    let dir = setup();
    renga(&dir)
        .args(["list", "--count", "--json"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("cannot be used with"));
}

#[test]
fn list_single_label_still_matches_exactly() {
    let dir = setup();
    labelled_issues(&dir);
    renga(&dir)
        .args(["list", "--label", "found_at"])
        .assert()
        .success()
        .stdout(predicate::str::is_empty());
}

#[test]
fn list_label_with_trailing_star_matches_prefix() {
    let dir = setup();
    labelled_issues(&dir);
    renga(&dir)
        .args(["list", "--label", "found_at:*"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Both"))
        .stdout(predicate::str::contains("Bug only").not());
}

#[test]
fn list_not_label_excludes_and_keeps_unlabelled_issues() {
    let dir = setup();
    labelled_issues(&dir);
    renga(&dir)
        .args(["list", "--not-label", "inbox"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Inbox bug").not())
        .stdout(predicate::str::contains("No labels"))
        .stdout(predicate::str::contains("Bug only"));
}

#[test]
fn list_combines_label_and_not_label() {
    let dir = setup();
    labelled_issues(&dir);
    renga(&dir)
        .args([
            "list",
            "--label",
            "bug",
            "--not-label",
            "inbox",
            "--not-label",
            "found_at:*",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("Bug only"))
        .stdout(predicate::str::contains("Both").not())
        .stdout(predicate::str::contains("Inbox bug").not());
}

#[test]
fn create_adds_default_labels_before_given_labels_without_duplicates() {
    let dir = setup();
    fs::write(
        dir.path().join(".renga.yml"),
        "defaults:\n  labels: [inbox, triage, inbox]\n",
    )
    .unwrap();
    renga(&dir)
        .args(["create", "Defaulted", "--label", "bug", "--label", "inbox"])
        .assert()
        .success();
    let content = fs::read_to_string(dir.path().join("issues/open/1-defaulted.md")).unwrap();
    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: medium\n",
            "area:\n",
            "labels: [inbox, triage, bug]\n",
            "created_at: <now>\n",
            "---\n",
            "\n",
            "# Defaulted\n",
        )
    );
}

#[test]
fn create_no_default_labels_skips_defaults() {
    let dir = setup();
    fs::write(
        dir.path().join(".renga.yml"),
        "defaults:\n  labels: [inbox]\n",
    )
    .unwrap();
    renga(&dir)
        .args(["create", "Plain", "--no-default-labels", "--label", "bug"])
        .assert()
        .success();
    let content = fs::read_to_string(dir.path().join("issues/open/1-plain.md")).unwrap();
    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: medium\n",
            "area:\n",
            "labels: [bug]\n",
            "created_at: <now>\n",
            "---\n",
            "\n",
            "# Plain\n",
        )
    );
}

#[test]
fn create_json_applies_default_labels_unless_no_default_labels() {
    let dir = setup();
    fs::write(
        dir.path().join(".renga.yml"),
        "defaults:\n  labels: [inbox]\n",
    )
    .unwrap();
    renga(&dir)
        .args(["create", "--json"])
        .write_stdin(r#"{"title": "With", "labels": ["bug"]}"#)
        .assert()
        .success();
    renga(&dir)
        .args(["create", "--json"])
        .write_stdin(r#"{"title": "Without", "no_default_labels": true}"#)
        .assert()
        .success();
    let with = fs::read_to_string(dir.path().join("issues/open/1-with.md")).unwrap();
    assert_eq!(
        masked(&with),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: medium\n",
            "area:\n",
            "labels: [inbox, bug]\n",
            "created_at: <now>\n",
            "---\n",
            "\n",
            "# With\n",
        )
    );
    let without = fs::read_to_string(dir.path().join("issues/open/2-without.md")).unwrap();
    assert_eq!(
        masked(&without),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: medium\n",
            "area:\n",
            "labels: []\n",
            "created_at: <now>\n",
            "---\n",
            "\n",
            "# Without\n",
        )
    );
}

#[test]
fn create_json_rejects_no_default_labels_flag() {
    let dir = setup();
    renga(&dir)
        .args(["create", "--json", "--no-default-labels"])
        .write_stdin(r#"{"title": "X"}"#)
        .assert()
        .failure()
        .stderr(predicate::str::contains("--json cannot be combined"));
}

#[test]
fn create_rejects_invalid_default_label_before_creating_files() {
    let dir = setup();
    fs::write(
        dir.path().join(".renga.yml"),
        "defaults:\n  labels: [\"x*\"]\n",
    )
    .unwrap();
    renga(&dir)
        .args(["create", "Bad", "--dir=true"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("ends with '*'"));
    assert!(fs::read_dir(dir.path().join("issues/open"))
        .unwrap()
        .next()
        .is_none());
}

#[test]
fn info_shows_default_labels() {
    let dir = setup();
    fs::write(
        dir.path().join(".renga.yml"),
        "defaults:\n  labels: [inbox, triage]\n",
    )
    .unwrap();
    renga(&dir)
        .args(["info"])
        .assert()
        .success()
        .stdout(predicate::str::contains("defaults.labels inbox, triage"));
}

#[test]
fn labels_with_yaml_syntax_are_quoted_and_stay_readable() {
    let dir = setup();
    fs::write(
        dir.path().join(".renga.yml"),
        "defaults:\n  labels: ['#triage']\n",
    )
    .unwrap();
    renga(&dir)
        .args(["create", "Odd", "--label", "a: b"])
        .assert()
        .success();
    renga(&dir)
        .args(["update", "1", "--add-label", "x #y"])
        .assert()
        .success();
    let content = fs::read_to_string(dir.path().join("issues/open/1-odd.md")).unwrap();
    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: medium\n",
            "area:\n",
            "labels: ['#triage', 'a: b', 'x #y']\n",
            "created_at: <now>\n",
            "---\n",
            "\n",
            "# Odd\n",
        )
    );
    renga(&dir)
        .args([
            "list", "--label", "a: b", "--label", "#triage", "--label", "x #y",
        ])
        .assert()
        .success()
        .stdout(predicate::str::contains("Odd"));
    renga(&dir).args(["validate"]).assert().success();

    renga(&dir)
        .args(["update", "1", "--remove-label", "a: b"])
        .assert()
        .success();
    let content = fs::read_to_string(dir.path().join("issues/open/1-odd.md")).unwrap();
    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: medium\n",
            "area:\n",
            "labels: ['#triage', 'x #y']\n",
            "created_at: <now>\n",
            "---\n",
            "\n",
            "# Odd\n",
        )
    );

    renga(&dir)
        .args(["update", "1", "--label", ":x", "--label", "plain"])
        .assert()
        .success();
    let content = fs::read_to_string(dir.path().join("issues/open/1-odd.md")).unwrap();
    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: medium\n",
            "area:\n",
            "labels: [':x', plain]\n",
            "created_at: <now>\n",
            "---\n",
            "\n",
            "# Odd\n",
        )
    );
    renga(&dir).args(["validate"]).assert().success();
}

#[test]
fn create_rejects_label_ending_with_star() {
    let dir = setup();
    renga(&dir)
        .args(["create", "Starred", "--label", "rollback:*"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("reserved for prefix matching"));
}

#[test]
fn update_and_json_create_reject_labels_ending_with_star() {
    let dir = setup();
    renga(&dir).args(["create", "Plain"]).assert().success();
    renga(&dir)
        .args(["update", "1", "--add-label", "x*"])
        .assert()
        .failure();
    renga(&dir)
        .args(["update", "1", "--label", "x*"])
        .assert()
        .failure();
    renga(&dir)
        .args(["create", "--json"])
        .write_stdin(r#"{"title": "J", "labels": ["x*"]}"#)
        .assert()
        .failure();
}

#[test]
fn list_star_alone_selects_labelled_and_not_label_star_selects_unlabelled() {
    let dir = setup();
    labelled_issues(&dir);
    renga(&dir)
        .args(["list", "--label", "*"])
        .assert()
        .success()
        .stdout(predicate::str::contains("No labels").not())
        .stdout(predicate::str::contains("Bug only"));
    renga(&dir)
        .args(["list", "--not-label", "*"])
        .assert()
        .success()
        .stdout(predicate::str::contains("No labels"))
        .stdout(predicate::str::contains("Bug only").not());
}

#[test]
fn update_can_remove_a_legacy_label_ending_with_star() {
    let dir = setup();
    fs::write(
        dir.path().join("issues/open/1-legacy.md"),
        "---\nstatus: open\nlabels: [old*, keep]\n---\n\n# Legacy\n",
    )
    .unwrap();
    renga(&dir)
        .args(["update", "1", "--remove-label", "old*"])
        .assert()
        .success();
    let content = fs::read_to_string(dir.path().join("issues/open/1-legacy.md")).unwrap();
    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "status: open\n",
            "labels: [keep]\n",
            "---\n",
            "\n",
            "# Legacy\n",
        )
    );
}

#[test]
fn list_shows_open_issues() {
    let dir = setup();
    renga(&dir).args(["create", "Alpha"]).assert().success();
    renga(&dir).args(["create", "Beta"]).assert().success();

    renga(&dir)
        .arg("list")
        .assert()
        .success()
        .stdout(predicate::str::contains("Alpha"))
        .stdout(predicate::str::contains("Beta"));
}

#[test]
fn list_json_output() {
    let dir = setup();
    renga(&dir)
        .args(["create", "Issue", "--area", "core"])
        .assert()
        .success();

    renga(&dir)
        .args(["list", "--json"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"area\": \"core\""))
        .stdout(predicate::str::contains("\"status\": \"open\""));
}

#[test]
fn list_filters_by_area() {
    let dir = setup();
    renga(&dir)
        .args(["create", "Core Issue", "--area", "core"])
        .assert()
        .success();
    renga(&dir)
        .args(["create", "CLI Issue", "--area", "cli"])
        .assert()
        .success();

    renga(&dir)
        .args(["list", "--area", "core"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Core Issue"))
        .stdout(predicate::str::contains("Core Issue").count(1));
}

#[test]
fn list_filters_by_status() {
    let dir = setup();
    renga(&dir).args(["create", "Open"]).assert().success();
    renga(&dir).args(["create", "Will Pend"]).assert().success();
    renga(&dir).args(["pending", "2"]).assert().success();

    renga(&dir)
        .args(["list", "--status", "pending"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Will Pend"))
        .stdout(predicate::str::contains("Open").not());
}

// ── done ─────────────────────────────────────────────────────────────────────

#[test]
fn done_moves_file_to_done_dir() {
    let dir = setup();
    renga(&dir).args(["create", "Todo"]).assert().success();
    renga(&dir)
        .args(["done", "1"])
        .assert()
        .success()
        .stdout(predicate::str::contains(native("done/1-todo.md")));

    assert!(!dir.path().join("issues/open/1-todo.md").exists());
    assert!(dir.path().join("issues/done/1-todo.md").exists());

    let content = fs::read_to_string(dir.path().join("issues/done/1-todo.md")).unwrap();

    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: done\n",
            "priority: medium\n",
            "area:\n",
            "labels: []\n",
            "created_at: <now>\n",
            "closed_at: <now>\n",
            "---\n",
            "\n",
            "# Todo\n",
        )
    );
}

#[test]
fn done_not_found() {
    let dir = setup();
    renga(&dir)
        .args(["done", "99"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("not found"));
}

#[test]
fn done_rejects_normal_done_issue() {
    let dir = setup();
    renga(&dir).args(["create", "Task"]).assert().success();
    renga(&dir).args(["done", "1"]).assert().success();

    renga(&dir)
        .args(["done", "1"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("not found"));
}

#[test]
fn done_operates_on_misplaced_active_issue_with_warning() {
    let dir = setup();
    fs::write(
        dir.path().join("issues/done/1-misplaced.md"),
        "---\nschema_version: 1\nstatus: open\npriority: medium\narea: core\nlabels: []\n---\n\n# Misplaced\n",
    )
    .unwrap();

    renga(&dir)
        .args(["done", "1"])
        .assert()
        .success()
        .stderr(predicate::str::contains(
            "warning: issue 1 is stored in done/ but frontmatter status is open",
        ))
        .stderr(predicate::str::contains(
            "warning: run `renga validate 1 --auto-correct` to fix the directory layout",
        ));

    let content = fs::read_to_string(dir.path().join("issues/done/1-misplaced.md")).unwrap();

    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "schema_version: 1\n",
            "status: done\n",
            "priority: medium\n",
            "area: core\n",
            "labels: []\n",
            "closed_at: <now>\n",
            "---\n",
            "\n",
            "# Misplaced\n",
        )
    );
}

#[test]
fn done_multiple_ids() {
    let dir = setup();
    renga(&dir).args(["create", "First"]).assert().success();
    renga(&dir).args(["create", "Second"]).assert().success();
    renga(&dir).args(["create", "Third"]).assert().success();

    renga(&dir).args(["done", "1", "2", "3"]).assert().success();

    assert!(dir.path().join("issues/done/1-first.md").exists());
    assert!(dir.path().join("issues/done/2-second.md").exists());
    assert!(dir.path().join("issues/done/3-third.md").exists());
}

#[test]
fn done_partial_failure() {
    let dir = setup();
    renga(&dir).args(["create", "Exists"]).assert().success();

    renga(&dir)
        .args(["done", "1", "99"])
        .assert()
        .failure()
        .stdout(predicate::str::contains("1-exists.md"))
        .stderr(predicate::str::contains("99"))
        .stderr(predicate::str::contains("not found"));

    assert!(dir.path().join("issues/done/1-exists.md").exists());
}

// ── pending ───────────────────────────────────────────────────────────────────

#[test]
fn pending_sets_status() {
    let dir = setup();
    renga(&dir).args(["create", "Work"]).assert().success();
    renga(&dir).args(["pending", "1"]).assert().success();

    let content = fs::read_to_string(dir.path().join("issues/pending/1-work.md")).unwrap();

    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: pending\n",
            "priority: medium\n",
            "area:\n",
            "labels: []\n",
            "created_at: <now>\n",
            "---\n",
            "\n",
            "# Work\n",
        )
    );
}

#[test]
fn pending_not_found() {
    let dir = setup();
    renga(&dir)
        .args(["pending", "99"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("not found"));
}

#[test]
fn pending_rejects_normal_done_issue() {
    let dir = setup();
    renga(&dir).args(["create", "Task"]).assert().success();
    renga(&dir).args(["done", "1"]).assert().success();

    renga(&dir)
        .args(["pending", "1"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("not found"));
}

#[test]
fn pending_operates_on_misplaced_active_issue_with_warning() {
    let dir = setup();
    fs::write(
        dir.path().join("issues/done/1-misplaced.md"),
        "---\nschema_version: 1\nstatus: open\npriority: medium\narea: core\nlabels: []\n---\n\n# Misplaced\n",
    )
    .unwrap();

    renga(&dir)
        .args(["pending", "1"])
        .assert()
        .success()
        .stderr(predicate::str::contains("stored in done/"));

    assert!(dir.path().join("issues/pending/1-misplaced.md").exists());
}

#[test]
fn pending_does_not_operate_on_done_issue_with_missing_status() {
    let dir = setup();
    fs::write(
        dir.path().join("issues/done/1-missing-status.md"),
        "---\nschema_version: 1\npriority: medium\narea: core\nlabels: []\n---\n\n# Missing status\n",
    )
    .unwrap();

    renga(&dir)
        .args(["pending", "1"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("not found"));

    assert!(dir.path().join("issues/done/1-missing-status.md").exists());
    assert!(!dir
        .path()
        .join("issues/pending/1-missing-status.md")
        .exists());
}

#[test]
fn pending_multiple_ids() {
    let dir = setup();
    renga(&dir).args(["create", "Alpha"]).assert().success();
    renga(&dir).args(["create", "Beta"]).assert().success();

    renga(&dir).args(["pending", "1", "2"]).assert().success();

    assert!(dir.path().join("issues/pending/1-alpha.md").exists());
    assert!(dir.path().join("issues/pending/2-beta.md").exists());
}

#[test]
fn pending_partial_failure() {
    let dir = setup();
    renga(&dir).args(["create", "Exists"]).assert().success();

    renga(&dir)
        .args(["pending", "1", "99"])
        .assert()
        .failure()
        .stdout(predicate::str::contains("1-exists.md"))
        .stderr(predicate::str::contains("99"))
        .stderr(predicate::str::contains("not found"));

    assert!(dir.path().join("issues/pending/1-exists.md").exists());
}

// ── in-progress ───────────────────────────────────────────────────────────────

#[test]
fn in_progress_sets_status() {
    let dir = setup();
    renga(&dir).args(["create", "Work"]).assert().success();
    renga(&dir).args(["in-progress", "1"]).assert().success();

    let content = fs::read_to_string(dir.path().join("issues/in-progress/1-work.md")).unwrap();

    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: in-progress\n",
            "priority: medium\n",
            "area:\n",
            "labels: []\n",
            "created_at: <now>\n",
            "started_at: <now>\n",
            "---\n",
            "\n",
            "# Work\n",
        )
    );
}

#[test]
fn readme_index_keeps_in_progress_issues_and_drops_done_ones() {
    let dir = setup();
    renga(&dir).args(["create", "Work"]).assert().success();
    renga(&dir).args(["create", "Finished"]).assert().success();
    renga(&dir).args(["in-progress", "1"]).assert().success();
    renga(&dir).args(["done", "2"]).assert().success();

    let index = fs::read_to_string(dir.path().join("issues/README.md")).unwrap();
    assert!(
        index.contains("| [1](in-progress/1-work.md) | in-progress |"),
        "{index}"
    );
    assert!(!index.contains("Finished"), "{index}");
}

#[test]
fn in_progress_not_found() {
    let dir = setup();
    renga(&dir)
        .args(["in-progress", "99"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("not found"));
}

#[test]
fn in_progress_rejects_normal_done_issue() {
    let dir = setup();
    renga(&dir).args(["create", "Task"]).assert().success();
    renga(&dir).args(["done", "1"]).assert().success();

    renga(&dir)
        .args(["in-progress", "1"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("not found"));
}

#[test]
fn in_progress_operates_on_misplaced_active_issue_with_warning() {
    let dir = setup();
    fs::write(
        dir.path().join("issues/done/1-misplaced.md"),
        "---\nschema_version: 1\nstatus: pending\npriority: medium\narea: core\nlabels: []\n---\n\n# Misplaced\n",
    )
    .unwrap();

    renga(&dir)
        .args(["in-progress", "1"])
        .assert()
        .success()
        .stderr(predicate::str::contains("stored in done/"));

    assert!(dir
        .path()
        .join("issues/in-progress/1-misplaced.md")
        .exists());
}

#[test]
fn in_progress_multiple_ids() {
    let dir = setup();
    renga(&dir).args(["create", "Task A"]).assert().success();
    renga(&dir).args(["create", "Task B"]).assert().success();

    renga(&dir)
        .args(["in-progress", "1", "2"])
        .assert()
        .success();

    assert!(dir.path().join("issues/in-progress/1-task-a.md").exists());
    assert!(dir.path().join("issues/in-progress/2-task-b.md").exists());
}

#[test]
fn in_progress_partial_failure() {
    let dir = setup();
    renga(&dir).args(["create", "Exists"]).assert().success();

    renga(&dir)
        .args(["in-progress", "1", "99"])
        .assert()
        .failure()
        .stdout(predicate::str::contains("1-exists.md"))
        .stderr(predicate::str::contains("99"))
        .stderr(predicate::str::contains("not found"));

    assert!(dir.path().join("issues/in-progress/1-exists.md").exists());
}

// ── reopen ────────────────────────────────────────────────────────────────────

#[test]
fn reopen_moves_from_done() {
    let dir = setup();
    renga(&dir).args(["create", "Old"]).assert().success();
    renga(&dir).args(["done", "1"]).assert().success();
    renga(&dir)
        .args(["reopen", "1"])
        .assert()
        .success()
        .stdout(predicate::str::contains(native("issues/open/1-old.md")));

    assert!(dir.path().join("issues/open/1-old.md").exists());
    assert!(!dir.path().join("issues/done/1-old.md").exists());

    let content = fs::read_to_string(dir.path().join("issues/open/1-old.md")).unwrap();

    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: medium\n",
            "area:\n",
            "labels: []\n",
            "created_at: <now>\n",
            "---\n",
            "\n",
            "# Old\n",
        )
    );
}

#[test]
fn reopen_rewrites_a_done_issue_filed_under_open_in_place() {
    let dir = setup();
    let path = dir.path().join("issues/open/1-misfiled.md");
    fs::write(&path, "---\nstatus: done\n---\n\n# Misfiled\n").unwrap();

    renga(&dir)
        .args(["reopen", "1"])
        .assert()
        .success()
        .stdout(predicate::str::contains(native(
            "issues/open/1-misfiled.md",
        )));

    let content = fs::read_to_string(&path).unwrap();

    assert_eq!(
        masked(&content),
        concat!("---\n", "status: open\n", "---\n", "\n", "# Misfiled\n",)
    );
}

#[test]
fn reopen_rejects_an_issue_that_is_already_open() {
    let dir = setup();
    renga(&dir).args(["create", "Fresh"]).assert().success();

    renga(&dir)
        .args(["reopen", "1"])
        .assert()
        .failure()
        .stderr(predicate::str::contains(
            "error: issue 1 already exists as an open issue",
        ));

    assert!(dir.path().join("issues/open/1-fresh.md").exists());
}

#[test]
fn reopen_pending_issue() {
    let dir = setup();
    renga(&dir).args(["create", "Blocked"]).assert().success();
    renga(&dir).args(["pending", "1"]).assert().success();
    renga(&dir).args(["reopen", "1"]).assert().success();

    let content = fs::read_to_string(dir.path().join("issues/open/1-blocked.md")).unwrap();

    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: medium\n",
            "area:\n",
            "labels: []\n",
            "created_at: <now>\n",
            "---\n",
            "\n",
            "# Blocked\n",
        )
    );
}

#[test]
fn reopen_in_progress_issue() {
    let dir = setup();
    renga(&dir).args(["create", "Active"]).assert().success();
    renga(&dir).args(["in-progress", "1"]).assert().success();
    renga(&dir).args(["reopen", "1"]).assert().success();

    let content = fs::read_to_string(dir.path().join("issues/open/1-active.md")).unwrap();

    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: medium\n",
            "area:\n",
            "labels: []\n",
            "created_at: <now>\n",
            "started_at: <now>\n",
            "---\n",
            "\n",
            "# Active\n",
        )
    );
}

#[test]
fn reopen_multiple_ids() {
    let dir = setup();
    renga(&dir).args(["create", "First"]).assert().success();
    renga(&dir).args(["create", "Second"]).assert().success();
    renga(&dir).args(["done", "1"]).assert().success();
    renga(&dir).args(["done", "2"]).assert().success();

    renga(&dir).args(["reopen", "1", "2"]).assert().success();

    assert!(dir.path().join("issues/open/1-first.md").exists());
    assert!(dir.path().join("issues/open/2-second.md").exists());
}

#[test]
fn reopen_partial_failure() {
    let dir = setup();
    renga(&dir).args(["create", "Exists"]).assert().success();
    renga(&dir).args(["done", "1"]).assert().success();

    renga(&dir)
        .args(["reopen", "1", "99"])
        .assert()
        .failure()
        .stdout(predicate::str::contains("1-exists.md"))
        .stderr(predicate::str::contains("99"))
        .stderr(predicate::str::contains("not found"));

    assert!(dir.path().join("issues/open/1-exists.md").exists());
}

// ── show ──────────────────────────────────────────────────────────────────────

#[test]
fn show_prints_content() {
    let dir = setup();
    renga(&dir).args(["create", "My Issue"]).assert().success();
    renga(&dir)
        .args(["show", "1"])
        .assert()
        .success()
        .stdout(predicate::str::contains("# My Issue"))
        .stdout(predicate::str::contains("status: open"));
}

#[test]
fn show_json_output() {
    let dir = setup();
    renga(&dir)
        .args(["create", "My Issue", "--area", "core", "--label", "bug"])
        .assert()
        .success();

    renga(&dir)
        .args(["show", "1", "--json"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"id\": \"1\""))
        .stdout(predicate::str::contains("\"area\": \"core\""))
        .stdout(predicate::str::contains("\"status\": \"open\""))
        .stdout(predicate::str::contains("\"bug\""))
        .stdout(predicate::str::contains("\"title\": \"My Issue\""));
}

#[test]
fn show_json_done_issue() {
    let dir = setup();
    renga(&dir).args(["create", "Done Task"]).assert().success();
    renga(&dir).args(["done", "1"]).assert().success();

    renga(&dir)
        .args(["show", "1", "--json"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"status\": \"done\""));
}

#[test]
fn show_not_found() {
    let dir = setup();
    renga(&dir)
        .args(["show", "99"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("not found"));
}

// ── completions ───────────────────────────────────────────────────────────────

#[test]
fn completions_bash() {
    let dir = setup();
    renga(&dir)
        .args(["completions", "bash"])
        .assert()
        .success()
        .stdout(predicate::str::contains("__complete"))
        .stdout(predicate::str::contains("renga"));
}

#[test]
fn completions_zsh() {
    let dir = setup();
    renga(&dir)
        .args(["completions", "zsh"])
        .assert()
        .success()
        .stdout(predicate::str::contains("__complete"))
        .stdout(predicate::str::contains("renga"));
}

#[test]
fn completions_fish() {
    let dir = setup();
    renga(&dir)
        .args(["completions", "fish"])
        .assert()
        .success()
        .stdout(predicate::str::contains("# fish completion for renga"))
        .stdout(predicate::str::contains("complete -c renga -f"))
        .stdout(predicate::str::contains("renga __complete $tokens"));
}

// ── __complete ────────────────────────────────────────────────────────────────

#[test]
fn complete_lists_subcommands() {
    let dir = setup();
    renga(&dir)
        .args(["__complete", "renga", ""])
        .assert()
        .success()
        .stdout(predicate::str::contains("create"))
        .stdout(predicate::str::contains("done"))
        .stdout(predicate::str::contains("list"));
}

#[test]
fn complete_lists_global_flags() {
    let dir = setup();
    renga(&dir)
        .args(["__complete", "renga", "-"])
        .assert()
        .success()
        .stdout(predicate::str::contains("--version\tPrint version"))
        .stdout(predicate::str::contains("--help\tPrint help"));
}

#[test]
fn complete_done_shows_open_issues() {
    let dir = setup();
    renga(&dir).args(["create", "My Task"]).assert().success();

    renga(&dir)
        .args(["__complete", "renga", "done", ""])
        .assert()
        .success()
        .stdout(predicate::str::contains("1\t"))
        .stdout(predicate::str::contains("My Task"));
}

#[test]
fn complete_skips_files_without_an_id_prefix() {
    let dir = setup();
    renga(&dir).args(["create", "My Task"]).assert().success();
    // Digit-led but no `N-slug` hyphen: not a valid issue file name.
    fs::write(dir.path().join("issues/open/5foo.md"), "# Bogus\n").unwrap();

    renga(&dir)
        .args(["__complete", "renga", "done", ""])
        .assert()
        .success()
        .stdout(predicate::str::contains("1\tMy Task"))
        .stdout(predicate::str::contains("5foo").not())
        .stdout(predicate::str::contains("Bogus").not());
}

#[test]
fn complete_includes_directory_issues() {
    let dir = setup();
    renga(&dir)
        .args(["create", "Dir Task", "--dir=true"])
        .assert()
        .success();

    renga(&dir)
        .args(["__complete", "renga", "done", ""])
        .assert()
        .success()
        .stdout(predicate::str::contains("1\tDir Task"));
}

#[test]
fn complete_ignores_files_inside_dir_based_issue() {
    let dir = setup();
    renga(&dir)
        .args(["create", "Dir Task", "--dir=true"])
        .assert()
        .success();
    fs::write(
        dir.path().join("issues/open/1-dir-task/9-design.md"),
        "---\nstatus: open\n---\n\n# Attached design note\n",
    )
    .unwrap();

    renga(&dir)
        .args(["__complete", "renga", "done", ""])
        .assert()
        .success()
        .stdout(predicate::str::contains("1\tDir Task"))
        .stdout(predicate::str::contains("Attached design note").not());
}

#[test]
fn complete_done_filters_on_frontmatter_not_directory() {
    let dir = setup();
    // Frontmatter status is authoritative; the directory is a synchronized
    // layout. An issue parked in `open/` but marked done is not a `done`
    // candidate, and is a `reopen` candidate.
    fs::write(
        dir.path().join("issues/open/5-misplaced.md"),
        "---\nstatus: done\n---\n\n# Misplaced Done\n",
    )
    .unwrap();

    renga(&dir)
        .args(["__complete", "renga", "done", ""])
        .assert()
        .success()
        .stdout(predicate::str::contains("Misplaced Done").not());

    renga(&dir)
        .args(["__complete", "renga", "reopen", ""])
        .assert()
        .success()
        .stdout(predicate::str::contains("5\tMisplaced Done"));
}

#[test]
fn complete_reopen_omits_issues_that_are_not_done() {
    let dir = setup();
    renga(&dir)
        .args(["create", "Still Open"])
        .assert()
        .success();
    renga(&dir).args(["create", "Closed"]).assert().success();
    renga(&dir).args(["done", "2"]).assert().success();

    // `reopen 1` fails with "already exists as an open issue", so 1 must not
    // be offered.
    renga(&dir)
        .args(["__complete", "renga", "reopen", ""])
        .assert()
        .success()
        .stdout(predicate::str::contains("2\tClosed"))
        .stdout(predicate::str::contains("Still Open").not());
}

#[test]
fn complete_places_frontmatterless_issues_by_directory() {
    let dir = setup();
    // With no frontmatter there is no status to read, so the directory decides
    // which commands find the issue: `done` finds 6 but not 7. It then fails
    // on 6, pointing at the missing frontmatter.
    fs::write(
        dir.path().join("issues/open/6-nofm.md"),
        "# No frontmatter open\n",
    )
    .unwrap();
    fs::write(
        dir.path().join("issues/done/7-nofm.md"),
        "# No frontmatter done\n",
    )
    .unwrap();

    renga(&dir)
        .args(["__complete", "renga", "done", ""])
        .assert()
        .success()
        .stdout(predicate::str::contains("6\tNo frontmatter open"))
        .stdout(predicate::str::contains("No frontmatter done").not());

    renga(&dir)
        .args(["done", "6"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("the issue was not moved"));
}

#[test]
fn complete_title_matches_list_for_frontmatter_comments_and_legacy_prefix() {
    let dir = setup();
    fs::write(
        dir.path().join("issues/open/7-legacy.md"),
        "---\n# yaml comment here\nstatus: open\n---\n\n# 007: Legacy Titled\n",
    )
    .unwrap();

    renga(&dir)
        .args(["__complete", "renga", "done", ""])
        .assert()
        .success()
        .stdout(predicate::str::contains("7\tLegacy Titled\n"));
}

#[test]
fn complete_reopen_shows_done_issues() {
    let dir = setup();
    renga(&dir).args(["create", "Old Task"]).assert().success();
    renga(&dir).args(["done", "1"]).assert().success();

    renga(&dir)
        .args(["__complete", "renga", "reopen", ""])
        .assert()
        .success()
        .stdout(predicate::str::contains("1\t"))
        .stdout(predicate::str::contains("Old Task"));
}

#[test]
fn complete_list_status_values() {
    let dir = setup();
    renga(&dir)
        .args(["__complete", "renga", "list", "--status", ""])
        .assert()
        .success()
        .stdout(predicate::str::contains("open\tActive issue"))
        .stdout(predicate::str::contains("pending\tBlocked or deferred"))
        .stdout(predicate::str::contains("done\tThe issue is complete"));
}

#[test]
fn complete_list_flags() {
    let dir = setup();
    renga(&dir)
        .args(["__complete", "renga", "list", ""])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "--status\tFilter by status. Comma-separated:",
        ))
        .stdout(predicate::str::contains("--area\tFilter by area"))
        .stdout(predicate::str::contains("--json\tOutput as JSON"));
}

#[test]
fn complete_completions_shell_names_with_descriptions() {
    let dir = setup();
    renga(&dir)
        .args(["__complete", "renga", "completions", ""])
        .assert()
        .success()
        .stdout(predicate::str::contains("bash\tBash"))
        .stdout(predicate::str::contains("zsh\tZsh"))
        .stdout(predicate::str::contains("fish\tFish"));
}

#[test]
fn complete_create_flags() {
    let dir = setup();
    renga(&dir)
        .args(["__complete", "renga", "create", ""])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            "--id\tIssue ID to use instead of auto-incrementing",
        ))
        .stdout(predicate::str::contains("--priority\tPriority level"))
        .stdout(predicate::str::contains("--label\tLabels to attach"))
        .stdout(predicate::str::contains(
            "--json\tRead issue fields as JSON from stdin",
        ));
}

#[test]
fn complete_create_priority_values_with_descriptions() {
    let dir = setup();
    renga(&dir)
        .args(["__complete", "renga", "create", "--priority", ""])
        .assert()
        .success()
        .stdout(predicate::str::contains("high\tHigh priority"))
        .stdout(predicate::str::contains("medium\tMedium priority"))
        .stdout(predicate::str::contains("low\tLow priority"));
}

#[test]
fn complete_update_shows_open_issues() {
    let dir = setup();
    renga(&dir).args(["create", "My Task"]).assert().success();

    renga(&dir)
        .args(["__complete", "renga", "update", ""])
        .assert()
        .success()
        .stdout(predicate::str::contains("1\t"))
        .stdout(predicate::str::contains("My Task"));
}

#[test]
fn complete_update_flags() {
    let dir = setup();
    renga(&dir)
        .args(["__complete", "renga", "update", ""])
        .assert()
        .success()
        .stdout(predicate::str::contains("--priority\tNew priority level"))
        .stdout(predicate::str::contains("--status\tNew status"))
        .stdout(predicate::str::contains(
            "--json\tRead fields to update as JSON from stdin",
        ))
        .stdout(predicate::str::contains("--append\tAppend text to the end"));
}

#[test]
fn complete_update_priority_values_with_descriptions() {
    let dir = setup();
    renga(&dir)
        .args(["__complete", "renga", "update", "--priority", ""])
        .assert()
        .success()
        .stdout(predicate::str::contains("high\tHigh priority"))
        .stdout(predicate::str::contains("medium\tMedium priority"))
        .stdout(predicate::str::contains("low\tLow priority"));
}

#[test]
fn complete_update_status_values_with_descriptions() {
    let dir = setup();
    renga(&dir)
        .args(["__complete", "renga", "update", "--status", ""])
        .assert()
        .success()
        .stdout(predicate::str::contains("open\tActive issue"))
        .stdout(predicate::str::contains("pending\tBlocked or deferred"))
        .stdout(predicate::str::contains(
            "in-progress\tActively being worked on",
        ));
}

#[test]
fn complete_validate_shows_all_issues_and_flags() {
    let dir = setup();
    renga(&dir).args(["create", "Open Task"]).assert().success();
    renga(&dir).args(["create", "Done Task"]).assert().success();
    renga(&dir).args(["done", "2"]).assert().success();

    renga(&dir)
        .args(["__complete", "renga", "validate", ""])
        .assert()
        .success()
        .stdout(predicate::str::contains("1\t"))
        .stdout(predicate::str::contains("Open Task"))
        .stdout(predicate::str::contains("2\t"))
        .stdout(predicate::str::contains("Done Task"))
        .stdout(predicate::str::contains(
            "--auto-correct\tMove files to the status directory declared in frontmatter",
        ));
}

#[test]
fn reopen_fails_when_open_issue_with_same_name_exists() {
    let dir = setup();
    renga(&dir).args(["create", "Foo"]).assert().success();
    renga(&dir).args(["done", "1"]).assert().success();
    // manually place a file with the same name in issues/
    fs::write(
        dir.path().join("issues/open/1-foo.md"),
        "---\nstatus: open\n---\n\n# Foo\n",
    )
    .unwrap();
    renga(&dir)
        .args(["reopen", "1"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("ID 1 is used by 2 files"));
}

#[test]
fn create_with_labels() {
    let dir = setup();
    renga(&dir)
        .args(["create", "Task", "--label", "bug", "--label", "urgent"])
        .assert()
        .success();

    let content = fs::read_to_string(dir.path().join("issues/open/1-task.md")).unwrap();

    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: medium\n",
            "area:\n",
            "labels: [bug, urgent]\n",
            "created_at: <now>\n",
            "---\n",
            "\n",
            "# Task\n",
        )
    );
}

#[test]
fn create_label_with_comma_fails() {
    let dir = setup();
    renga(&dir)
        .args(["create", "Task", "--label", "bug, urgent"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("invalid character"));
}

#[test]
fn create_with_milestone() {
    let dir = setup();
    renga(&dir)
        .args(["create", "Task", "--milestone", "v1.0"])
        .assert()
        .success();

    let content = fs::read_to_string(dir.path().join("issues/open/1-task.md")).unwrap();

    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: medium\n",
            "area:\n",
            "labels: []\n",
            "milestone: v1.0\n",
            "created_at: <now>\n",
            "---\n",
            "\n",
            "# Task\n",
        )
    );
}

// ── info ──────────────────────────────────────────────────────────────────────

#[test]
fn info_shows_paths_and_defaults() {
    let dir = setup();
    let output = renga(&dir).args(["info"]).assert().success();
    let stdout = String::from_utf8(output.get_output().stdout.clone()).unwrap();
    assert!(stdout.contains("project root:"));
    assert!(stdout.contains("issues dir:"));
    assert!(stdout.contains("not found — using defaults"));
    assert!(stdout.contains("issues_dir"));
    assert!(stdout.contains("area_order"));
    assert!(stdout.contains("area_labels"));
}

#[test]
fn info_shows_config_when_present() {
    let dir = setup();
    fs::write(
        dir.path().join(".renga.yml"),
        "area_order: [core, cli]\narea_labels:\n  core: \"Core\"\n",
    )
    .unwrap();
    let output = renga(&dir).args(["info"]).assert().success();
    let stdout = String::from_utf8(output.get_output().stdout.clone()).unwrap();
    assert!(!stdout.contains("not found"));
    assert!(stdout.contains("core, cli"));
    assert!(stdout.contains("core → \"Core\""));
}

// ── init ──────────────────────────────────────────────────────────────────────

#[test]
fn init_creates_issues_and_done_dirs() {
    let dir = TempDir::new().unwrap();
    renga(&dir)
        .args(["init"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Initialized"));

    assert!(dir.path().join("issues").is_dir());
    assert!(dir.path().join("issues/open").is_dir());
    assert!(dir.path().join("issues/done").is_dir());
    assert!(dir.path().join("issues/pending").is_dir());
    assert!(dir.path().join("issues/in-progress").is_dir());
    assert!(dir.path().join("issues/unknown").is_dir());
}

#[test]
fn init_is_idempotent() {
    let dir = TempDir::new().unwrap();
    renga(&dir).args(["init"]).assert().success();
    renga(&dir)
        .args(["init"])
        .assert()
        .success()
        .stdout(predicate::str::contains("already initialized"));
    assert!(dir.path().join("issues/open").is_dir());
}

// ── create --body - (stdin) ───────────────────────────────────────────────────

#[test]
fn create_body_from_stdin() {
    let dir = setup();
    renga(&dir)
        .args(["create", "My Issue", "--body", "-"])
        .write_stdin("body from stdin\n")
        .assert()
        .success();

    let content = fs::read_to_string(dir.path().join("issues/open/1-my-issue.md")).unwrap();

    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: medium\n",
            "area:\n",
            "labels: []\n",
            "created_at: <now>\n",
            "---\n",
            "\n",
            "# My Issue\n",
            "\n",
            "body from stdin\n",
        )
    );
}

#[test]
fn create_from_json_stdin() {
    let dir = setup();
    renga(&dir)
        .args(["create", "--json"])
        .write_stdin(
            r#"{"title":"JSON Issue","slug":"json-issue","priority":"high","area":"cli","body":"body from json","milestone":"v1","labels":["bug","urgent"]}"#,
        )
        .assert()
        .success()
        .stdout(predicate::str::contains("1-json-issue.md"));

    let content = fs::read_to_string(dir.path().join("issues/open/1-json-issue.md")).unwrap();

    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: high\n",
            "area: cli\n",
            "labels: [bug, urgent]\n",
            "milestone: v1\n",
            "created_at: <now>\n",
            "---\n",
            "\n",
            "# JSON Issue\n",
            "\n",
            "body from json\n",
        )
    );
}

#[test]
fn create_from_json_requires_title() {
    let dir = setup();
    renga(&dir)
        .args(["create", "--json"])
        .write_stdin(r#"{"area":"cli"}"#)
        .assert()
        .failure()
        .stderr(predicate::str::contains("title"));
}

#[test]
fn create_json_rejects_cli_fields() {
    let dir = setup();
    renga(&dir)
        .args(["create", "--json", "--area", "cli"])
        .write_stdin(r#"{"title":"Task"}"#)
        .assert()
        .failure()
        .stderr(predicate::str::contains("--json cannot be combined"));

    renga(&dir)
        .args(["create", "--json", "--priority", "medium"])
        .write_stdin(r#"{"title":"Task"}"#)
        .assert()
        .failure()
        .stderr(predicate::str::contains("--json cannot be combined"));
}

#[test]
fn create_json_rejects_unknown_fields() {
    let dir = setup();
    renga(&dir)
        .args(["create", "--json"])
        .write_stdin(r#"{"title":"Task","label":["bug"]}"#)
        .assert()
        .failure()
        .stderr(predicate::str::contains("unknown field"));
}

// ── create --id ───────────────────────────────────────────────────────────────

#[test]
fn create_with_custom_id() {
    let dir = setup();
    renga(&dir)
        .args(["create", "My Issue", "--id", "99"])
        .assert()
        .success()
        .stdout(predicate::str::contains("99-my-issue.md"));

    assert!(dir.path().join("issues/open/99-my-issue.md").exists());
}

#[test]
fn create_with_custom_id_collision() {
    let dir = setup();
    renga(&dir)
        .args(["create", "First", "--id", "5"])
        .assert()
        .success();
    renga(&dir)
        .args(["create", "Second", "--id", "5", "--slug", "second"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("already exists"));
}

#[test]
fn create_with_custom_id_collides_with_done_dir_based_and_padded_issues() {
    for existing in [
        "issues/done/5-old.md",
        "issues/open/5-dir/README.md",
        "issues/open/00005-padded.md",
    ] {
        let dir = setup();
        let path = dir.path().join(existing);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "---\nstatus: open\n---\n\n# Old\n").unwrap();
        renga(&dir)
            .args(["create", "New", "--id", "5"])
            .assert()
            .failure()
            .stderr(predicate::str::contains("issue 5 already exists"));
    }
}

#[cfg(unix)]
#[test]
fn create_with_custom_id_fails_when_a_directory_cannot_be_read() {
    use std::os::unix::fs::PermissionsExt;
    let dir = setup();
    let hidden = dir.path().join("issues/done/x");
    fs::create_dir_all(&hidden).unwrap();
    fs::write(hidden.join("5-a.md"), "---\nstatus: done\n---\n\n# A\n").unwrap();
    fs::set_permissions(&hidden, fs::Permissions::from_mode(0o000)).unwrap();

    let assert = renga(&dir).args(["create", "B", "--id", "5"]).assert();
    fs::set_permissions(&hidden, fs::Permissions::from_mode(0o755)).unwrap();

    // Run as a user other than root, who could read the directory anyway.
    assert
        .failure()
        .stderr(predicate::str::contains("Permission denied"));
    assert!(!dir.path().join("issues/open/5-b.md").exists());
}

/// Make `path` (a directory or a file) unreadable, run `f`, and restore its
/// permissions so that the temporary directory can be removed. Tests that use
/// it must run as a user other than root, who could read it anyway.
#[cfg(unix)]
fn with_unreadable<T>(path: &std::path::Path, f: impl FnOnce() -> T) -> T {
    use std::os::unix::fs::PermissionsExt;
    let original = fs::metadata(path).unwrap().permissions();
    fs::set_permissions(path, fs::Permissions::from_mode(0o000)).unwrap();
    let result = f();
    fs::set_permissions(path, original).unwrap();
    result
}

/// Set up `issues/done/5-b/README.md`, a directory-based issue, and return
/// its directory.
#[cfg(unix)]
fn dir_based_done_issue_5(dir: &TempDir) -> std::path::PathBuf {
    let issue = dir.path().join("issues/done/5-b");
    fs::create_dir_all(&issue).unwrap();
    fs::write(issue.join("README.md"), "---\nstatus: done\n---\n\n# B\n").unwrap();
    issue
}

#[cfg(unix)]
#[test]
fn create_with_custom_id_fails_when_a_directory_based_issue_cannot_be_read() {
    let dir = setup();
    let issue = dir_based_done_issue_5(&dir);
    let assert = with_unreadable(&issue, || {
        renga(&dir).args(["create", "X", "--id", "5"]).assert()
    });
    assert
        .failure()
        .stderr(predicate::str::contains("cannot read"))
        .stderr(predicate::str::contains("5-b"));
    assert!(!dir.path().join("issues/open/5-x.md").exists());
}

#[cfg(unix)]
#[test]
fn validate_reports_a_directory_that_cannot_be_read() {
    let dir = setup();
    let issue = dir_based_done_issue_5(&dir);
    // Also when other IDs are selected: whether one of them is inside is
    // unknown.
    for args in [&["validate"][..], &["validate", "1"]] {
        let assert = with_unreadable(&issue, || renga(&dir).args(args).assert());
        assert
            .failure()
            .stdout(predicate::str::contains("done/5-b: cannot be read: "))
            .stdout(predicate::str::contains("Permission denied"));
    }
}

#[cfg(unix)]
#[test]
fn validate_reports_an_unreadable_issue_file_and_keeps_checking() {
    let dir = setup();
    let unreadable = dir.path().join("issues/open/1-a.md");
    fs::write(&unreadable, "---\nstatus: open\n---\n\n# A\n").unwrap();
    // Checked after the unreadable file: a done issue filed under open/.
    fs::write(
        dir.path().join("issues/open/2-b.md"),
        "---\nstatus: done\n---\n\n# B\n",
    )
    .unwrap();
    let assert = with_unreadable(&unreadable, || renga(&dir).args(["validate"]).assert());
    assert
        .failure()
        .stdout(predicate::str::contains("open/1-a.md: cannot be read: "))
        .stdout(predicate::str::contains("Permission denied"))
        .stdout(predicate::str::contains(
            "open/2-b.md: status directory mismatch",
        ));
}

#[cfg(unix)]
#[test]
fn validate_counts_an_unreadable_issue_file_for_its_id() {
    let dir = setup();
    let unreadable = dir.path().join("issues/open/1-a.md");
    fs::write(&unreadable, "---\nstatus: open\n---\n\n# A\n").unwrap();
    fs::write(
        dir.path().join("issues/done/1-b.md"),
        "---\nstatus: done\n---\n\n# B\n",
    )
    .unwrap();
    // Selecting the ID still reports the unreadable file, and it still
    // takes its ID.
    let assert = with_unreadable(&unreadable, || renga(&dir).args(["validate", "1"]).assert());
    assert
        .failure()
        .stdout(predicate::str::contains("open/1-a.md: cannot be read: "))
        .stdout(predicate::str::contains("open/1-a.md: duplicate ID"))
        .stdout(predicate::str::contains("done/1-b.md: duplicate ID"));
}

#[cfg(unix)]
#[test]
fn migrate_and_list_warn_about_a_directory_that_cannot_be_read() {
    let dir = setup();
    let hidden = dir.path().join("issues/done/x");
    fs::create_dir_all(&hidden).unwrap();
    fs::write(hidden.join("5-a.md"), "---\nstatus: done\n---\n\n# A\n").unwrap();
    for args in [&["migrate"][..], &["list"]] {
        let assert = with_unreadable(&hidden, || renga(&dir).args(args).assert());
        assert
            .success()
            .stderr(predicate::str::contains("warning:"))
            .stderr(predicate::str::contains("cannot read"))
            .stderr(predicate::str::contains("done/x"));
    }
}

#[test]
fn create_with_id_zero_fails() {
    let dir = setup();
    renga(&dir)
        .args(["create", "Task", "--id", "0"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("positive integer"));
}

#[test]
fn create_with_id_non_numeric_fails() {
    let dir = setup();
    renga(&dir)
        .args(["create", "Task", "--id", "abc"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("positive integer"));
}

#[test]
fn create_with_a_signed_id_fails() {
    let dir = setup();
    renga(&dir)
        .args(["create", "Task", "--id", "+5"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("positive integer"));
    assert_eq!(
        fs::read_dir(dir.path().join("issues/open"))
            .unwrap()
            .count(),
        0
    );
}

#[test]
fn create_with_an_id_too_large_for_a_number_fails() {
    let dir = setup();
    renga(&dir)
        .args(["create", "Task", "--id", "99999999999999999999"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("too large"));
}

#[test]
fn create_json_with_a_zero_padded_id_writes_it_without_padding() {
    let dir = setup();
    renga(&dir)
        .args(["create", "--json"])
        .write_stdin(r#"{"title":"J","id":"0042"}"#)
        .assert()
        .success();
    assert!(dir.path().join("issues/open/42-j.md").is_file());
}

#[test]
fn create_with_a_zero_padded_id_writes_it_without_padding() {
    let dir = setup();
    renga(&dir)
        .args(["create", "Seven", "--id", "007"])
        .assert()
        .success();
    assert!(dir.path().join("issues/open/7-seven.md").is_file());
    renga(&dir)
        .args(["show", "7"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Seven"));
    renga(&dir)
        .args(["create", "Again", "--id", "7"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("issue 7 already exists"));
}

// ── migrate ───────────────────────────────────────────────────────────────────

#[test]
fn migrate_moves_flat_files_to_status_dirs() {
    let dir = TempDir::new().unwrap();
    fs::create_dir_all(dir.path().join("issues")).unwrap();
    fs::write(
        dir.path().join("issues/1-open-task.md"),
        "---\nschema_version: 1\nstatus: open\npriority: medium\narea: core\nlabels: []\n---\n\n# Open Task\n",
    ).unwrap();
    fs::write(
        dir.path().join("issues/2-pending-task.md"),
        "---\nschema_version: 1\nstatus: pending\npriority: medium\narea: core\nlabels: []\n---\n\n# Pending Task\n",
    ).unwrap();
    fs::write(
        dir.path().join("issues/3-no-frontmatter.md"),
        "# No Frontmatter\n",
    )
    .unwrap();

    renga(&dir)
        .args(["migrate"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Migrated 3 issue(s)."));

    assert!(dir.path().join("issues/open/1-open-task.md").exists());
    assert!(dir.path().join("issues/pending/2-pending-task.md").exists());
    assert!(dir
        .path()
        .join("issues/unknown/3-no-frontmatter.md")
        .exists());
    assert!(!dir.path().join("issues/1-open-task.md").exists());
}

#[test]
fn create_writes_type_as_first_frontmatter_key() {
    let dir = setup();
    renga(&dir).args(["create", "Typed"]).assert().success();
    let content = fs::read_to_string(dir.path().join("issues/open/1-typed.md")).unwrap();
    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: medium\n",
            "area:\n",
            "labels: []\n",
            "created_at: <now>\n",
            "---\n",
            "\n",
            "# Typed\n",
        )
    );
}

#[test]
fn migrate_adds_type_to_issues_without_it() {
    let dir = setup();
    let original =
        "---\nschema_version: 1\nstatus: open\narea: core # note\nlabels: []\n---\n\n# Old\n";
    fs::write(dir.path().join("issues/open/1-old.md"), original).unwrap();

    renga(&dir)
        .args(["migrate"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Added type: Issue to 1 issue(s)."))
        .stdout(predicate::str::contains("Migrated").not());

    let content = fs::read_to_string(dir.path().join("issues/open/1-old.md")).unwrap();
    assert_eq!(content, format!("---\ntype: Issue\n{}", &original[4..]));

    renga(&dir)
        .args(["migrate"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Nothing to migrate."));
}

#[test]
fn migrate_leaves_existing_type_and_missing_frontmatter_alone() {
    let dir = setup();
    let note = "---\ntype: Note\nstatus: open\n---\n\n# Note\n";
    let bare = "# No Frontmatter\n";
    fs::write(dir.path().join("issues/open/1-note.md"), note).unwrap();
    fs::write(dir.path().join("issues/unknown/2-bare.md"), bare).unwrap();

    renga(&dir)
        .args(["migrate"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Nothing to migrate."));

    assert_eq!(
        fs::read_to_string(dir.path().join("issues/open/1-note.md")).unwrap(),
        note
    );
    assert_eq!(
        fs::read_to_string(dir.path().join("issues/unknown/2-bare.md")).unwrap(),
        bare
    );
}

#[test]
fn migrate_adds_type_to_dir_based_issue_but_not_its_attachments() {
    let dir = setup();
    let issue_dir = dir.path().join("issues/open/5-bundle");
    fs::create_dir_all(&issue_dir).unwrap();
    fs::write(
        issue_dir.join("README.md"),
        "---\nstatus: open\n---\n\n# Bundle\n",
    )
    .unwrap();
    let attachment = "---\nstatus: open\n---\n\n# Attachment\n";
    fs::write(issue_dir.join("6-attach.md"), attachment).unwrap();

    renga(&dir)
        .args(["migrate"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Added type: Issue to 1 issue(s)."));

    let readme = fs::read_to_string(issue_dir.join("README.md")).unwrap();
    assert!(readme.starts_with("---\ntype: Issue\nstatus: open\n"));
    assert_eq!(
        fs::read_to_string(issue_dir.join("6-attach.md")).unwrap(),
        attachment
    );
}

#[test]
fn migrate_relocates_and_adds_type_in_one_run() {
    let dir = TempDir::new().unwrap();
    fs::create_dir_all(dir.path().join("issues")).unwrap();
    fs::write(
        dir.path().join("issues/1-flat.md"),
        "---\nstatus: pending\n---\n\n# Flat\n",
    )
    .unwrap();

    renga(&dir)
        .args(["migrate"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Migrated 1 issue(s)."))
        .stdout(predicate::str::contains("Added type: Issue to 1 issue(s)."));

    let content = fs::read_to_string(dir.path().join("issues/pending/1-flat.md")).unwrap();

    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "status: pending\n",
            "---\n",
            "\n",
            "# Flat\n",
        )
    );
}

#[test]
fn migrate_nothing_to_migrate() {
    let dir = setup();
    renga(&dir)
        .args(["migrate"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Nothing to migrate."));
}

#[test]
fn migrate_ignores_digit_led_files_without_a_hyphen() {
    // Regression guard: migrate's flat-file filter used to accept any
    // top-level .md file starting with an ASCII digit, without requiring
    // the `N-slug` hyphen separator that the rest of renga's ID grammar
    // (id_prefix) requires. Two such malformed files both migrating
    // successfully but both producing an empty extract_id() collided in
    // migrate's ID-keyed dedup set and undercounted "Migrated N issue(s).".
    // The fix is to only ever treat real `N-slug.md` files as candidates,
    // so malformed files are left untouched (they were never recognized as
    // issues by the rest of the toolchain anyway).
    let dir = TempDir::new().unwrap();
    fs::create_dir_all(dir.path().join("issues")).unwrap();
    fs::write(dir.path().join("issues/5foo.md"), "# No hyphen\n").unwrap();
    fs::write(dir.path().join("issues/7bar.md"), "# No hyphen 2\n").unwrap();

    renga(&dir)
        .args(["migrate"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Nothing to migrate."));

    assert!(dir.path().join("issues/5foo.md").exists());
    assert!(dir.path().join("issues/7bar.md").exists());
}

#[test]
fn migrate_skips_collision() {
    let dir = TempDir::new().unwrap();
    fs::create_dir_all(dir.path().join("issues/open")).unwrap();
    // flat file
    fs::write(
        dir.path().join("issues/1-task.md"),
        "---\nschema_version: 1\nstatus: open\npriority: medium\narea: core\nlabels: []\n---\n\n# Task\n",
    )
    .unwrap();
    // already in open/
    fs::write(
        dir.path().join("issues/open/1-task.md"),
        "---\nschema_version: 1\nstatus: open\npriority: high\narea: core\nlabels: []\n---\n\n# Task (existing)\n",
    )
    .unwrap();

    renga(&dir)
        .args(["migrate"])
        .assert()
        .success()
        .stderr(predicate::str::contains("skipping"));

    // existing file in open/ must be preserved
    let content = fs::read_to_string(dir.path().join("issues/open/1-task.md")).unwrap();
    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: high\n",
            "area: core\n",
            "labels: []\n",
            "---\n",
            "\n",
            "# Task (existing)\n",
        )
    );
}

#[test]
fn update_status_moves_to_in_progress() {
    let dir = setup();
    renga(&dir).args(["create", "Task"]).assert().success();
    renga(&dir)
        .args(["update", "1", "--status", "in-progress"])
        .assert()
        .success();
    assert!(dir.path().join("issues/in-progress/1-task.md").exists());
    assert!(!dir.path().join("issues/open/1-task.md").exists());
}

// ── validate ──────────────────────────────────────────────────────────────────

#[test]
fn validate_clean_issues_exits_ok() {
    let dir = setup();
    renga(&dir).args(["create", "Task One"]).assert().success();
    renga(&dir).args(["create", "Task Two"]).assert().success();
    renga(&dir)
        .args(["validate"])
        .assert()
        .success()
        .stdout(predicate::str::contains("ok"));
}

#[test]
fn validate_detects_unparseable_frontmatter() {
    let dir = setup();
    fs::write(
        dir.path().join("issues/open/1-bad.md"),
        "---\nnot: valid: yaml: [\n---\n\n# Bad\n",
    )
    .unwrap();
    renga(&dir)
        .args(["validate"])
        .assert()
        .failure()
        .stdout(predicate::str::contains("unparseable frontmatter"));
}

#[test]
fn validate_detects_duplicate_ids() {
    let dir = setup();
    fs::write(
        dir.path().join("issues/open/1-first.md"),
        "---\nschema_version: 1\nstatus: open\npriority: medium\narea: core\nlabels: []\n---\n\n# First\n",
    )
    .unwrap();
    fs::write(
        dir.path().join("issues/open/1-second.md"),
        "---\nschema_version: 1\nstatus: open\npriority: medium\narea: core\nlabels: []\n---\n\n# Second\n",
    )
    .unwrap();
    renga(&dir)
        .args(["validate"])
        .assert()
        .failure()
        .stdout(predicate::str::contains("duplicate ID"));
}

#[test]
fn validate_id_only_checks_selected_issue() {
    let dir = setup();
    fs::write(
        dir.path().join("issues/open/1-good.md"),
        "---\nschema_version: 1\nstatus: open\npriority: medium\narea: core\nlabels: []\n---\n\n# Good\n",
    )
    .unwrap();
    fs::write(
        dir.path().join("issues/open/2-bad.md"),
        "---\nnot: valid: yaml: [\n---\n\n# Bad\n",
    )
    .unwrap();
    renga(&dir)
        .args(["validate", "1"])
        .assert()
        .success()
        .stdout(predicate::str::contains("ok"));
}

#[test]
fn validate_selected_id_detects_duplicate_candidates() {
    let dir = setup();
    fs::write(
        dir.path().join("issues/open/1-first.md"),
        "---\nschema_version: 1\nstatus: open\npriority: medium\narea: core\nlabels: []\n---\n\n# First\n",
    )
    .unwrap();
    fs::write(
        dir.path().join("issues/done/1-second.md"),
        "---\nschema_version: 1\nstatus: done\npriority: medium\narea: core\nlabels: []\n---\n\n# Second\n",
    )
    .unwrap();
    renga(&dir)
        .args(["validate", "1"])
        .assert()
        .failure()
        .stdout(predicate::str::contains("duplicate ID"));
}

#[test]
fn validate_selected_id_detects_duplicate_even_when_frontmatter_is_bad() {
    let dir = setup();
    fs::write(
        dir.path().join("issues/open/1-first.md"),
        "---\nschema_version: 1\nstatus: open\npriority: medium\narea: core\nlabels: []\n---\n\n# First\n",
    )
    .unwrap();
    fs::write(
        dir.path().join("issues/done/1-bad.md"),
        "---\nnot: valid: yaml: [\n---\n\n# Bad\n",
    )
    .unwrap();
    renga(&dir)
        .args(["validate", "1"])
        .assert()
        .failure()
        .stdout(predicate::str::contains("unparseable frontmatter"))
        .stdout(predicate::str::contains("duplicate ID"));
}

#[test]
fn validate_selected_missing_id_fails() {
    let dir = setup();
    renga(&dir)
        .args(["validate", "99"])
        .assert()
        .failure()
        .stdout(predicate::str::contains("issue not found"));
}

#[test]
fn validate_warns_on_missing_schema_version() {
    let dir = setup();
    fs::write(
        dir.path().join("issues/open/1-old.md"),
        "---\nstatus: open\npriority: medium\narea: core\nlabels: []\n---\n\n# Old\n",
    )
    .unwrap();
    renga(&dir)
        .args(["validate"])
        .assert()
        .success()
        .stdout(predicate::str::contains("missing schema_version"));
}

#[test]
fn validate_detects_invalid_status_value() {
    let dir = setup();
    fs::write(
        dir.path().join("issues/open/1-bad-status.md"),
        "---\nschema_version: 1\nstatus: garbage\npriority: medium\narea: core\nlabels: []\n---\n\n# Bad Status\n",
    )
    .unwrap();
    renga(&dir)
        .args(["validate"])
        .assert()
        .failure()
        .stdout(predicate::str::contains("invalid status value"));
}

#[test]
fn validate_finds_a_status_key_written_with_a_space_or_quotes() {
    let dir = setup();
    fs::write(
        dir.path().join("issues/done/1-spaced.md"),
        "---\nschema_version: 1\nstatus : done\n---\n\n# Spaced\n",
    )
    .unwrap();
    fs::write(
        dir.path().join("issues/done/2-quoted.md"),
        "---\nschema_version: 1\n\"status\": done\n---\n\n# Quoted\n",
    )
    .unwrap();
    renga(&dir)
        .args(["validate"])
        .assert()
        .success()
        .stdout(predicate::str::contains("missing status").not());
}

#[test]
fn validate_reports_a_status_key_nested_under_another_key_as_missing() {
    let dir = setup();
    fs::write(
        dir.path().join("issues/done/1-nested.md"),
        "---\nschema_version: 1\nextra:\n  status: done\n---\n\n# Nested\n",
    )
    .unwrap();
    renga(&dir)
        .args(["validate"])
        .assert()
        .failure()
        .stdout(predicate::str::contains("missing status"));
}

#[test]
fn a_dash_line_right_after_the_opening_one_closes_an_empty_frontmatter() {
    let dir = setup();
    fs::write(
        dir.path().join("issues/open/1-marker.md"),
        "---\n---\nstatus: open\n---\n\n# Marker\n",
    )
    .unwrap();
    // `status: open` is body text, so `show` reads the title from the body,
    // validate sees no status key, and `done` has no key to edit.
    renga(&dir)
        .args(["show", "1", "--json"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"title\": \"Marker\""));
    renga(&dir)
        .args(["validate"])
        .assert()
        .failure()
        .stdout(predicate::str::contains(native(
            "open/1-marker.md: missing status",
        )));
    renga(&dir)
        .args(["done", "1"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("frontmatter has no keys to edit"));
    assert!(dir.path().join("issues/open/1-marker.md").exists());
}

#[test]
fn validate_reports_an_empty_status_as_missing_and_does_not_move_the_issue() {
    let dir = setup();
    fs::write(
        dir.path().join("issues/done/1-empty-status.md"),
        "---\nschema_version: 1\nstatus:\n---\n\n# Empty Status\n",
    )
    .unwrap();
    renga(&dir)
        .args(["validate", "--auto-correct"])
        .assert()
        .failure()
        .stdout(predicate::str::contains("missing status"));

    assert!(dir.path().join("issues/done/1-empty-status.md").exists());
    assert!(!dir.path().join("issues/open/1-empty-status.md").exists());
}

#[test]
fn validate_reports_an_empty_status_as_missing_in_open_too() {
    let dir = setup();
    fs::write(
        dir.path().join("issues/open/1-empty-status.md"),
        "---\nschema_version: 1\nstatus:\n---\n\n# Empty Status\n",
    )
    .unwrap();
    renga(&dir)
        .args(["validate"])
        .assert()
        .failure()
        .stdout(predicate::str::contains("missing status"));
}

#[test]
fn validate_detects_missing_status() {
    let dir = setup();
    fs::write(
        dir.path().join("issues/done/1-missing-status.md"),
        "---\nschema_version: 1\npriority: medium\narea: core\nlabels: []\n---\n\n# Missing Status\n",
    )
    .unwrap();
    renga(&dir)
        .args(["validate", "1", "--auto-correct"])
        .assert()
        .failure()
        .stdout(predicate::str::contains("missing status"));

    assert!(dir.path().join("issues/done/1-missing-status.md").exists());
    assert!(!dir.path().join("issues/open/1-missing-status.md").exists());
}

#[test]
fn validate_detects_status_directory_mismatch() {
    let dir = setup();
    fs::write(
        dir.path().join("issues/done/1-mismatch.md"),
        "---\nschema_version: 1\nstatus: open\npriority: medium\narea: core\nlabels: []\n---\n\n# Mismatch\n",
    )
    .unwrap();
    renga(&dir)
        .args(["validate"])
        .assert()
        .failure()
        .stdout(predicate::str::contains("status directory mismatch"));
}

#[test]
fn validate_auto_correct_moves_to_frontmatter_status_directory() {
    let dir = setup();
    fs::write(
        dir.path().join("issues/done/1-mismatch.md"),
        "---\nschema_version: 1\nstatus: open\npriority: medium\narea: core\nlabels: []\n---\n\n# Mismatch\n",
    )
    .unwrap();
    renga(&dir)
        .args(["validate", "1", "--auto-correct"])
        .assert()
        .success()
        .stdout(predicate::str::contains(native(
            "corrected: done/1-mismatch.md -> open/1-mismatch.md",
        )));

    assert!(dir.path().join("issues/open/1-mismatch.md").exists());
    assert!(!dir.path().join("issues/done/1-mismatch.md").exists());
}

#[test]
fn validate_without_issues_dir_fails() {
    let dir = TempDir::new().unwrap();
    renga(&dir)
        .args(["validate"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("issues directory not found"));
}

// ── update ────────────────────────────────────────────────────────────────────

#[test]
fn update_priority() {
    let dir = setup();
    renga(&dir).args(["create", "Task"]).assert().success();
    renga(&dir)
        .args(["update", "1", "--priority", "high"])
        .assert()
        .success();
    let content = fs::read_to_string(dir.path().join("issues/open/1-task.md")).unwrap();
    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: high\n",
            "area:\n",
            "labels: []\n",
            "created_at: <now>\n",
            "---\n",
            "\n",
            "# Task\n",
        )
    );
}

#[test]
fn update_area() {
    let dir = setup();
    renga(&dir).args(["create", "Task"]).assert().success();
    renga(&dir)
        .args(["update", "1", "--area", "core"])
        .assert()
        .success();
    let content = fs::read_to_string(dir.path().join("issues/open/1-task.md")).unwrap();
    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: medium\n",
            "area: core\n",
            "labels: []\n",
            "created_at: <now>\n",
            "---\n",
            "\n",
            "# Task\n",
        )
    );
}

#[test]
fn update_milestone_adds_missing_field() {
    let dir = setup();
    renga(&dir).args(["create", "Task"]).assert().success();
    renga(&dir)
        .args(["update", "1", "--milestone", "v1"])
        .assert()
        .success();
    let content = fs::read_to_string(dir.path().join("issues/open/1-task.md")).unwrap();
    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: medium\n",
            "area:\n",
            "labels: []\n",
            "created_at: <now>\n",
            "milestone: v1\n",
            "---\n",
            "\n",
            "# Task\n",
        )
    );
}

#[test]
fn update_rejects_unparseable_frontmatter() {
    let dir = setup();
    let path = dir.path().join("issues/open/1-bad.md");
    let original = "---\nnot: valid: yaml: [\n---\n\n# Bad\n";
    fs::write(&path, original).unwrap();
    renga(&dir)
        .args(["update", "1", "--milestone", "v1"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("invalid frontmatter"));
    assert_eq!(fs::read_to_string(path).unwrap(), original);
}

#[test]
fn update_labels() {
    let dir = setup();
    renga(&dir).args(["create", "Task"]).assert().success();
    renga(&dir)
        .args(["update", "1", "--label", "bug", "--label", "urgent"])
        .assert()
        .success();
    let content = fs::read_to_string(dir.path().join("issues/open/1-task.md")).unwrap();
    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: medium\n",
            "area:\n",
            "labels: [bug, urgent]\n",
            "created_at: <now>\n",
            "---\n",
            "\n",
            "# Task\n",
        )
    );
}

#[test]
fn update_body() {
    let dir = setup();
    renga(&dir).args(["create", "Task"]).assert().success();
    renga(&dir)
        .args(["update", "1", "--body", "new body text"])
        .assert()
        .success();
    let content = fs::read_to_string(dir.path().join("issues/open/1-task.md")).unwrap();
    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: medium\n",
            "area:\n",
            "labels: []\n",
            "created_at: <now>\n",
            "---\n",
            "\n",
            "# Task\n",
            "\n",
            "new body text\n",
        )
    );
}

#[test]
fn update_append_adds_text_after_the_body_and_keeps_the_rest() {
    let dir = setup();
    renga(&dir)
        .args(["create", "Task", "--body", "first"])
        .assert()
        .success();
    let path = dir.path().join("issues/open/1-task.md");
    let before = fs::read_to_string(&path).unwrap();
    renga(&dir)
        .args(["update", "1", "--append", "second"])
        .assert()
        .success();
    renga(&dir)
        .args(["update", "1", "--append", "third"])
        .assert()
        .success();
    let after = fs::read_to_string(&path).unwrap();
    assert_eq!(
        after,
        format!("{}\n\nsecond\n\nthird\n", before.trim_end_matches('\n'))
    );
}

#[test]
fn update_append_takes_text_that_starts_with_a_dash() {
    let dir = setup();
    renga(&dir).args(["create", "Task"]).assert().success();
    renga(&dir)
        .args(["update", "1", "--append", "- item"])
        .assert()
        .success();
    let content = fs::read_to_string(dir.path().join("issues/open/1-task.md")).unwrap();
    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: medium\n",
            "area:\n",
            "labels: []\n",
            "created_at: <now>\n",
            "---\n",
            "\n",
            "# Task\n",
            "\n",
            "- item\n",
        )
    );
}

#[test]
fn update_append_reads_stdin() {
    let dir = setup();
    renga(&dir).args(["create", "Task"]).assert().success();
    renga(&dir)
        .args(["update", "1", "--append", "-"])
        .write_stdin("from stdin\n")
        .assert()
        .success();
    let content = fs::read_to_string(dir.path().join("issues/open/1-task.md")).unwrap();
    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: medium\n",
            "area:\n",
            "labels: []\n",
            "created_at: <now>\n",
            "---\n",
            "\n",
            "# Task\n",
            "\n",
            "from stdin\n",
        )
    );
}

#[test]
fn update_append_cannot_be_combined_with_body() {
    let dir = setup();
    renga(&dir).args(["create", "Task"]).assert().success();
    renga(&dir)
        .args(["update", "1", "--body", "x", "--append", "y"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("cannot be used with"));
}

#[test]
fn update_append_rejects_blank_text_and_keeps_the_file() {
    let dir = setup();
    renga(&dir).args(["create", "Task"]).assert().success();
    let path = dir.path().join("issues/open/1-task.md");
    let before = fs::read_to_string(&path).unwrap();
    renga(&dir)
        .args(["update", "1", "--append", " \n\n"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("nothing to append"));
    assert_eq!(fs::read_to_string(&path).unwrap(), before);
}

#[test]
fn update_json_append() {
    let dir = setup();
    renga(&dir).args(["create", "Task"]).assert().success();
    renga(&dir)
        .args(["update", "1", "--json"])
        .write_stdin(r#"{"append":"log entry"}"#)
        .assert()
        .success();
    let content = fs::read_to_string(dir.path().join("issues/open/1-task.md")).unwrap();
    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: medium\n",
            "area:\n",
            "labels: []\n",
            "created_at: <now>\n",
            "---\n",
            "\n",
            "# Task\n",
            "\n",
            "log entry\n",
        )
    );
}

#[test]
fn update_json_rejects_body_with_append() {
    let dir = setup();
    renga(&dir).args(["create", "Task"]).assert().success();
    renga(&dir)
        .args(["update", "1", "--json"])
        .write_stdin(r#"{"body":"x","append":"y"}"#)
        .assert()
        .failure()
        .stderr(predicate::str::contains(
            "body and append cannot be combined",
        ));
}

#[test]
fn update_append_goes_last_after_other_fields() {
    let dir = setup();
    renga(&dir)
        .args(["create", "Task", "--body", "first"])
        .assert()
        .success();
    renga(&dir)
        .args([
            "update", "1", "New", "--status", "pending", "--append", "log",
        ])
        .assert()
        .success();
    let content = fs::read_to_string(dir.path().join("issues/pending/1-task.md")).unwrap();
    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: pending\n",
            "priority: medium\n",
            "area:\n",
            "labels: []\n",
            "created_at: <now>\n",
            "---\n",
            "\n",
            "# New\n",
            "\n",
            "first\n",
            "\n",
            "log\n",
        )
    );
}

#[test]
fn update_append_writes_to_a_directory_issue() {
    let dir = setup();
    renga(&dir)
        .args(["create", "Task", "--dir=true"])
        .assert()
        .success();
    renga(&dir)
        .args(["update", "1", "--append", "log"])
        .assert()
        .success();
    let content = fs::read_to_string(dir.path().join("issues/open/1-task/README.md")).unwrap();
    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: medium\n",
            "area:\n",
            "labels: []\n",
            "created_at: <now>\n",
            "---\n",
            "\n",
            "# Task\n",
            "\n",
            "log\n",
        )
    );
}

#[test]
fn update_append_cannot_be_combined_with_json() {
    let dir = setup();
    renga(&dir).args(["create", "Task"]).assert().success();
    renga(&dir)
        .args(["update", "1", "--json", "--append", "y"])
        .write_stdin("{}")
        .assert()
        .failure()
        .stderr(predicate::str::contains("--json cannot be combined"));
}

#[test]
fn update_append_cannot_be_combined_with_dir() {
    let dir = setup();
    renga(&dir).args(["create", "Task"]).assert().success();
    renga(&dir)
        .args(["update", "1", "--dir=true", "--append", "y"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("--dir cannot be combined"));
}

#[test]
fn update_title_keeps_one_blank_line_before_the_heading() {
    let dir = setup();
    renga(&dir)
        .args(["create", "A", "--body", "b"])
        .assert()
        .success();
    for title in ["B", "C"] {
        renga(&dir).args(["update", "1", title]).assert().success();
    }
    let content = fs::read_to_string(dir.path().join("issues/open/1-a.md")).unwrap();
    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: medium\n",
            "area:\n",
            "labels: []\n",
            "created_at: <now>\n",
            "---\n",
            "\n",
            "# C\n",
            "\n",
            "b\n",
        )
    );
}

#[test]
fn update_title_without_a_heading_writes_one_blank_line_on_each_side() {
    let dir = setup();
    renga(&dir).args(["create", "A"]).assert().success();
    let path = dir.path().join("issues/open/1-a.md");
    let content = fs::read_to_string(&path).unwrap();
    let (fm, _) = content.rsplit_once("\n---\n").unwrap();
    fs::write(&path, format!("{fm}\n---\n\n\n\nno heading\n")).unwrap();
    renga(&dir).args(["update", "1", "T"]).assert().success();
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        format!("{fm}\n---\n\n# T\n\nno heading\n")
    );
}

#[test]
fn update_rejects_a_title_with_a_body_that_has_its_own_heading() {
    let dir = setup();
    renga(&dir).args(["create", "Task"]).assert().success();
    let path = dir.path().join("issues/open/1-task.md");
    let before = fs::read_to_string(&path).unwrap();
    renga(&dir)
        .args(["update", "1", "G", "--body", "# H\n\nzz"])
        .assert()
        .failure()
        .stderr(predicate::str::contains(
            "a title cannot be combined with a body that has its own level-1 heading",
        ));
    renga(&dir)
        .args(["update", "1", "--json"])
        .write_stdin(r##"{"title":"G","body":"# H\n\nzz"}"##)
        .assert()
        .failure()
        .stderr(predicate::str::contains("a title cannot be combined"));
    assert_eq!(fs::read_to_string(&path).unwrap(), before);
}

#[test]
fn update_accepts_a_title_with_a_body_that_has_only_a_subheading() {
    let dir = setup();
    renga(&dir).args(["create", "Task"]).assert().success();
    renga(&dir)
        .args(["update", "1", "New", "--body", "## Sub\n\nx"])
        .assert()
        .success();
    let content = fs::read_to_string(dir.path().join("issues/open/1-task.md")).unwrap();
    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: medium\n",
            "area:\n",
            "labels: []\n",
            "created_at: <now>\n",
            "---\n",
            "\n",
            "# New\n",
            "\n",
            "## Sub\n",
            "\n",
            "x\n",
        )
    );
}

#[test]
fn a_hash_line_inside_a_code_block_is_not_the_title() {
    let dir = setup();
    renga(&dir).args(["create", "Task"]).assert().success();
    let body = "Steps:\n\n```sh\n# install deps\nmake\n```";
    renga(&dir)
        .args(["update", "1", "--body", body])
        .assert()
        .success();
    renga(&dir)
        .args(["list"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Task"))
        .stdout(predicate::str::contains("install deps").not());
    renga(&dir)
        .args(["update", "1", "New", "--body", body])
        .assert()
        .success();
    let content = fs::read_to_string(dir.path().join("issues/open/1-task.md")).unwrap();
    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: medium\n",
            "area:\n",
            "labels: []\n",
            "created_at: <now>\n",
            "---\n",
            "\n",
            "# New\n",
            "\n",
            "Steps:\n",
            "\n",
            "```sh\n",
            "# install deps\n",
            "make\n",
            "```\n",
        )
    );
}

#[test]
fn update_title_positional() {
    let dir = setup();
    renga(&dir).args(["create", "Old Title"]).assert().success();
    renga(&dir)
        .args(["update", "1", "New Title"])
        .assert()
        .success();
    let content = fs::read_to_string(dir.path().join("issues/open/1-old-title.md")).unwrap();
    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: medium\n",
            "area:\n",
            "labels: []\n",
            "created_at: <now>\n",
            "---\n",
            "\n",
            "# New Title\n",
        )
    );
}

#[test]
fn update_body_preserves_existing_title() {
    let dir = setup();
    renga(&dir).args(["create", "My Issue"]).assert().success();
    renga(&dir)
        .args(["update", "1", "--body", "description without heading"])
        .assert()
        .success();
    let content = fs::read_to_string(dir.path().join("issues/open/1-my-issue.md")).unwrap();
    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: medium\n",
            "area:\n",
            "labels: []\n",
            "created_at: <now>\n",
            "---\n",
            "\n",
            "# My Issue\n",
            "\n",
            "description without heading\n",
        )
    );
}

#[test]
fn the_title_is_the_first_top_level_heading_as_commonmark_reads_it() {
    let dir = setup();
    let path = dir.path().join("issues/open/1-t.md");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    for (body, title) in [
        ("<!--\n# draft\n-->\n\n# Real\n", "Real"),
        ("> # quoted\n\n- # listed\n\n# Real\n", "Real"),
        ("   # Indented ##\n", "Indented"),
        ("Setext\n===\n\ntext\n", "Setext"),
    ] {
        fs::write(&path, format!("---\nstatus: open\n---\n\n{body}")).unwrap();
        renga(&dir)
            .args(["show", "1", "--json"])
            .assert()
            .success()
            .stdout(predicate::str::contains(format!("\"title\": \"{title}\"")));
    }
}

#[test]
fn update_title_replaces_only_the_heading_lines() {
    let dir = setup();
    let path = dir.path().join("issues/open/1-t.md");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    for (body, expected) in [
        // A `#` line inside a comment is left alone, and the other lines
        // keep their CRLF line breaks.
        (
            "<!--\n# draft\n-->\n\n  # Old #\r\n\r\ntext\r\n",
            "<!--\n# draft\n-->\n\n# New\r\n\r\ntext\r\n",
        ),
        ("Old\n===\n\ntext\n", "# New\n\ntext\n"),
        ("text\n\n# Old", "text\n\n# New"),
        // Lines that end in CR alone are lines too.
        ("intro\r# Old\rrest\r", "intro\r# New\rrest\r"),
        // An empty `#` heading is the heading to replace.
        ("#\n\n# Later\n", "# New\n\n# Later\n"),
    ] {
        fs::write(&path, format!("---\nstatus: open\n---\n\n{body}")).unwrap();
        renga(&dir).args(["update", "1", "New"]).assert().success();
        let content = fs::read_to_string(&path).unwrap();
        assert_eq!(
            content,
            format!("---\nstatus: open\n---\n\n{expected}"),
            "{body:?}"
        );
    }
}

#[test]
fn update_body_finds_its_heading_as_commonmark_reads_it() {
    let dir = setup();
    renga(&dir).args(["create", "Original"]).assert().success();
    // A setext heading is a heading, so a title cannot come with it.
    renga(&dir)
        .args(["update", "1", "New", "--body", "Notes\n===\n\ntext"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("its own level-1 heading"));
    // A `#` line inside a comment is not, so the title goes in front.
    renga(&dir)
        .args(["update", "1", "New", "--body", "<!--\n# draft\n-->"])
        .assert()
        .success();
    let content = fs::read_to_string(dir.path().join("issues/open/1-original.md")).unwrap();
    assert!(
        content.ends_with("---\n\n# New\n\n<!--\n# draft\n-->\n"),
        "{content:?}"
    );
}

#[test]
fn update_body_drops_blank_lines_around_the_text() {
    let dir = setup();
    renga(&dir).args(["create", "T"]).assert().success();
    let path = dir.path().join("issues/open/1-t.md");
    for (body, expected) in [
        ("\n \n# H\n\ntext\n\t\n\n", "# H\n\ntext\n"),
        ("\n    code\n\n", "# H\n\n    code\n"),
        ("  \n\n", "# H\n"),
    ] {
        renga(&dir)
            .args(["update", "1", "--body", body])
            .assert()
            .success();
        let content = fs::read_to_string(&path).unwrap();
        assert!(
            content.ends_with(&format!("---\n\n{expected}")),
            "{body:?}: {content:?}"
        );
    }
}

#[test]
fn create_drops_blank_lines_around_the_body() {
    let dir = setup();
    renga(&dir)
        .args(["create", "A", "--body", "\n \t\n    code\n\n"])
        .assert()
        .success();
    renga(&dir)
        .args(["create", "--json"])
        .write_stdin(r#"{"title": "B", "body": "\n\nb\n \n"}"#)
        .assert()
        .success();
    let a = fs::read_to_string(dir.path().join("issues/open/1-a.md")).unwrap();
    assert!(a.ends_with("---\n\n# A\n\n    code\n"), "{a:?}");
    let b = fs::read_to_string(dir.path().join("issues/open/2-b.md")).unwrap();
    assert!(b.ends_with("---\n\n# B\n\nb\n"), "{b:?}");
}

#[test]
fn update_title_keeps_a_body_of_spaces() {
    let dir = setup();
    let path = dir.path().join("issues/open/1-t.md");
    fs::write(&path, "---\nstatus: open\n---\n\n   \n").unwrap();
    renga(&dir).args(["update", "1", "New"]).assert().success();
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "---\nstatus: open\n---\n\n# New\n\n   \n"
    );
}

#[test]
fn update_title_on_a_file_without_a_body_writes_only_the_heading() {
    let dir = setup();
    let path = dir.path().join("issues/open/1-t.md");
    fs::write(&path, "---\nstatus: open\n---\n").unwrap();
    renga(&dir).args(["update", "1", "New"]).assert().success();
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "---\nstatus: open\n---\n\n# New\n"
    );
}

#[test]
fn update_body_without_a_heading_names_a_flat_issue_after_its_file() {
    let dir = setup();
    let path = dir.path().join("issues/open/1-no-title.md");
    fs::write(&path, "---\nstatus: open\n---\n\nno heading\n").unwrap();
    renga(&dir)
        .args(["update", "1", "--body", "text"])
        .assert()
        .success();
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "---\nstatus: open\n---\n\n# 1-no-title\n\ntext\n"
    );
}

#[test]
fn update_body_without_a_heading_names_a_directory_issue_after_its_directory() {
    let dir = setup();
    let readme = dir.path().join("issues/open/1-with-files/README.md");
    fs::create_dir_all(readme.parent().unwrap()).unwrap();
    fs::write(&readme, "---\nstatus: open\n---\n\nno heading\n").unwrap();
    renga(&dir)
        .args(["update", "1", "--body", "text"])
        .assert()
        .success();
    assert_eq!(
        fs::read_to_string(&readme).unwrap(),
        "---\nstatus: open\n---\n\n# 1-with-files\n\ntext\n"
    );
}

#[test]
fn update_title_and_body_together() {
    let dir = setup();
    renga(&dir).args(["create", "Original"]).assert().success();
    renga(&dir)
        .args(["update", "1", "Updated Title", "--body", "new body text"])
        .assert()
        .success();
    let content = fs::read_to_string(dir.path().join("issues/open/1-original.md")).unwrap();
    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: medium\n",
            "area:\n",
            "labels: []\n",
            "created_at: <now>\n",
            "---\n",
            "\n",
            "# Updated Title\n",
            "\n",
            "new body text\n",
        )
    );
}

#[test]
fn update_title_with_a_line_break_and_a_body_without_heading_keeps_the_first_line() {
    // Only the first line of such a title reaches the heading. Titles with a
    // line break are to be refused (#330); until then this pins down what
    // renga writes.
    let dir = setup();
    renga(&dir).args(["create", "Original"]).assert().success();
    for (title, heading) in [("A\nB", "# A\n"), ("A\r", "# A\n"), ("\nX", "# \n")] {
        renga(&dir)
            .args(["update", "1", title, "--body", "text"])
            .assert()
            .success();
        let content = fs::read_to_string(dir.path().join("issues/open/1-original.md")).unwrap();
        let body = content.split_once("---\n\n").unwrap().1;
        assert_eq!(body, format!("{heading}\ntext\n"), "{title:?}");
    }
}

#[test]
fn update_body_with_heading_uses_provided_heading() {
    let dir = setup();
    renga(&dir).args(["create", "My Issue"]).assert().success();
    renga(&dir)
        .args(["update", "1", "--body", "# New Heading\n\nbody text"])
        .assert()
        .success();
    let content = fs::read_to_string(dir.path().join("issues/open/1-my-issue.md")).unwrap();
    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: medium\n",
            "area:\n",
            "labels: []\n",
            "created_at: <now>\n",
            "---\n",
            "\n",
            "# New Heading\n",
            "\n",
            "body text\n",
        )
    );
}

#[test]
fn update_add_label() {
    let dir = setup();
    renga(&dir)
        .args(["create", "Task", "--label", "bug"])
        .assert()
        .success();
    renga(&dir)
        .args(["update", "1", "--add-label", "urgent"])
        .assert()
        .success();
    let content = fs::read_to_string(dir.path().join("issues/open/1-task.md")).unwrap();
    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: medium\n",
            "area:\n",
            "labels: [bug, urgent]\n",
            "created_at: <now>\n",
            "---\n",
            "\n",
            "# Task\n",
        )
    );
}

#[test]
fn update_remove_label() {
    let dir = setup();
    renga(&dir)
        .args(["create", "Task", "--label", "bug", "--label", "urgent"])
        .assert()
        .success();
    renga(&dir)
        .args(["update", "1", "--remove-label", "urgent"])
        .assert()
        .success();
    let content = fs::read_to_string(dir.path().join("issues/open/1-task.md")).unwrap();
    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: medium\n",
            "area:\n",
            "labels: [bug]\n",
            "created_at: <now>\n",
            "---\n",
            "\n",
            "# Task\n",
        )
    );
}

#[test]
fn update_add_label_no_duplicates() {
    let dir = setup();
    renga(&dir)
        .args(["create", "Task", "--label", "bug"])
        .assert()
        .success();
    renga(&dir)
        .args(["update", "1", "--add-label", "bug"])
        .assert()
        .success();
    let content = fs::read_to_string(dir.path().join("issues/open/1-task.md")).unwrap();
    assert_eq!(content.matches("bug").count(), 1);
}

#[test]
fn update_status_moves_file() {
    let dir = setup();
    renga(&dir).args(["create", "Task"]).assert().success();
    assert!(dir.path().join("issues/open/1-task.md").exists());

    renga(&dir)
        .args(["update", "1", "--status", "pending"])
        .assert()
        .success();

    assert!(dir.path().join("issues/pending/1-task.md").exists());
    assert!(!dir.path().join("issues/open/1-task.md").exists());
    let content = fs::read_to_string(dir.path().join("issues/pending/1-task.md")).unwrap();
    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: pending\n",
            "priority: medium\n",
            "area:\n",
            "labels: []\n",
            "created_at: <now>\n",
            "---\n",
            "\n",
            "# Task\n",
        )
    );
}

#[test]
fn update_status_moves_done_issue_to_pending() {
    let dir = setup();
    renga(&dir).args(["create", "Task"]).assert().success();
    renga(&dir).args(["done", "1"]).assert().success();
    assert!(dir.path().join("issues/done/1-task.md").exists());

    renga(&dir)
        .args(["update", "1", "--status", "pending"])
        .assert()
        .success();

    assert!(!dir.path().join("issues/done/1-task.md").exists());
    assert!(dir.path().join("issues/pending/1-task.md").exists());
    let content = fs::read_to_string(dir.path().join("issues/pending/1-task.md")).unwrap();
    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: pending\n",
            "priority: medium\n",
            "area:\n",
            "labels: []\n",
            "created_at: <now>\n",
            "---\n",
            "\n",
            "# Task\n",
        )
    );
}

#[test]
fn update_operates_on_misplaced_active_issue_with_warning() {
    let dir = setup();
    fs::write(
        dir.path().join("issues/done/1-misplaced.md"),
        "---\nschema_version: 1\nstatus: open\npriority: medium\narea: core\nlabels: []\n---\n\n# Misplaced\n",
    )
    .unwrap();

    renga(&dir)
        .args(["update", "1", "--assignee", "alice"])
        .assert()
        .success()
        .stderr(predicate::str::contains("stored in done/"));

    // update relocates to the canonical directory for the frontmatter status
    // as a side effect (self-healing), so the file no longer sits under done/.
    assert!(!dir.path().join("issues/done/1-misplaced.md").exists());
    let content = fs::read_to_string(dir.path().join("issues/open/1-misplaced.md")).unwrap();
    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: medium\n",
            "area: core\n",
            "labels: []\n",
            "assignee: alice\n",
            "---\n",
            "\n",
            "# Misplaced\n",
        )
    );
}

#[test]
fn update_can_edit_normal_done_issue() {
    let dir = setup();
    renga(&dir).args(["create", "Task"]).assert().success();
    renga(&dir).args(["done", "1"]).assert().success();

    renga(&dir)
        .args(["update", "1", "--assignee", "alice"])
        .assert()
        .success();

    let content = fs::read_to_string(dir.path().join("issues/done/1-task.md")).unwrap();

    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: done\n",
            "priority: medium\n",
            "area:\n",
            "labels: []\n",
            "created_at: <now>\n",
            "closed_at: <now>\n",
            "assignee: alice\n",
            "---\n",
            "\n",
            "# Task\n",
        )
    );
}

#[test]
fn update_can_edit_dir_based_done_issue() {
    let dir = setup();
    renga(&dir)
        .args(["create", "Task", "--dir=true"])
        .assert()
        .success();
    renga(&dir).args(["done", "1"]).assert().success();

    renga(&dir)
        .args(["update", "1", "--assignee", "alice"])
        .assert()
        .success();

    let content = fs::read_to_string(dir.path().join("issues/done/1-task/README.md")).unwrap();

    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: done\n",
            "priority: medium\n",
            "area:\n",
            "labels: []\n",
            "created_at: <now>\n",
            "closed_at: <now>\n",
            "assignee: alice\n",
            "---\n",
            "\n",
            "# Task\n",
        )
    );
}

#[test]
fn update_rejects_done_issue_missing_status_field() {
    let dir = setup();
    fs::write(
        dir.path().join("issues/done/1-task.md"),
        "---\nschema_version: 1\npriority: medium\narea: core\nlabels: []\n---\n\n# Task\n",
    )
    .unwrap();

    renga(&dir)
        .args(["update", "1", "--assignee", "alice"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("not found"));
}

#[test]
fn edit_can_edit_normal_done_issue() {
    let dir = setup();
    renga(&dir).args(["create", "Task"]).assert().success();
    renga(&dir).args(["done", "1"]).assert().success();

    renga(&dir)
        .env("EDITOR", "true")
        .args(["edit", "1"])
        .assert()
        .success();
}

#[test]
fn edit_can_edit_dir_based_done_issue() {
    let dir = setup();
    renga(&dir)
        .args(["create", "Task", "--dir=true"])
        .assert()
        .success();
    renga(&dir).args(["done", "1"]).assert().success();

    renga(&dir)
        .env("EDITOR", "true")
        .args(["edit", "1"])
        .assert()
        .success();
}

#[test]
fn update_not_found() {
    let dir = setup();
    renga(&dir)
        .args(["update", "99", "--priority", "high"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("99"));
}

#[test]
fn update_body_preserves_frontmatter() {
    let dir = setup();
    renga(&dir)
        .args(["create", "Task", "--area", "core", "--priority", "high"])
        .assert()
        .success();
    renga(&dir)
        .args(["update", "1", "--body", "updated body"])
        .assert()
        .success();
    let content = fs::read_to_string(dir.path().join("issues/open/1-task.md")).unwrap();
    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: high\n",
            "area: core\n",
            "labels: []\n",
            "created_at: <now>\n",
            "---\n",
            "\n",
            "# Task\n",
            "\n",
            "updated body\n",
        )
    );
}

#[test]
fn update_body_from_stdin() {
    let dir = setup();
    renga(&dir).args(["create", "Task"]).assert().success();
    renga(&dir)
        .args(["update", "1", "--body", "-"])
        .write_stdin("stdin body\n")
        .assert()
        .success();
    let content = fs::read_to_string(dir.path().join("issues/open/1-task.md")).unwrap();
    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: medium\n",
            "area:\n",
            "labels: []\n",
            "created_at: <now>\n",
            "---\n",
            "\n",
            "# Task\n",
            "\n",
            "stdin body\n",
        )
    );
}

#[test]
fn update_from_json_stdin() {
    let dir = setup();
    renga(&dir)
        .args(["create", "Task", "--label", "old", "--milestone", "v1"])
        .assert()
        .success();
    renga(&dir)
        .args(["update", "1", "--json"])
        .write_stdin(
            r#"{"title":"JSON Title","priority":"low","area":"core","status":"pending","milestone":"v2","labels":["new"],"add_labels":["urgent"],"body":"json body"}"#,
        )
        .assert()
        .success()
        .stdout(predicate::str::contains(native("issues/pending/1-task.md")));

    let content = fs::read_to_string(dir.path().join("issues/pending/1-task.md")).unwrap();

    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: pending\n",
            "priority: low\n",
            "area: core\n",
            "labels: [new, urgent]\n",
            "milestone: v2\n",
            "created_at: <now>\n",
            "---\n",
            "\n",
            "# JSON Title\n",
            "\n",
            "json body\n",
        )
    );
}

#[test]
fn update_from_json_rejects_invalid_json() {
    let dir = setup();
    renga(&dir).args(["create", "Task"]).assert().success();
    renga(&dir)
        .args(["update", "1", "--json"])
        .write_stdin("{")
        .assert()
        .failure()
        .stderr(predicate::str::contains("failed to parse JSON input"));
}

#[test]
fn update_json_rejects_cli_fields() {
    let dir = setup();
    renga(&dir).args(["create", "Task"]).assert().success();
    renga(&dir)
        .args(["update", "1", "--json", "--priority", "high"])
        .write_stdin(r#"{"area":"cli"}"#)
        .assert()
        .failure()
        .stderr(predicate::str::contains("--json cannot be combined"));
}

#[test]
fn update_json_rejects_unknown_fields() {
    let dir = setup();
    renga(&dir).args(["create", "Task"]).assert().success();
    renga(&dir)
        .args(["update", "1", "--json"])
        .write_stdin(r#"{"add_label":["urgent"]}"#)
        .assert()
        .failure()
        .stderr(predicate::str::contains("unknown field"));
}

#[test]
fn edit_not_found_fails() {
    let dir = setup();
    std::env::set_var("EDITOR", "true");
    renga(&dir)
        .args(["edit", "99"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("99"));
}

#[test]
fn edit_opens_editor() {
    let dir = setup();
    renga(&dir).args(["create", "Task"]).assert().success();
    renga(&dir)
        .env("EDITOR", "true")
        .args(["edit", "1"])
        .assert()
        .success();
}

#[test]
fn edit_operates_on_misplaced_active_issue_with_warning() {
    let dir = setup();
    fs::write(
        dir.path().join("issues/done/1-misplaced.md"),
        "---\nschema_version: 1\nstatus: open\npriority: medium\narea: core\nlabels: []\n---\n\n# Misplaced\n",
    )
    .unwrap();

    renga(&dir)
        .env("EDITOR", "true")
        .args(["edit", "1"])
        .assert()
        .success()
        .stderr(predicate::str::contains("stored in done/"));
}

// ── assignee ──────────────────────────────────────────────────────────────────

#[test]
fn create_with_assignee() {
    let dir = setup();
    renga(&dir)
        .args(["create", "Task", "--assignee", "alice"])
        .assert()
        .success();
    let content = fs::read_to_string(dir.path().join("issues/open/1-task.md")).unwrap();
    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: medium\n",
            "area:\n",
            "labels: []\n",
            "assignee: alice\n",
            "created_at: <now>\n",
            "---\n",
            "\n",
            "# Task\n",
        )
    );
}

#[test]
fn create_without_assignee_omits_field() {
    let dir = setup();
    renga(&dir).args(["create", "Task"]).assert().success();
    let content = fs::read_to_string(dir.path().join("issues/open/1-task.md")).unwrap();
    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: medium\n",
            "area:\n",
            "labels: []\n",
            "created_at: <now>\n",
            "---\n",
            "\n",
            "# Task\n",
        )
    );
}

#[test]
fn update_sets_assignee() {
    let dir = setup();
    renga(&dir).args(["create", "Task"]).assert().success();
    renga(&dir)
        .args(["update", "1", "--assignee", "bob"])
        .assert()
        .success();
    let content = fs::read_to_string(dir.path().join("issues/open/1-task.md")).unwrap();
    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: medium\n",
            "area:\n",
            "labels: []\n",
            "created_at: <now>\n",
            "assignee: bob\n",
            "---\n",
            "\n",
            "# Task\n",
        )
    );
}

#[test]
fn list_filters_by_assignee() {
    let dir = setup();
    renga(&dir)
        .args(["create", "Task A", "--assignee", "alice"])
        .assert()
        .success();
    renga(&dir).args(["create", "Task B"]).assert().success();
    let output = renga(&dir)
        .args(["list", "--assignee", "alice"])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let out = String::from_utf8(output).unwrap();
    assert!(out.contains("Task A"));
    assert!(!out.contains("Task B"));
}

#[test]
fn list_json_includes_assignee() {
    let dir = setup();
    renga(&dir)
        .args(["create", "Task", "--assignee", "alice"])
        .assert()
        .success();
    renga(&dir)
        .args(["list", "--json"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"assignee\": \"alice\""));
}

#[test]
fn show_json_includes_assignee() {
    let dir = setup();
    renga(&dir)
        .args(["create", "Task", "--assignee", "alice"])
        .assert()
        .success();
    renga(&dir)
        .args(["show", "1", "--json"])
        .assert()
        .success()
        .stdout(predicate::str::contains("\"assignee\": \"alice\""));
}

#[test]
fn create_json_with_assignee() {
    let dir = setup();
    renga(&dir)
        .args(["create", "--json"])
        .write_stdin(r#"{"title": "Task", "assignee": "alice"}"#)
        .assert()
        .success();
    let content = fs::read_to_string(dir.path().join("issues/open/1-task.md")).unwrap();
    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: medium\n",
            "area:\n",
            "labels: []\n",
            "assignee: alice\n",
            "created_at: <now>\n",
            "---\n",
            "\n",
            "# Task\n",
        )
    );
}

#[test]
fn update_clears_assignee() {
    let dir = setup();
    renga(&dir)
        .args(["create", "Task", "--assignee", "alice"])
        .assert()
        .success();
    renga(&dir)
        .args(["update", "1", "--assignee", ""])
        .assert()
        .success();
    let content = fs::read_to_string(dir.path().join("issues/open/1-task.md")).unwrap();
    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: medium\n",
            "area:\n",
            "labels: []\n",
            "created_at: <now>\n",
            "---\n",
            "\n",
            "# Task\n",
        )
    );
}

#[test]
fn update_clears_milestone() {
    let dir = setup();
    renga(&dir)
        .args(["create", "Task", "--milestone", "v1"])
        .assert()
        .success();
    renga(&dir)
        .args(["update", "1", "--milestone", ""])
        .assert()
        .success();
    let content = fs::read_to_string(dir.path().join("issues/open/1-task.md")).unwrap();
    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: medium\n",
            "area:\n",
            "labels: []\n",
            "created_at: <now>\n",
            "---\n",
            "\n",
            "# Task\n",
        )
    );
}

#[test]
fn update_json_with_assignee() {
    let dir = setup();
    renga(&dir).args(["create", "Task"]).assert().success();
    renga(&dir)
        .args(["update", "1", "--json"])
        .write_stdin(r#"{"assignee": "charlie"}"#)
        .assert()
        .success();
    let content = fs::read_to_string(dir.path().join("issues/open/1-task.md")).unwrap();
    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: medium\n",
            "area:\n",
            "labels: []\n",
            "created_at: <now>\n",
            "assignee: charlie\n",
            "---\n",
            "\n",
            "# Task\n",
        )
    );
}

#[test]
fn update_json_clears_assignee() {
    let dir = setup();
    renga(&dir)
        .args(["create", "Task", "--assignee", "alice"])
        .assert()
        .success();
    renga(&dir)
        .args(["update", "1", "--json"])
        .write_stdin(r#"{"assignee": ""}"#)
        .assert()
        .success();
    let content = fs::read_to_string(dir.path().join("issues/open/1-task.md")).unwrap();
    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: medium\n",
            "area:\n",
            "labels: []\n",
            "created_at: <now>\n",
            "---\n",
            "\n",
            "# Task\n",
        )
    );
}

#[test]
fn update_json_clears_milestone() {
    let dir = setup();
    renga(&dir)
        .args(["create", "Task", "--milestone", "v1"])
        .assert()
        .success();
    renga(&dir)
        .args(["update", "1", "--json"])
        .write_stdin(r#"{"milestone": ""}"#)
        .assert()
        .success();
    let content = fs::read_to_string(dir.path().join("issues/open/1-task.md")).unwrap();
    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: medium\n",
            "area:\n",
            "labels: []\n",
            "created_at: <now>\n",
            "---\n",
            "\n",
            "# Task\n",
        )
    );
}

// ── directory-based issues ────────────────────────────────────────────────────

#[test]
fn create_dir_creates_directory_with_readme() {
    let dir = setup();
    renga(&dir)
        .args(["create", "My Issue", "--dir=true"])
        .assert()
        .success()
        .stdout(predicate::str::contains(native("1-my-issue/README.md")));

    let readme = dir.path().join("issues/open/1-my-issue/README.md");
    assert!(readme.exists());
    let content = fs::read_to_string(&readme).unwrap();
    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: medium\n",
            "area:\n",
            "labels: []\n",
            "created_at: <now>\n",
            "---\n",
            "\n",
            "# My Issue\n",
        )
    );
}

#[test]
fn create_dir_next_id_counts_directory_issues() {
    let dir = setup();
    renga(&dir)
        .args(["create", "First", "--dir=true"])
        .assert()
        .success();
    renga(&dir)
        .args(["create", "Second"])
        .assert()
        .success()
        .stdout(predicate::str::contains("2-second.md"));
}

#[test]
fn update_dir_true_expands_file_to_directory() {
    let dir = setup();
    renga(&dir).args(["create", "Task"]).assert().success();
    renga(&dir)
        .args(["update", "1", "--dir=true"])
        .assert()
        .success()
        .stdout(predicate::str::contains(native("1-task/README.md")));

    assert!(!dir.path().join("issues/open/1-task.md").exists());
    assert!(dir.path().join("issues/open/1-task/README.md").exists());
}

#[test]
fn update_dir_false_collapses_directory_to_file() {
    let dir = setup();
    renga(&dir)
        .args(["create", "Task", "--dir=true"])
        .assert()
        .success();
    renga(&dir)
        .args(["update", "1", "--dir=false"])
        .assert()
        .success()
        .stdout(predicate::str::contains("1-task.md"));

    assert!(!dir.path().join("issues/open/1-task").exists());
    assert!(dir.path().join("issues/open/1-task.md").exists());
}

#[test]
fn update_dir_false_fails_when_extra_files_present() {
    let dir = setup();
    renga(&dir)
        .args(["create", "Task", "--dir=true"])
        .assert()
        .success();
    fs::write(dir.path().join("issues/open/1-task/notes.md"), "extra file").unwrap();
    renga(&dir)
        .args(["update", "1", "--dir=false"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("README.md"));
}

#[test]
fn done_moves_directory_issue_to_done() {
    let dir = setup();
    renga(&dir)
        .args(["create", "Task", "--dir=true"])
        .assert()
        .success();
    renga(&dir)
        .args(["done", "1"])
        .assert()
        .success()
        .stdout(predicate::str::contains(native("done/1-task/README.md")));

    assert!(!dir.path().join("issues/open/1-task").exists());
    let readme = dir.path().join("issues/done/1-task/README.md");
    assert!(readme.exists());
    let content = fs::read_to_string(&readme).unwrap();
    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: done\n",
            "priority: medium\n",
            "area:\n",
            "labels: []\n",
            "created_at: <now>\n",
            "closed_at: <now>\n",
            "---\n",
            "\n",
            "# Task\n",
        )
    );
}

#[test]
fn list_includes_directory_issues() {
    let dir = setup();
    renga(&dir)
        .args(["create", "Dir Issue", "--dir=true"])
        .assert()
        .success();
    renga(&dir)
        .args(["list"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Dir Issue"));
}

#[test]
fn show_works_for_directory_issue() {
    let dir = setup();
    renga(&dir)
        .args(["create", "Dir Task", "--dir=true"])
        .assert()
        .success();
    renga(&dir)
        .args(["show", "1"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Dir Task"));
}

#[test]
fn update_status_moves_directory_issue() {
    let dir = setup();
    renga(&dir)
        .args(["create", "Task", "--dir=true"])
        .assert()
        .success();
    renga(&dir)
        .args(["update", "1", "--status", "pending"])
        .assert()
        .success()
        .stdout(predicate::str::contains(native("pending/1-task/README.md")));

    assert!(!dir.path().join("issues/open/1-task").exists());
    assert!(dir.path().join("issues/pending/1-task/README.md").exists());
}

#[test]
fn update_dir_cannot_be_combined_with_other_fields() {
    let dir = setup();
    renga(&dir).args(["create", "Task"]).assert().success();
    renga(&dir)
        .args(["update", "1", "--dir=true", "--priority", "high"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("--dir"));
}

#[test]
fn update_dir_true_already_dir_fails() {
    let dir = setup();
    renga(&dir)
        .args(["create", "Task", "--dir=true"])
        .assert()
        .success();
    renga(&dir)
        .args(["update", "1", "--dir=true"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("already a directory"));
}

#[test]
fn validate_auto_correct_moves_directory_issue_to_correct_status() {
    let dir = setup();
    renga(&dir)
        .args(["create", "Task", "--dir=true"])
        .assert()
        .success();
    // Manually place the directory in the wrong status folder
    let open_dir = dir.path().join("issues/open/1-task");
    let done_dir = dir.path().join("issues/done/1-task");
    fs::create_dir_all(&done_dir).unwrap();
    fs::rename(&open_dir, &done_dir).unwrap();
    // But frontmatter still says open — validate should correct it
    let readme = done_dir.join("README.md");
    let content = fs::read_to_string(&readme).unwrap();
    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: medium\n",
            "area:\n",
            "labels: []\n",
            "created_at: <now>\n",
            "---\n",
            "\n",
            "# Task\n",
        )
    );
    // leave frontmatter status as "open" (it was created as open)

    renga(&dir)
        .args(["validate", "--auto-correct"])
        .assert()
        .success()
        .stdout(predicate::str::contains("corrected:"));

    assert!(dir.path().join("issues/open/1-task/README.md").exists());
    assert!(!dir.path().join("issues/done/1-task").exists());
}

/// Create `issues/open/1-task/` holding an attachment named like an issue file
/// and one without frontmatter. See issue #241.
fn dir_based_issue_with_attachments(dir: &TempDir) {
    renga(dir)
        .args(["create", "Dir Task", "--dir=true"])
        .assert()
        .success();
    fs::write(
        dir.path().join("issues/open/1-dir-task/9-design.md"),
        "---\nstatus: open\npriority: high\n---\n\n# Attached design note\n",
    )
    .unwrap();
    fs::write(
        dir.path().join("issues/open/1-dir-task/3-notes.md"),
        "just notes, no frontmatter\n",
    )
    .unwrap();
}

#[test]
fn list_ignores_files_inside_dir_based_issue() {
    let dir = setup();
    dir_based_issue_with_attachments(&dir);

    renga(&dir)
        .args(["list"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Dir Task"))
        .stdout(predicate::str::contains("Attached design note").not());
}

#[test]
fn done_does_not_move_attachment_out_of_dir_based_issue() {
    let dir = setup();
    dir_based_issue_with_attachments(&dir);

    renga(&dir).args(["done", "9"]).assert().failure();

    assert!(dir
        .path()
        .join("issues/open/1-dir-task/9-design.md")
        .exists());
    assert!(!dir.path().join("issues/done/9-design.md").exists());
    assert!(dir.path().join("issues/open/1-dir-task/README.md").exists());
}

#[test]
fn create_does_not_skip_ids_reserved_by_attachments() {
    let dir = setup();
    dir_based_issue_with_attachments(&dir);

    renga(&dir).args(["create", "Next"]).assert().success();

    assert!(dir.path().join("issues/open/2-next.md").exists());
}

#[test]
fn validate_ignores_files_inside_dir_based_issue() {
    let dir = setup();
    dir_based_issue_with_attachments(&dir);

    // `3-notes.md` has no frontmatter; validate must not report it as an error.
    renga(&dir).args(["validate"]).assert().success();
}

/// Create `issues/2024-q1/open/1-q1-task.md` under `group_by: [area]`. Area
/// "2024 Q1" slugs to `2024-q1`, which reads as an issue ID prefix — the area
/// directory must not be confused with directory-based issue 2024.
fn id_prefixed_area_layout(dir: &TempDir) {
    fs::write(dir.path().join(".renga.yml"), "group_by: [area]\n").unwrap();
    renga(dir)
        .args(["create", "Q1 task", "--area", "2024 Q1"])
        .assert()
        .success();
    assert!(dir.path().join("issues/2024-q1/open/1-q1-task.md").exists());
}

#[test]
fn list_includes_issues_under_numeric_prefixed_area() {
    let dir = setup();
    // `2024-q1` carries an ID prefix; the area directory must not be mistaken
    // for a directory-based issue, which would hide everything under it.
    id_prefixed_area_layout(&dir);

    renga(&dir)
        .args(["list"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Q1 task"));
}

#[test]
fn create_does_not_skip_ids_reserved_by_an_area_directory() {
    let dir = setup();
    id_prefixed_area_layout(&dir);

    // `2024-q1/` is an area, not issue 2024 — the next ID is 2, not 2025.
    renga(&dir).args(["create", "New"]).assert().success();

    assert!(dir.path().join("issues/open/2-new.md").exists());
}

#[test]
fn done_keeps_an_id_prefixed_area_grouping() {
    let dir = setup();
    id_prefixed_area_layout(&dir);

    renga(&dir).args(["done", "1"]).assert().success();

    assert!(dir.path().join("issues/2024-q1/done/1-q1-task.md").exists());
}

#[test]
fn done_does_not_create_a_reserved_name_area_directory() {
    let dir = setup();
    fs::write(dir.path().join(".renga.yml"), "group_by: [area]\n").unwrap();
    fs::write(
        dir.path().join("issues/open/1-task.md"),
        "---\nschema_version: 1\nstatus: open\npriority: medium\narea: done\nlabels: []\n---\n\n# Task\n",
    )
    .unwrap();

    renga(&dir)
        .args(["done", "1"])
        .assert()
        .success()
        .stderr(predicate::str::contains(
            "warning: filing under done/ without the area grouping",
        ));

    assert!(dir.path().join("issues/done/1-task.md").exists());
    assert!(!dir.path().join("issues/done/done/1-task.md").exists());
}

#[test]
fn list_warns_instead_of_silently_dropping_an_unreadable_issue() {
    let dir = setup();
    renga(&dir).args(["create", "Readable"]).assert().success();
    // A directory-based issue whose README.md is a directory cannot be read.
    fs::create_dir_all(dir.path().join("issues/open/2-broken/README.md")).unwrap();

    renga(&dir)
        .args(["list"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Readable"))
        .stderr(predicate::str::contains("warning: cannot read"));
}

#[test]
fn list_includes_issues_under_area_holding_its_own_readme() {
    let dir = setup();
    id_prefixed_area_layout(&dir);
    // An area README must not make the area look like a directory-based issue.
    fs::write(
        dir.path().join("issues/2024-q1/README.md"),
        "# 2024 Q1 area notes\n",
    )
    .unwrap();

    renga(&dir)
        .args(["list"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Q1 task"));
}

// ── group_by ──────────────────────────────────────────────────────────────────

#[test]
fn create_places_issue_under_area_when_group_by_configured() {
    let dir = setup();
    fs::write(dir.path().join(".renga.yml"), "group_by: [area]\n").unwrap();
    renga(&dir)
        .args(["create", "Task", "--area", "core"])
        .assert()
        .success()
        .stdout(predicate::str::contains(native(
            "issues/core/open/1-task.md",
        )));
    assert!(dir.path().join("issues/core/open/1-task.md").exists());
    assert!(!dir.path().join("issues/open/1-task.md").exists());
}

#[test]
fn create_falls_back_to_flat_when_area_empty_under_group_by() {
    let dir = setup();
    fs::write(dir.path().join(".renga.yml"), "group_by: [area]\n").unwrap();
    renga(&dir).args(["create", "Task"]).assert().success();
    assert!(dir.path().join("issues/open/1-task.md").exists());
}

#[test]
fn create_rejects_reserved_area_name_under_group_by() {
    let dir = setup();
    fs::write(dir.path().join(".renga.yml"), "group_by: [area]\n").unwrap();
    renga(&dir)
        .args(["create", "Task", "--area", "Done"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("reserved"));
}

#[test]
fn update_status_change_relocates_across_area_bucket() {
    let dir = setup();
    fs::write(dir.path().join(".renga.yml"), "group_by: [area]\n").unwrap();
    renga(&dir)
        .args(["create", "Task", "--area", "core"])
        .assert()
        .success();
    renga(&dir)
        .args(["update", "1", "--status", "pending"])
        .assert()
        .success();
    assert!(dir.path().join("issues/core/pending/1-task.md").exists());
    assert!(!dir.path().join("issues/core/open/1-task.md").exists());
}

#[test]
fn update_area_change_relocates_file() {
    let dir = setup();
    fs::write(dir.path().join(".renga.yml"), "group_by: [area]\n").unwrap();
    renga(&dir)
        .args(["create", "Task", "--area", "core"])
        .assert()
        .success();
    renga(&dir)
        .args(["update", "1", "--area", "backend"])
        .assert()
        .success();
    assert!(dir.path().join("issues/backend/open/1-task.md").exists());
    assert!(!dir.path().join("issues/core/open/1-task.md").exists());
}

#[test]
fn update_rejects_reserved_area_name_under_group_by() {
    let dir = setup();
    fs::write(dir.path().join(".renga.yml"), "group_by: [area]\n").unwrap();
    renga(&dir)
        .args(["create", "Task", "--area", "core"])
        .assert()
        .success();
    renga(&dir)
        .args(["update", "1", "--area", "Open"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("reserved"));
}

#[test]
fn done_moves_within_area_bucket() {
    let dir = setup();
    fs::write(dir.path().join(".renga.yml"), "group_by: [area]\n").unwrap();
    renga(&dir)
        .args(["create", "Task", "--area", "core"])
        .assert()
        .success();
    renga(&dir).args(["done", "1"]).assert().success();
    assert!(dir.path().join("issues/core/done/1-task.md").exists());
}

#[test]
fn pending_moves_within_area_bucket() {
    let dir = setup();
    fs::write(dir.path().join(".renga.yml"), "group_by: [area]\n").unwrap();
    renga(&dir)
        .args(["create", "Task", "--area", "core"])
        .assert()
        .success();
    renga(&dir).args(["pending", "1"]).assert().success();
    assert!(dir.path().join("issues/core/pending/1-task.md").exists());
}

#[test]
fn in_progress_moves_within_area_bucket() {
    let dir = setup();
    fs::write(dir.path().join(".renga.yml"), "group_by: [area]\n").unwrap();
    renga(&dir)
        .args(["create", "Task", "--area", "core"])
        .assert()
        .success();
    renga(&dir).args(["in-progress", "1"]).assert().success();
    assert!(dir
        .path()
        .join("issues/core/in-progress/1-task.md")
        .exists());
}

#[test]
fn done_multiple_ids_across_different_areas() {
    // Regression guard: the per-status commands used to compute their
    // destination directory once outside the per-id loop. Under group_by
    // each issue's destination depends on its own area, so passing multiple
    // ids from different areas in one invocation must place each correctly.
    let dir = setup();
    fs::write(dir.path().join(".renga.yml"), "group_by: [area]\n").unwrap();
    renga(&dir)
        .args(["create", "First", "--area", "core"])
        .assert()
        .success();
    renga(&dir)
        .args(["create", "Second", "--area", "backend"])
        .assert()
        .success();

    renga(&dir).args(["done", "1", "2"]).assert().success();

    assert!(dir.path().join("issues/core/done/1-first.md").exists());
    assert!(dir.path().join("issues/backend/done/2-second.md").exists());
}

#[test]
fn reopen_relocates_within_area_bucket() {
    let dir = setup();
    fs::write(dir.path().join(".renga.yml"), "group_by: [area]\n").unwrap();
    renga(&dir)
        .args(["create", "Task", "--area", "core"])
        .assert()
        .success();
    renga(&dir).args(["done", "1"]).assert().success();
    renga(&dir).args(["reopen", "1"]).assert().success();
    assert!(dir.path().join("issues/core/open/1-task.md").exists());
    assert!(!dir.path().join("issues/core/done/1-task.md").exists());
}

#[test]
fn reopen_refuses_to_move_onto_a_leftover_that_is_not_an_issue() {
    let dir = setup();
    // A directory issue under done/, and a leftover directory of the same
    // name under open/ that has no README.md, so it is not an issue.
    fs::create_dir_all(dir.path().join("issues/done/1-foo")).unwrap();
    fs::write(
        dir.path().join("issues/done/1-foo/README.md"),
        "---\nstatus: done\n---\n\n# Foo\n",
    )
    .unwrap();
    fs::create_dir_all(dir.path().join("issues/open/1-foo")).unwrap();
    fs::write(dir.path().join("issues/open/1-foo/note.txt"), "left over\n").unwrap();

    renga(&dir)
        .args(["reopen", "1"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("already exists as an open issue"));

    assert!(dir.path().join("issues/done/1-foo/README.md").exists());
    assert!(!dir.path().join("issues/open/1-foo/README.md").exists());
}

#[test]
fn reopen_rejects_an_id_that_is_not_a_number() {
    let dir = setup();
    renga(&dir)
        .args(["reopen", "abc"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("invalid issue ID: abc"));
}

#[test]
fn done_refuses_an_id_used_by_an_open_and_a_done_file_and_overwrites_neither() {
    let dir = setup();
    let open = dir.path().join("issues/open/1-foo.md");
    let done = dir.path().join("issues/done/1-foo.md");
    let open_content = "---\nstatus: open\n---\n\n# Open copy\n";
    let done_content = "---\nstatus: done\n---\n\n# Done copy\n";
    fs::write(&open, open_content).unwrap();
    fs::write(&done, done_content).unwrap();

    renga(&dir)
        .args(["done", "1"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("ID 1 is used by 2 files"));

    assert_eq!(fs::read_to_string(&open).unwrap(), open_content);
    assert_eq!(fs::read_to_string(&done).unwrap(), done_content);
}

#[test]
fn commands_on_one_id_refuse_an_id_used_by_files_in_different_areas() {
    let dir = setup();
    fs::write(dir.path().join(".renga.yml"), "group_by: [area]\n").unwrap();
    fs::create_dir_all(dir.path().join("issues/api/open")).unwrap();
    fs::create_dir_all(dir.path().join("issues/core/open")).unwrap();
    let api = dir.path().join("issues/api/open/1-foo.md");
    let core = dir.path().join("issues/core/open/1-foo.md");
    let content = "---\nstatus: open\npriority: low\narea: core\n---\n\n# Foo\n";
    fs::write(&api, content).unwrap();
    fs::write(&core, content).unwrap();

    for args in [
        &["done", "1"][..],
        &["pending", "1"],
        &["in-progress", "1"],
        &["update", "1", "--priority", "high"],
        &["edit", "1"],
        &["show", "1"],
    ] {
        renga(&dir)
            .args(args)
            // `edit` must fail before it opens an editor.
            .env("EDITOR", "false")
            .assert()
            .failure()
            .stderr(predicate::str::contains("ID 1 is used by 2 files"))
            .stderr(predicate::str::contains(native("api/open/1-foo.md")))
            .stderr(predicate::str::contains(native("core/open/1-foo.md")))
            .stderr(predicate::str::contains("renga validate 1"));
    }

    assert_eq!(fs::read_to_string(&api).unwrap(), content);
    assert_eq!(fs::read_to_string(&core).unwrap(), content);
}

#[test]
fn reopen_refuses_an_id_used_by_files_in_different_areas() {
    let dir = setup();
    fs::write(dir.path().join(".renga.yml"), "group_by: [area]\n").unwrap();
    fs::create_dir_all(dir.path().join("issues/api/open")).unwrap();
    fs::create_dir_all(dir.path().join("issues/core/done")).unwrap();
    let misplaced = dir.path().join("issues/api/open/1-foo.md");
    let done = dir.path().join("issues/core/done/1-foo.md");
    fs::write(&misplaced, "---\nstatus: open\narea: core\n---\n\n# Foo\n").unwrap();
    fs::write(&done, "---\nstatus: done\narea: core\n---\n\n# Foo\n").unwrap();

    renga(&dir)
        .args(["reopen", "1"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("ID 1 is used by 2 files"))
        .stderr(predicate::str::contains("renga validate 1"));

    assert!(misplaced.exists());
    assert!(done.exists());
    assert!(!dir.path().join("issues/core/open/1-foo.md").exists());
}

#[test]
fn reopen_rejects_collision_within_area_bucket() {
    let dir = setup();
    fs::write(dir.path().join(".renga.yml"), "group_by: [area]\n").unwrap();
    renga(&dir)
        .args(["create", "Foo", "--area", "core"])
        .assert()
        .success();
    renga(&dir).args(["done", "1"]).assert().success();
    fs::create_dir_all(dir.path().join("issues/core/open")).unwrap();
    fs::write(
        dir.path().join("issues/core/open/1-foo.md"),
        "---\nstatus: open\n---\n\n# Foo\n",
    )
    .unwrap();
    renga(&dir)
        .args(["reopen", "1"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("ID 1 is used by 2 files"));
}

#[test]
fn validate_detects_and_corrects_group_by_mismatch() {
    let dir = setup();
    fs::write(
        dir.path().join("issues/open/1-task.md"),
        "---\nschema_version: 1\nstatus: open\npriority: medium\narea: core\nlabels: []\n---\n\n# Task\n",
    )
    .unwrap();
    fs::write(dir.path().join(".renga.yml"), "group_by: [area]\n").unwrap();

    renga(&dir)
        .args(["validate"])
        .assert()
        .failure()
        .stdout(predicate::str::contains("status directory mismatch"));

    renga(&dir)
        .args(["validate", "--auto-correct"])
        .assert()
        .success()
        .stdout(predicate::str::contains("corrected:"));

    assert!(dir.path().join("issues/core/open/1-task.md").exists());
    assert!(!dir.path().join("issues/open/1-task.md").exists());
}

#[test]
fn validate_auto_correct_ungroups_when_group_by_disabled() {
    let dir = setup();
    fs::create_dir_all(dir.path().join("issues/core/open")).unwrap();
    fs::write(
        dir.path().join("issues/core/open/1-task.md"),
        "---\nschema_version: 1\nstatus: open\npriority: medium\narea: core\nlabels: []\n---\n\n# Task\n",
    )
    .unwrap();
    // no .renga.yml — group_by is off, so the canonical location is flat.

    renga(&dir)
        .args(["validate", "--auto-correct"])
        .assert()
        .success()
        .stdout(predicate::str::contains("corrected:"));

    assert!(dir.path().join("issues/open/1-task.md").exists());
    assert!(!dir.path().join("issues/core/open/1-task.md").exists());
}

#[test]
fn validate_flags_reserved_area_collision_without_correcting() {
    let dir = setup();
    fs::write(
        dir.path().join("issues/open/1-task.md"),
        "---\nschema_version: 1\nstatus: open\npriority: medium\narea: done\nlabels: []\n---\n\n# Task\n",
    )
    .unwrap();
    fs::write(dir.path().join(".renga.yml"), "group_by: [area]\n").unwrap();

    renga(&dir)
        .args(["validate", "--auto-correct"])
        .assert()
        .failure()
        .stdout(predicate::str::contains("reserved status directory name"));

    assert!(dir.path().join("issues/open/1-task.md").exists());
}

#[test]
fn create_allows_an_area_whose_slug_reads_like_an_issue_id() {
    let dir = setup();
    id_prefixed_area_layout(&dir);

    // The area directory must not swallow the ID it looks like, nor answer for
    // it: the next issue is 2, and there is no issue 2024.
    renga(&dir)
        .args(["create", "Second", "--area", "2024 Q1"])
        .assert()
        .success();
    assert!(dir.path().join("issues/2024-q1/open/2-second.md").exists());

    renga(&dir).args(["show", "2024"]).assert().failure();
    renga(&dir)
        .args(["list"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Q1 task"))
        .stdout(predicate::str::contains("Second"));
}

#[test]
fn validate_accepts_an_id_prefixed_area_and_leaves_it_in_place() {
    let dir = setup();
    id_prefixed_area_layout(&dir);

    renga(&dir)
        .args(["validate", "--auto-correct"])
        .assert()
        .success();

    assert!(dir.path().join("issues/2024-q1/open/1-q1-task.md").exists());
    assert!(!dir.path().join("issues/open/1-q1-task.md").exists());
}

#[test]
fn migrate_leaves_an_id_prefixed_area_in_place() {
    let dir = setup();
    id_prefixed_area_layout(&dir);

    renga(&dir).args(["migrate"]).assert().success();

    assert!(dir.path().join("issues/2024-q1/open/1-q1-task.md").exists());
}

#[test]
fn update_keeps_an_id_prefixed_area_grouping() {
    let dir = setup();
    id_prefixed_area_layout(&dir);

    renga(&dir)
        .args(["update", "1", "--priority", "high"])
        .assert()
        .success();

    assert!(dir.path().join("issues/2024-q1/open/1-q1-task.md").exists());
}

#[test]
fn create_reserves_the_id_of_an_issue_dir_holding_a_status_named_folder() {
    let dir = setup();
    // `12-refactor/` holds an attachment folder called `done/`. That must not
    // make it look like a `group_by` area — it would drop out of `list` and
    // free ID 12 for reuse.
    fs::create_dir_all(dir.path().join("issues/open/12-refactor/done")).unwrap();
    fs::write(
        dir.path().join("issues/open/12-refactor/README.md"),
        "---\nschema_version: 1\nstatus: open\npriority: medium\n---\n\n# Refactor\n",
    )
    .unwrap();
    fs::write(
        dir.path().join("issues/open/12-refactor/done/note.md"),
        "notes\n",
    )
    .unwrap();

    renga(&dir)
        .args(["list"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Refactor"));

    renga(&dir).args(["create", "New"]).assert().success();
    assert!(dir.path().join("issues/open/13-new.md").exists());
}

#[test]
fn migrate_relocates_existing_issues_under_new_group_by() {
    let dir = setup();
    fs::write(
        dir.path().join("issues/open/1-task.md"),
        "---\nschema_version: 1\nstatus: open\npriority: medium\narea: core\nlabels: []\n---\n\n# Task\n",
    )
    .unwrap();
    fs::write(dir.path().join(".renga.yml"), "group_by: [area]\n").unwrap();

    renga(&dir)
        .args(["migrate"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Migrated 1 issue(s)."));

    assert!(dir.path().join("issues/core/open/1-task.md").exists());
    assert!(!dir.path().join("issues/open/1-task.md").exists());
}

#[test]
fn migrate_skips_reserved_collision_area_with_warning() {
    let dir = setup();
    fs::write(
        dir.path().join("issues/open/1-task.md"),
        "---\nschema_version: 1\nstatus: open\npriority: medium\narea: done\nlabels: []\n---\n\n# Task\n",
    )
    .unwrap();
    fs::write(dir.path().join(".renga.yml"), "group_by: [area]\n").unwrap();

    renga(&dir)
        .args(["migrate"])
        .assert()
        .success()
        .stderr(predicate::str::contains("skipping"));

    assert!(dir.path().join("issues/open/1-task.md").exists());
}

#[test]
fn migrate_prints_nothing_to_migrate_when_group_by_already_canonical() {
    let dir = setup();
    fs::write(dir.path().join(".renga.yml"), "group_by: [area]\n").unwrap();
    renga(&dir)
        .args(["create", "Task", "--area", "core"])
        .assert()
        .success();

    renga(&dir)
        .args(["migrate"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Nothing to migrate."));
}

#[test]
fn info_shows_group_by() {
    let dir = setup();
    fs::write(dir.path().join(".renga.yml"), "group_by: [area]\n").unwrap();
    let output = renga(&dir).args(["info"]).assert().success();
    let stdout = String::from_utf8(output.get_output().stdout.clone()).unwrap();
    assert!(stdout.contains("group_by"));
}

// done/pending/in-progress/reopen fail on an issue whose frontmatter cannot
// be updated, and leave the file where it is (issue #329, reversing #232).

#[test]
fn update_replaces_block_style_labels() {
    // Regression test for issue #269.
    for labels in ["labels:\n  - a\n  - b\n", "labels:\n- a\n- b\n"] {
        let dir = setup();
        fs::write(
            dir.path().join("issues/open/1-block.md"),
            format!("---\nstatus: open\n{labels}note: kept\n---\n\n# Block\n"),
        )
        .unwrap();
        renga(&dir)
            .args(["update", "1", "--add-label", "c"])
            .assert()
            .success();
        let content = fs::read_to_string(dir.path().join("issues/open/1-block.md")).unwrap();
        assert_eq!(
            content,
            "---\nstatus: open\nlabels: [a, b, c]\nnote: kept\n---\n\n# Block\n"
        );
        renga(&dir).args(["validate"]).assert().success();
    }
}

#[test]
fn frontmatter_comments_and_unknown_keys_survive_done_and_update() {
    let dir = setup();
    fs::write(
        dir.path().join("issues/open/1-notes.md"),
        "---\n# keep this\nstatus: open  # why\ncustom: value\nlabels: [a]\n---\n\n# Notes\n",
    )
    .unwrap();
    renga(&dir)
        .args(["update", "1", "--add-label", "b"])
        .assert()
        .success();
    renga(&dir).args(["done", "1"]).assert().success();
    let content = fs::read_to_string(dir.path().join("issues/done/1-notes.md")).unwrap();
    // `done` adds `closed_at` after the existing keys.
    assert_eq!(
        masked(&content),
        "---\n# keep this\nstatus: done  # why\ncustom: value\nlabels: [a, b]\nclosed_at: <now>\n---\n\n# Notes\n"
    );
}

#[test]
fn update_refuses_unparseable_frontmatter_and_leaves_the_file() {
    let dir = setup();
    let original = "---\nstatus: open\nnot: valid: yaml: [\n---\n\n# Bad\n";
    fs::write(dir.path().join("issues/open/1-bad.md"), original).unwrap();
    renga(&dir)
        .args(["update", "1", "--add-label", "x"])
        .assert()
        .failure();
    assert_eq!(
        fs::read_to_string(dir.path().join("issues/open/1-bad.md")).unwrap(),
        original
    );
}

#[test]
fn update_keeps_the_body_after_a_line_that_only_starts_with_three_dashes() {
    let dir = setup();
    let original = "---\nstatus: open\n----\n\n# Old\n\nbody text\n";
    let path = dir.path().join("issues/open/1-dashes.md");
    fs::write(&path, original).unwrap();
    for args in [
        &["update", "1", "New"][..],
        &["update", "1", "--body", "new"],
    ] {
        renga(&dir)
            .args(args)
            .assert()
            .failure()
            .stderr(predicate::str::contains(
                "frontmatter has no closing `---` line in ",
            ));
        assert_eq!(fs::read_to_string(&path).unwrap(), original);
    }
}

#[test]
fn update_keeps_crlf_line_breaks_and_a_byte_order_mark() {
    let dir = setup();
    let path = dir.path().join("issues/open/1-crlf.md");
    fs::write(
        &path,
        "\u{feff}---\r\nstatus: open\r\n---\r\n\r\n# Crlf\r\n",
    )
    .unwrap();
    renga(&dir)
        .args([
            "update",
            "1",
            "New",
            "--priority",
            "high",
            "--append",
            "a\nb",
        ])
        .assert()
        .success();
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "\u{feff}---\r\nstatus: open\r\npriority: high\r\n---\r\n\r\n# New\r\n\r\na\r\nb\r\n"
    );
}

const INVALID_YAML: &str = "---\nnot: valid: yaml: [\n---\n\n# Bad\n";

/// Runs `renga <cmd> 1` on `content` placed at `issues/<from>/1-bad.md`, and
/// checks that it fails with `reason` and leaves the file as it was.
fn assert_transition_refuses(cmd: &str, from: &str, content: &str, reason: &str) {
    let dir = setup();
    let path = dir.path().join(format!("issues/{from}/1-bad.md"));
    fs::write(&path, content).unwrap();
    renga(&dir)
        .args([cmd, "1"])
        .assert()
        .failure()
        .stderr(predicate::str::contains(reason))
        .stderr(predicate::str::contains("the issue was not moved"));
    assert_eq!(fs::read_to_string(&path).unwrap(), content);
}

#[test]
fn list_validate_and_migrate_read_a_crlf_file_with_a_byte_order_mark() {
    let dir = setup();
    let path = dir.path().join("issues/open/1-crlf.md");
    fs::write(
        &path,
        "\u{feff}---\r\nstatus: open\r\npriority: high\r\n---\r\n\r\n# Crlf title\r\n",
    )
    .unwrap();
    renga(&dir)
        .args(["list"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Crlf title"))
        .stdout(predicate::str::contains("high"));
    renga(&dir).args(["validate"]).assert().success();
    renga(&dir).args(["migrate"]).assert().success();
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "\u{feff}---\r\ntype: Issue\r\nstatus: open\r\npriority: high\r\n---\r\n\r\n# Crlf title\r\n"
    );
}

#[test]
fn create_writes_line_breaks_in_the_body_as_lf() {
    let dir = setup();
    renga(&dir)
        .args(["create", "T", "--body", "x\r\ny\rz"])
        .assert()
        .success();
    let content = fs::read_to_string(dir.path().join("issues/open/1-t.md")).unwrap();
    assert!(content.ends_with("# T\n\nx\ny\nz\n"), "{content:?}");
}

#[test]
fn done_moves_a_crlf_file_and_keeps_its_line_breaks() {
    let dir = setup();
    fs::write(
        dir.path().join("issues/open/1-crlf.md"),
        "---\r\nstatus: open\r\n---\r\n\r\n# Crlf\r\n",
    )
    .unwrap();
    renga(&dir).args(["done", "1"]).assert().success();
    let content = fs::read_to_string(dir.path().join("issues/done/1-crlf.md")).unwrap();
    assert_eq!(
        masked(&content),
        "---\r\nstatus: done\r\nclosed_at: <now>\r\n---\r\n\r\n# Crlf\r\n"
    );
}

#[test]
fn done_refuses_frontmatter_that_is_not_an_issue() {
    let unknown_priority = "---\nstatus: open\npriority: urgent\n---\n\n# Bad\n";
    assert_transition_refuses("done", "open", unknown_priority, "unknown variant `urgent`");
    assert_transition_refuses("done", "open", "# No frontmatter\n", "no frontmatter");
    let duplicate = "---\nstatus: open\nstatus: open\n---\n\n# Bad\n";
    assert_transition_refuses("done", "open", duplicate, "duplicate");
}

#[test]
fn done_keeps_an_area_issue_in_place_when_its_priority_is_unknown() {
    let dir = setup();
    fs::write(dir.path().join(".renga.yml"), "group_by: [area]\n").unwrap();
    let path = dir.path().join("issues/core/open/1-x.md");
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let content = "---\nstatus: open\npriority: urgent\narea: core\n---\n\n# X\n";
    fs::write(&path, content).unwrap();
    renga(&dir).args(["done", "1"]).assert().failure();
    assert_eq!(fs::read_to_string(&path).unwrap(), content);
    assert!(!dir.path().join("issues/done/1-x.md").exists());
}

#[test]
fn done_moves_the_readable_issues_and_fails_for_the_rest() {
    let dir = setup();
    fs::write(
        dir.path().join("issues/open/1-bad.md"),
        "---\nnot: valid: yaml: [\n---\n\n# Bad\n",
    )
    .unwrap();
    renga(&dir).args(["create", "Good"]).assert().success();
    renga(&dir).args(["done", "1", "2"]).assert().failure();
    assert!(dir.path().join("issues/open/1-bad.md").exists());
    assert!(dir.path().join("issues/done/2-good.md").exists());
}

#[test]
fn done_refuses_unparseable_frontmatter() {
    assert_transition_refuses("done", "open", INVALID_YAML, "invalid frontmatter");
}

#[test]
fn pending_refuses_unparseable_frontmatter() {
    assert_transition_refuses("pending", "open", INVALID_YAML, "invalid frontmatter");
}

#[test]
fn in_progress_refuses_unparseable_frontmatter() {
    assert_transition_refuses("in-progress", "open", INVALID_YAML, "invalid frontmatter");
}

#[test]
fn reopen_refuses_unparseable_frontmatter() {
    assert_transition_refuses("reopen", "done", INVALID_YAML, "invalid frontmatter");
}

#[test]
fn migrate_group_by_step_falls_back_to_unknown_for_unparseable_frontmatter() {
    let dir = setup();
    fs::write(
        dir.path().join("issues/open/1-bad.md"),
        "---\nnot: valid: yaml: [\n---\n\n# Bad\n",
    )
    .unwrap();
    fs::write(dir.path().join(".renga.yml"), "group_by: [area]\n").unwrap();

    renga(&dir)
        .args(["migrate"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Migrated 1 issue(s)."));

    assert!(dir.path().join("issues/unknown/1-bad.md").exists());
}

#[test]
fn migrate_group_by_step_skips_destination_collision() {
    let dir = setup();
    fs::write(
        dir.path().join("issues/open/1-task.md"),
        "---\nschema_version: 1\nstatus: open\npriority: medium\narea: core\nlabels: []\n---\n\n# Task\n",
    )
    .unwrap();
    fs::create_dir_all(dir.path().join("issues/core/open")).unwrap();
    fs::write(
        dir.path().join("issues/core/open/1-task.md"),
        "---\nschema_version: 1\nstatus: open\npriority: high\narea: core\nlabels: []\n---\n\n# Task (existing)\n",
    )
    .unwrap();
    fs::write(dir.path().join(".renga.yml"), "group_by: [area]\n").unwrap();

    renga(&dir)
        .args(["migrate"])
        .assert()
        .success()
        .stderr(predicate::str::contains("skipping"));

    let content = fs::read_to_string(dir.path().join("issues/core/open/1-task.md")).unwrap();

    assert_eq!(
        masked(&content),
        concat!(
            "---\n",
            "type: Issue\n",
            "schema_version: 1\n",
            "status: open\n",
            "priority: high\n",
            "area: core\n",
            "labels: []\n",
            "---\n",
            "\n",
            "# Task (existing)\n",
        )
    );
    assert!(dir.path().join("issues/open/1-task.md").exists());
}

#[test]
fn migrate_reports_single_count_for_two_hop_relocation() {
    // Regression guard for issue #235: a flat top-level file that hops
    // through both migrate steps (flat -> status -> area/status) must be
    // counted once, not twice.
    let dir = setup();
    fs::write(
        dir.path().join("issues/1-task.md"),
        "---\nschema_version: 1\nstatus: open\npriority: medium\narea: core\nlabels: []\n---\n\n# Task\n",
    )
    .unwrap();
    fs::write(dir.path().join(".renga.yml"), "group_by: [area]\n").unwrap();

    renga(&dir)
        .args(["migrate"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Migrated 1 issue(s)."));

    assert!(dir.path().join("issues/core/open/1-task.md").exists());
}

// ── defaults.dir ──────────────────────────────────────────────────────────────

#[test]
fn create_uses_defaults_dir_from_config() {
    let dir = setup();
    fs::write(dir.path().join(".renga.yml"), "defaults:\n  dir: true\n").unwrap();
    renga(&dir)
        .args(["create", "Task"])
        .assert()
        .success()
        .stdout(predicate::str::contains(native(
            "issues/open/1-task/README.md",
        )));
    assert!(dir.path().join("issues/open/1-task/README.md").exists());
}

#[test]
fn create_explicit_dir_false_overrides_defaults_dir_config() {
    let dir = setup();
    fs::write(dir.path().join(".renga.yml"), "defaults:\n  dir: true\n").unwrap();
    renga(&dir)
        .args(["create", "Task", "--dir=false"])
        .assert()
        .success();
    assert!(dir.path().join("issues/open/1-task.md").exists());
    assert!(!dir.path().join("issues/open/1-task").exists());
}

#[test]
fn create_defaults_dir_unset_is_flat_without_flag() {
    let dir = setup();
    renga(&dir).args(["create", "Task"]).assert().success();
    assert!(dir.path().join("issues/open/1-task.md").exists());
}

#[test]
fn create_json_input_also_uses_defaults_dir_config() {
    // The --json input path has no `dir` field of its own (there was never
    // a way to request --dir via JSON), so defaults.dir applies uniformly
    // regardless of which input mode created the issue.
    let dir = setup();
    fs::write(dir.path().join(".renga.yml"), "defaults:\n  dir: true\n").unwrap();
    renga(&dir)
        .args(["create", "--json"])
        .write_stdin(r#"{"title":"JSON Task"}"#)
        .assert()
        .success();
    assert!(dir
        .path()
        .join("issues/open/1-json-task/README.md")
        .exists());
}

#[test]
fn migrate_converts_flat_issues_to_dir_when_defaults_dir_enabled() {
    let dir = setup();
    fs::write(
        dir.path().join("issues/open/1-task.md"),
        "---\nschema_version: 1\nstatus: open\npriority: medium\narea: core\nlabels: []\n---\n\n# Task\n",
    )
    .unwrap();
    fs::write(dir.path().join(".renga.yml"), "defaults:\n  dir: true\n").unwrap();

    renga(&dir)
        .args(["migrate"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Migrated 1 issue(s)."));

    assert!(dir.path().join("issues/open/1-task/README.md").exists());
    assert!(!dir.path().join("issues/open/1-task.md").exists());
}

#[test]
fn migrate_dir_conversion_skips_collision_with_warning() {
    let dir = setup();
    fs::write(
        dir.path().join("issues/open/1-task.md"),
        "---\nschema_version: 1\nstatus: open\npriority: medium\narea: core\nlabels: []\n---\n\n# Task\n",
    )
    .unwrap();
    fs::create_dir_all(dir.path().join("issues/open/1-task")).unwrap();
    fs::write(dir.path().join(".renga.yml"), "defaults:\n  dir: true\n").unwrap();

    renga(&dir)
        .args(["migrate"])
        .assert()
        .success()
        .stderr(predicate::str::contains("skipping"));

    assert!(dir.path().join("issues/open/1-task.md").exists());
}

#[test]
fn migrate_prints_nothing_to_migrate_when_defaults_dir_already_canonical() {
    let dir = setup();
    fs::write(dir.path().join(".renga.yml"), "defaults:\n  dir: true\n").unwrap();
    renga(&dir).args(["create", "Task"]).assert().success();

    renga(&dir)
        .args(["migrate"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Nothing to migrate."));
}

#[test]
fn migrate_defaults_dir_and_group_by_together_relocate_to_nested_path() {
    let dir = setup();
    fs::write(
        dir.path().join("issues/open/1-task.md"),
        "---\nschema_version: 1\nstatus: open\npriority: medium\narea: core\nlabels: []\n---\n\n# Task\n",
    )
    .unwrap();
    fs::write(
        dir.path().join(".renga.yml"),
        "defaults:\n  dir: true\ngroup_by: [area]\n",
    )
    .unwrap();

    renga(&dir)
        .args(["migrate"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Migrated 1 issue(s)."));

    assert!(dir
        .path()
        .join("issues/core/open/1-task/README.md")
        .exists());
}

#[test]
fn migrate_reports_single_count_for_three_hop_relocation() {
    // Regression guard for issue #235's bug class: a flat top-level file
    // that hops through all three migrate steps (flat -> status ->
    // dir-based -> area/status) must be counted once, not multiple times.
    let dir = setup();
    fs::write(
        dir.path().join("issues/1-task.md"),
        "---\nschema_version: 1\nstatus: open\npriority: medium\narea: core\nlabels: []\n---\n\n# Task\n",
    )
    .unwrap();
    fs::write(
        dir.path().join(".renga.yml"),
        "defaults:\n  dir: true\ngroup_by: [area]\n",
    )
    .unwrap();

    renga(&dir)
        .args(["migrate"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Migrated 1 issue(s)."));

    assert!(dir
        .path()
        .join("issues/core/open/1-task/README.md")
        .exists());
}

#[test]
fn info_shows_defaults_dir() {
    let dir = setup();
    fs::write(dir.path().join(".renga.yml"), "defaults:\n  dir: true\n").unwrap();
    let output = renga(&dir).args(["info"]).assert().success();
    let stdout = String::from_utf8(output.get_output().stdout.clone()).unwrap();
    assert!(stdout.contains("defaults.dir"));
}

// ── status change times ───────────────────────────────────────────────────────

fn list_json(dir: &TempDir, status: &str) -> Vec<serde_json::Value> {
    let out = renga(dir)
        .args(["list", "--status", status, "--json"])
        .output()
        .unwrap();
    assert!(out.status.success());
    serde_json::from_slice(&out.stdout).unwrap()
}

fn assert_local_time(value: &serde_json::Value) {
    let s = value
        .as_str()
        .unwrap_or_else(|| panic!("not a string: {value}"));
    assert!(s.ends_with("+09:00"), "{s}");
    s.parse::<jiff::Timestamp>().unwrap();
}

#[test]
fn lifecycle_records_created_started_and_closed_times() {
    let dir = setup();
    for args in [
        &["create", "Timed"][..],
        &["in-progress", "1"],
        &["done", "1"],
    ] {
        renga(&dir)
            .env("TZ", "Asia/Tokyo")
            .args(args)
            .assert()
            .success();
    }

    let rows = list_json(&dir, "done");
    assert_eq!(rows.len(), 1);
    for field in ["created_at", "started_at", "closed_at"] {
        assert_local_time(&rows[0][field]);
    }

    let out = renga(&dir).args(["show", "1", "--json"]).output().unwrap();
    let row: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(row["closed_at"], rows[0]["closed_at"]);
}

#[test]
fn reopen_removes_closed_at_and_keeps_started_at() {
    let dir = setup();
    for args in [
        &["create", "Timed"][..],
        &["in-progress", "1"],
        &["done", "1"],
        &["reopen", "1"],
    ] {
        renga(&dir).args(args).assert().success();
    }

    let row = &list_json(&dir, "open")[0];
    assert!(row["started_at"].is_string(), "{row}");
    assert!(row["closed_at"].is_null(), "{row}");
}

#[test]
fn update_status_in_progress_writes_started_at() {
    let dir = setup();
    renga(&dir).args(["create", "Timed"]).assert().success();
    renga(&dir)
        .args(["update", "1", "--status", "in-progress"])
        .assert()
        .success();

    let row = &list_json(&dir, "in-progress")[0];
    assert!(row["started_at"].is_string(), "{row}");
}

#[test]
fn issues_without_times_list_them_as_null() {
    let dir = setup();
    fs::write(
        dir.path().join("issues/open/1-old.md"),
        "---\nstatus: open\n---\n\n# Old\n",
    )
    .unwrap();

    let row = &list_json(&dir, "open")[0];
    for field in ["created_at", "started_at", "closed_at"] {
        assert!(row[field].is_null(), "{field}: {row}");
    }
}

#[test]
fn pending_keeps_started_at() {
    let dir = setup();
    for args in [&["create", "Timed"][..], &["in-progress", "1"]] {
        renga(&dir).args(args).assert().success();
    }
    let started = list_json(&dir, "in-progress")[0]["started_at"].clone();
    assert!(started.is_string(), "{started}");

    renga(&dir).args(["pending", "1"]).assert().success();
    let row = &list_json(&dir, "pending")[0];
    assert_eq!(row["started_at"], started);
    assert!(row["closed_at"].is_null(), "{row}");
}

#[test]
fn json_input_cannot_set_the_times() {
    let dir = setup();
    renga(&dir)
        .args(["create", "--json"])
        .write_stdin(r#"{"title":"T","created_at":"2020-01-01T00:00:00+00:00"}"#)
        .assert()
        .failure();
    renga(&dir).args(["create", "T"]).assert().success();
    renga(&dir)
        .args(["update", "1", "--json"])
        .write_stdin(r#"{"closed_at":"2020-01-01T00:00:00+00:00"}"#)
        .assert()
        .failure();
}
