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
    document::{trim_blank_lines, DocumentEdit, IssueDocument},
    issue::{title_or, Issue, Status},
    markdown::{heading_line, title_heading},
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
    "####### ",
    "#5 crash",
    "# \\!",
    "# ends with #",
    "Setext",
    "===",
    "日本語",
    "\t# tab",
    " ",
    "\t",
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

/// A body whose lines end in LF, CRLF, or CR alone, all of which CommonMark
/// reads as line breaks.
fn body_with_any_line_breaks() -> impl Strategy<Value = String> {
    (body(), proptest::sample::select(&["\n", "\r\n", "\r"][..]))
        .prop_map(|(body, line_break)| body.replace('\n', line_break))
}

/// An issue file with LF line endings and no BOM, the form renga writes.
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

fn edited(content: &str, edit: &DocumentEdit) -> anyhow::Result<String> {
    IssueDocument::parse(content)?.edit(edit)
}

fn set_status(content: &str, status: Status) -> anyhow::Result<String> {
    edited(content, DocumentEdit::default().status(status, NOW))
}

fn set_milestone(content: &str, value: &str) -> anyhow::Result<String> {
    edited(content, DocumentEdit::default().set("milestone", value))
}

fn set_title(content: &str, title: &str) -> anyhow::Result<String> {
    edited(content, DocumentEdit::default().title(title))
}

fn parse(content: &str) -> anyhow::Result<Issue> {
    let doc = IssueDocument::parse(content)?;
    Issue::from_document("1".into(), Path::new("1-t.md"), &doc, "t")
}

/// The frontmatter lines of `content`, leaving out those that start with one
/// of `edited`.
fn other_lines<'a>(content: &'a str, edited: &[&str]) -> Vec<&'a str> {
    let fm = IssueDocument::parse(content).map_or("", |d| d.frontmatter());
    fm.lines()
        .filter(|l| !edited.iter().any(|k| l.starts_with(&format!("{k}:"))))
        .collect()
}

fn read(content: &str) -> Result<Issue, TestCaseError> {
    parse(content).map_err(|e| TestCaseError::fail(format!("{e:#}\n{content:?}")))
}

