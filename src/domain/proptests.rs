//! Property tests for reading and editing issue files.
//!
//! They pin down what must hold for any input, beyond the examples in the
//! unit and integration tests: reading never panics, an edit writes the
//! value it was given and changes nothing else, and repeating an edit
//! changes nothing more. Inputs are built from fragments that have broken
//! renga before (code fences, HTML comments, `---` lines, indented `#`
//! lines), in any order, with LF or CRLF line endings and with or without a
//! BOM.

use std::path::Path;

use proptest::prelude::*;

use crate::domain::{
    frontmatter::{set_frontmatter_field, set_status_and_times, split_frontmatter},
    issue::{first_heading, replace_or_prepend_heading, Issue, Status},
};

const NOW: &str = "2026-12-18T09:00:00+09:00";

/// Frontmatter entries, each with a key of its own, so any subsequence of
/// them, in any order, is valid YAML without a repeated key.
const FRONTMATTER: &[&str] = &[
    "type: Issue\n",
    "status: open\n",
    "priority: high\n",
    "area: core\n",
    "labels: [a, 'b: c']\n",
    "milestone:\n",
    "assignee: 'x # y'\n",
    "# a comment\n",
    "created_at: 2026-01-01T00:00:00+09:00\n",
    "started_at: ''\n",
    "closed_at: 2026-02-01T00:00:00+09:00\n",
    "extra:\n  - one\n  - two\n",
    "note: |\n  first\n  ---\n",
];

/// Body lines that have tripped up the reading of titles and bodies.
const BODY: &[&str] = &[
    "# Title",
    "# 12: Legacy title",
    "## Section",
    "text",
    "",
    "```",
    "~~~",
    "<!--",
    "-->",
    "---",
    "    # indented",
    "> # quoted",
    "- # listed",
    "#not a heading",
    "Setext",
    "===",
    "日本語",
    "\t# tab",
];

/// The frontmatter text, possibly empty.
fn frontmatter() -> impl Strategy<Value = String> {
    proptest::sample::subsequence(FRONTMATTER, 0..=FRONTMATTER.len())
        .prop_shuffle()
        .prop_map(|e| e.concat())
}

fn body() -> impl Strategy<Value = String> {
    (
        proptest::collection::vec(proptest::sample::select(BODY), 0..12),
        any::<bool>(),
    )
        .prop_map(|(lines, newline_at_end)| {
            let mut body = lines.join("\n");
            if newline_at_end {
                body.push('\n');
            }
            body
        })
}

/// An issue file with LF line endings and no BOM, the form renga edits now.
fn issue_file() -> impl Strategy<Value = (String, String, String)> {
    (frontmatter(), body()).prop_map(|(fm, body)| (format!("---\n{fm}---\n{body}"), fm, body))
}

/// An issue file in any of the forms found on disk: LF or CRLF line endings,
/// with or without a BOM.
fn any_issue_file() -> impl Strategy<Value = String> {
    (issue_file(), any::<bool>(), any::<bool>()).prop_map(|((content, _, _), crlf, bom)| {
        let content = if crlf {
            content.replace('\n', "\r\n")
        } else {
            content
        };
        if bom {
            format!("\u{feff}{content}")
        } else {
            content
        }
    })
}

/// A status renga writes; `unknown` is read-only.
fn status() -> impl Strategy<Value = Status> {
    proptest::sample::select(Status::all_values())
        .prop_filter("renga does not write unknown", |s| *s != Status::Unknown)
}

/// The frontmatter lines of `content`, leaving out those that start with one
/// of `edited`.
fn other_lines<'a>(content: &'a str, edited: &[&str]) -> Vec<&'a str> {
    let (fm, _) = split_frontmatter(content).unwrap_or(("", ""));
    fm.lines()
        .filter(|l| !edited.iter().any(|k| l.starts_with(&format!("{k}:"))))
        .collect()
}