proptest! {
    #[test]
    fn reading_any_text_does_not_panic(text in any::<String>()) {
        let _ = IssueDocument::parse(&text);
        let _ = title_heading(&text);
        let _ = parse(&text);
        let _ = set_status(&text, Status::Done);
        let _ = set_milestone(&text, "v1");
        let _ = set_title(&text, "T");
    }

    #[test]
    fn reading_and_editing_an_issue_file_does_not_panic(content in any_issue_file()) {
        let _ = IssueDocument::parse(&content);
        let _ = title_heading(&content);
        let _ = parse(&content);
        let _ = set_status(&content, Status::Done);
        let _ = set_milestone(&content, "v1");
        let _ = set_title(&content, "T");
    }

    #[test]
    fn a_status_change_writes_the_status_and_keeps_the_rest(
        (content, _, body) in issue_file(),
        status in status(),
    ) {
        if let Ok(updated) = set_status(&content, status) {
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
        if let Ok(updated) = set_milestone(&content, &value) {
            prop_assert!(updated.ends_with(&format!("\n---\n{body}")), "{updated:?}");
            prop_assert_eq!(read(&updated)?.milestone, Some(value));
            let edited = ["milestone"];
            prop_assert_eq!(other_lines(&updated, &edited), other_lines(&content, &edited));
        }
    }

    #[test]
    fn a_status_change_made_twice_is_the_same_as_once(
        content in any_issue_file(),
        status in status(),
    ) {
        if let Ok(once) = set_status(&content, status) {
            let twice = set_status(&once, status);
            prop_assert_eq!(twice.ok(), Some(once));
        }
    }

    #[test]
    fn a_field_edit_made_twice_is_the_same_as_once(
        (content, _, _) in issue_file(),
        value in "[ -~]{0,12}",
    ) {
        if let Ok(once) = set_milestone(&content, &value) {
            let twice = set_milestone(&once, &value);
            prop_assert_eq!(twice.ok(), Some(once));
        }
    }

    #[test]
    fn a_set_title_is_the_first_heading((content, _, _) in issue_file(), title in "\\PC{1,12}") {
        let updated = set_title(&content, &title).map_err(|e| TestCaseError::fail(format!("{e:#}")))?;
        let body = IssueDocument::parse(&updated)
            .map_err(|e| TestCaseError::fail(format!("{e}\n{updated:?}")))?
            .body();
        let expected = heading_line(&title);
        prop_assert_eq!(title_heading(body).map(|h| h.source(body)), Some(expected.as_str()));
    }

    #[test]
    fn setting_a_title_twice_is_the_same_as_once(
        (content, _, _) in issue_file(),
        title in "[ -~]{1,20}",
    ) {
        let once = set_title(&content, &title).map_err(|e| TestCaseError::fail(format!("{e:#}")))?;
        prop_assert_eq!(set_title(&once, &title).ok(), Some(once));
    }

    #[test]
    fn one_edit_with_several_changes_is_the_same_as_one_change_at_a_time(
        (content, _, _) in issue_file(),
        status in status(),
        title in "[ -~]{1,20}",
        text in "[ -~\n]{0,20}",
    ) {
        let mut all = DocumentEdit::default();
        all.status(status, NOW).title(title.as_str()).append(text.as_str());
        let together = edited(&content, &all);
        let one_at_a_time = set_status(&content, status)
            .and_then(|c| set_title(&c, &title))
            .and_then(|c| edited(&c, DocumentEdit::default().append(text.as_str())));
        prop_assert_eq!(together.ok(), one_at_a_time.ok());
    }

    #[test]
    fn a_set_title_reads_back_as_the_title(
        (content, _, _) in issue_file(),
        // A `:` could make a legacy `# 12: title` heading.
        title in "[^:\\p{C}]{1,20}".prop_filter("not blank", |t| !t.trim().is_empty()),
    ) {
        let updated = set_title(&content, &title).map_err(|e| TestCaseError::fail(format!("{e:#}")))?;
        let body = IssueDocument::parse(&updated)
            .map_err(|e| TestCaseError::fail(format!("{e}\n{updated:?}")))?
            .body();
        prop_assert_eq!(title_or(body, "fallback"), title.trim());
    }

    #[test]
    fn a_title_change_keeps_everything_but_the_heading(
        fm in frontmatter(),
        body in body_with_any_line_breaks(),
        title in "[a-z]{1,8}",
    ) {
        // renga drops the blank lines between the frontmatter and the body.
        let body = body.trim_start_matches(['\r', '\n']);
        let content = format!("---\n{fm}---\n\n{body}");
        let updated = set_title(&content, &title).map_err(|e| TestCaseError::fail(format!("{e:#}")))?;
        let new_body = IssueDocument::parse(&updated)
            .map_err(|e| TestCaseError::fail(format!("{e}\n{updated:?}")))?
            .body()
            .strip_prefix('\n')
            .unwrap_or_default();
        match title_heading(body) {
            // Only the lines of the heading change; everything before and
            // after them is kept byte for byte, line breaks included.
            Some(h) => {
                prop_assert!(new_body.starts_with(&body[..h.lines.start]), "{:?} -> {:?}", body, new_body);
                prop_assert!(new_body.ends_with(&body[h.lines.end..]), "{:?} -> {:?}", body, new_body);
            }
            None => prop_assert!(new_body.ends_with(body), "{:?} -> {:?}", body, new_body),
        }
    }

    #[test]
    fn an_edit_keeps_the_line_breaks_and_the_byte_order_mark(
        content in any_issue_file(),
        status in status(),
        title in "[a-z]{1,8}",
        text in "[a-z\r\n]{0,12}",
    ) {
        let mut edit = DocumentEdit::default();
        edit.status(status, NOW).title(title.as_str()).append(text.as_str());
        if let Ok(updated) = edited(&content, &edit) {
            let lone_lf = |s: &str| s.matches('\n').count() - s.matches("\r\n").count();
            if content.trim_start_matches('\u{feff}').starts_with("---\r\n") {
                prop_assert_eq!(lone_lf(&updated), 0, "{:?}", updated);
            } else {
                prop_assert!(!updated.contains('\r'), "{:?}", updated);
            }
            prop_assert_eq!(updated.starts_with('\u{feff}'), content.starts_with('\u{feff}'));
        }
    }

    #[test]
    fn crlf_and_a_byte_order_mark_do_not_change_what_is_read(
        (content, _, _) in issue_file(),
        crlf in any::<bool>(),
        bom in any::<bool>(),
    ) {
        let mut other = if crlf { content.replace('\n', "\r\n") } else { content.clone() };
        if bom {
            other.insert(0, '\u{feff}');
        }
        match (parse(&content), parse(&other)) {
            (Ok(a), Ok(b)) => {
                prop_assert_eq!(a.status, b.status);
                prop_assert_eq!(a.priority, b.priority);
                prop_assert_eq!(a.area, b.area);
                prop_assert_eq!(a.labels, b.labels);
                prop_assert_eq!(a.milestone, b.milestone);
                prop_assert_eq!(a.title, b.title);
            }
            (Err(_), Err(_)) => {}
            (a, b) => prop_assert!(false, "{:?} vs {:?}", a.map(|_| ()), b.map(|_| ())),
        }
    }

    #[test]
    fn trimming_blank_lines_keeps_the_inner_lines(text in "[ \ta\r\n]{0,16}") {
        let trimmed = trim_blank_lines(&text);
        prop_assert_eq!(trim_blank_lines(trimmed), trimmed);
        prop_assert!(text.contains(trimmed));
        let blank = |l: &str| l.trim_matches([' ', '\t']).is_empty();
        let lines: Vec<&str> = trimmed.split(['\r', '\n']).collect();
        if !trimmed.is_empty() {
            prop_assert!(!blank(lines[0]) && !blank(lines[lines.len() - 1]), "{:?}", trimmed);
        }
        prop_assert!(!trimmed.ends_with(['\r', '\n']));
    }
}