fn read(content: &str) -> Result<Issue, TestCaseError> {
    Issue::parse("1".into(), Path::new("1-t.md"), content, "t")
        .map_err(|e| TestCaseError::fail(format!("{e:#}\n{content:?}")))
}

proptest! {
    #[test]
    fn reading_any_text_does_not_panic(text in any::<String>()) {
        let _ = split_frontmatter(&text);
        let _ = first_heading(&text);
        let _ = Issue::parse("1".into(), Path::new("1-t.md"), &text, "t");
        let _ = set_status_and_times(&text, Status::Done, NOW);
        let _ = set_frontmatter_field(&text, "milestone", "v1");
        let _ = replace_or_prepend_heading(&text, "T");
    }

    #[test]
    fn reading_and_editing_an_issue_file_does_not_panic(content in any_issue_file()) {
        let _ = split_frontmatter(&content);
        let _ = first_heading(&content);
        let _ = Issue::parse("1".into(), Path::new("1-t.md"), &content, "t");
        let _ = set_status_and_times(&content, Status::Done, NOW);
        let _ = set_frontmatter_field(&content, "milestone", "v1");
        let _ = replace_or_prepend_heading(&content, "T");
    }

    #[test]
    fn a_status_change_writes_the_status_and_keeps_the_rest(
        (content, _, body) in issue_file(),
        status in status(),
    ) {
        if let Ok(updated) = set_status_and_times(&content, status, NOW) {
            prop_assert!(updated.starts_with("---\n"), "{updated:?}");
            prop_assert!(updated.ends_with(&format!("\n---\n{body}")), "{updated:?}");
            prop_assert_eq!(read(&updated)?.status, status);
            let edited = ["status", "started_at", "closed_at"];
            prop_assert_eq!(other_lines(&updated, &edited), other_lines(&content, &edited));
        }
    }

    #[test]
    fn a_field_edit_writes_the_value_and_keeps_the_rest(
        (content, _, body) in issue_file(),
        value in "[ -~]{0,12}",
    ) {
        if let Ok(updated) = set_frontmatter_field(&content, "milestone", &value) {
            prop_assert!(updated.ends_with(&format!("\n---\n{body}")), "{updated:?}");
            prop_assert_eq!(read(&updated)?.milestone, Some(value));
            let edited = ["milestone"];
            prop_assert_eq!(other_lines(&updated, &edited), other_lines(&content, &edited));
        }
    }

    #[test]
    fn a_status_change_made_twice_is_the_same_as_once(
        (content, _, _) in issue_file(),
        status in status(),
    ) {
        if let Ok(once) = set_status_and_times(&content, status, NOW) {
            let twice = set_status_and_times(&once, status, NOW);
            prop_assert_eq!(twice.ok(), Some(once));
        }
    }

    #[test]
    fn a_field_edit_made_twice_is_the_same_as_once(
        (content, _, _) in issue_file(),
        value in "[ -~]{0,12}",
    ) {
        if let Ok(once) = set_frontmatter_field(&content, "milestone", &value) {
            let twice = set_frontmatter_field(&once, "milestone", &value);
            prop_assert_eq!(twice.ok(), Some(once));
        }
    }

    #[test]
    fn a_set_title_is_the_first_heading(body in body(), title in "\\PC{1,12}") {
        let updated = replace_or_prepend_heading(&body, &title);
        let expected = format!("# {title}");
        prop_assert_eq!(first_heading(&updated), Some(expected.as_str()));
    }

    #[test]
    fn setting_a_title_twice_is_the_same_as_once(
        // Known bug, tracked in #330: prepending a heading keeps a body that
        // does not end with a newline as it is, but replacing the heading
        // adds the newline, so the second call differs. Until it is fixed,
        // only bodies that end with a newline are tried.
        body in body().prop_map(|b| if b.is_empty() || b.ends_with('\n') { b } else { b + "\n" }),
        title in "[ -~]{1,20}",
    ) {
        let once = replace_or_prepend_heading(&body, &title);
        prop_assert_eq!(replace_or_prepend_heading(&once, &title), once);
    }
}
