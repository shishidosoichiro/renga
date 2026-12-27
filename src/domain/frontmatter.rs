//! Editing the YAML of an issue's frontmatter.
//!
//! These functions take the frontmatter text alone, without its `---` lines.
//! [`IssueDocument`](crate::domain::document::IssueDocument) finds that text
//! in a file and puts the edited text back.

use std::{collections::HashMap, str::FromStr};

use anyhow::{Context as _, Result};
use serde::de::IgnoredAny;

use crate::domain::{issue::Status, yaml::from_yaml_without_repeated_keys};

/// The frontmatter field that records when an issue was created.
pub(crate) const CREATED_AT: &str = "created_at";

/// The frontmatter field that records when an issue was first started.
pub(crate) const STARTED_AT: &str = "started_at";

/// The frontmatter field that records when an issue was last closed.
pub(crate) const CLOSED_AT: &str = "closed_at";

/// The OKF `type` value renga writes into issue frontmatter.
pub(crate) const ISSUE_TYPE: &str = "Issue";

/// One change to the frontmatter.
#[derive(Debug, Clone)]
pub(crate) enum FieldEdit {
    /// Set a key to a value, written as a YAML string and quoted only when
    /// needed. A missing key is added after the existing keys.
    Set(&'static str, String),
    /// Remove a key. Nothing changes when the key is absent.
    Remove(&'static str),
    /// Set `labels` to a one-line flow sequence such as `[bug, 'a: b']`,
    /// quoting each label only when YAML needs it.
    ///
    /// The labels are passed as a flow sequence on purpose: yaml-edit 0.3
    /// writes an invalid `labels: - a` when given a plain list.
    Labels(Vec<String>),
    /// Set `status` and the fields that record when the status changed.
    ///
    /// `now` is written as is: the caller reads the clock once per change and
    /// passes the time in.
    ///
    /// - `in-progress` writes `started_at`, unless it already holds a value:
    ///   the first start is kept.
    /// - `done` writes `closed_at`, replacing an earlier value.
    /// - Any other status removes `closed_at`, so `closed_at` is present only
    ///   while the issue is done.
    Status {
        /// The new status.
        status: Status,
        /// The time of the change.
        now: String,
    },
    /// Add `type: Issue` as the first key. Callers check [`has_type_key`]
    /// first: if `type` already exists, its value is overwritten in place.
    InsertType,
}

impl FieldEdit {
    fn apply(&self, m: &yaml_edit::Mapping) {
        match self {
            FieldEdit::Set(key, value) => m.set(*key, value.as_str()),
            FieldEdit::Remove(key) => {
                m.remove(*key);
            }
            FieldEdit::Labels(labels) => {
                let seq = yaml_edit::Sequence::new_flow();
                for l in labels {
                    seq.push(l.as_str());
                }
                m.set("labels", seq);
            }
            FieldEdit::Status { status, now } => {
                m.set("status", status.to_string());
                match status {
                    Status::Done => m.set(CLOSED_AT, now.as_str()),
                    Status::InProgress => {
                        if !has_value(m, STARTED_AT) {
                            m.set(STARTED_AT, now.as_str());
                        }
                        m.remove(CLOSED_AT);
                    }
                    Status::Open | Status::Pending | Status::Unknown => {
                        m.remove(CLOSED_AT);
                    }
                }
            }
            FieldEdit::InsertType => m.insert_at_index(0, "type", ISSUE_TYPE),
        }
    }
}

/// Apply `edits` in order to the frontmatter text `fm` and return the edited
/// text, which ends with a line break: `nl` when `fm` ends without one, and
/// otherwise the line break yaml-edit writes, which follows the lines of
/// `fm`.
///
/// The frontmatter is edited through a lossless YAML syntax tree, so only the
/// values that the edits touch change: comments, key order, and the
/// formatting of every other key are kept, and a value written in any YAML
/// style (for example a block sequence) is replaced as a whole.
///
/// Fails when the frontmatter is not valid YAML, repeats a key, or holds no
/// keys, and when the edited text would be refused by the same check.
pub(crate) fn edit_yaml(fm: &str, edits: &[FieldEdit], nl: &str) -> Result<String> {
    // Refuse to edit frontmatter that is not valid YAML or repeats a key:
    // with a key written twice, it is unclear which one an edit should
    // change. This check is stricter than the reader, which reads past a
    // repeated key that `FrontmatterRaw` does not name.
    from_yaml_without_repeated_keys::<IgnoredAny>(fm)
        .map_err(|e| anyhow::anyhow!("frontmatter is not valid YAML: {e}"))?;
    let file = yaml_edit::YamlFile::from_str(&format!("{fm}{nl}"))
        .map_err(|e| anyhow::anyhow!("frontmatter is not valid YAML: {e}"))?;
    let mapping = file
        .documents()
        .next()
        .and_then(|doc| doc.as_mapping())
        .context("frontmatter has no keys to edit")?;
    for edit in edits {
        edit.apply(&mapping);
    }

    let mut fm = file.to_string();
    if !fm.ends_with('\n') {
        fm.push_str(nl);
    }
    // Never write what the same strict check would refuse. yaml-edit before
    // 0.3.6 rendered some values invalidly (e.g. a string with a line break
    // inside `[ ]`), and Cargo.toml still accepts those versions.
    from_yaml_without_repeated_keys::<IgnoredAny>(&fm)
        .map_err(|e| anyhow::anyhow!("editing the frontmatter would produce invalid YAML: {e}"))?;
    Ok(fm)
}

/// Whether `field` is present with a value: not `null`, `~`, or an empty
/// string (quoted or not).
fn has_value(m: &yaml_edit::Mapping, field: &str) -> bool {
    m.get(field).is_some_and(|v| match v.as_scalar() {
        Some(s) => !s.is_null() && !s.as_string().is_empty(),
        None => true,
    })
}

/// Whether the frontmatter text `fm` declares a `type` key.
///
/// Returns `None` when it cannot be parsed or holds no keys, so callers can
/// leave such files to `validate`. The key is looked up through the YAML
/// parser rather than by line prefix, so a `type:` line inside a multi-line
/// value is not mistaken for the key. A key whose value is empty or `null`
/// still counts as present; adding another `type` line would duplicate the
/// key.
pub(crate) fn has_type_key(fm: &str) -> Option<bool> {
    // An empty frontmatter reads as `None`, like any frontmatter that is not
    // a mapping.
    let keys: HashMap<String, IgnoredAny> =
        from_yaml_without_repeated_keys::<Option<_>>(fm).ok()??;
    Some(keys.contains_key("type"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{
        document::{DocumentEdit, IssueDocument},
        issue::Issue,
        yaml::from_yaml,
    };
    use std::path::Path;

    // The edits below go through a whole file, as renga makes them.

    fn edited(content: &str, edit: &DocumentEdit) -> Result<String> {
        IssueDocument::parse(content)?.edit(edit)
    }

    fn set_field(content: &str, field: &'static str, value: &str) -> Result<String> {
        edited(content, DocumentEdit::default().set(field, value))
    }

    fn remove_field(content: &str, field: &'static str) -> Result<String> {
        edited(content, DocumentEdit::default().remove(field))
    }

    fn set_status(content: &str, status: Status, now: &str) -> Result<String> {
        edited(content, DocumentEdit::default().status(status, now))
    }

    fn set_labels(content: &str, labels: &[String]) -> Result<String> {
        edited(content, DocumentEdit::default().labels(labels.to_vec()))
    }

    fn insert_type(content: &str) -> Result<String> {
        edited(content, DocumentEdit::default().insert_type())
    }

    fn type_key_of(content: &str) -> Option<bool> {
        IssueDocument::parse(content).ok()?.has_type_key()
    }

    fn parse(content: &str) -> Issue {
        let doc = IssueDocument::parse(content).unwrap();
        Issue::from_document("1".to_string(), Path::new("issues/open/1-t.md"), &doc, "t").unwrap()
    }

    #[test]
    fn set_frontmatter_field_updates_status() {
        let content = "---\nstatus: open\npriority: high\narea: core\n---\n\n# Title\n";
        let updated = set_field(content, "status", "done").unwrap();
        assert!(updated.contains("status: done"));
        assert!(updated.contains("priority: high"));
        assert!(updated.contains("area: core"));
        assert!(updated.ends_with('\n'));
    }

    #[test]
    fn set_frontmatter_field_adds_missing_field() {
        let content = "---\nstatus: open\npriority: high\n---\n\n# Title\n";
        let updated = set_field(content, "milestone", "v1").unwrap();
        assert!(updated.contains("status: open"));
        assert!(updated.contains("priority: high"));
        assert!(updated.contains("milestone: v1\n---"));
        assert!(updated.ends_with('\n'));
    }

    #[test]
    fn set_frontmatter_field_ignores_hr_in_body() {
        // '---' in the body must not re-enable frontmatter parsing
        let content = "---\nstatus: open\n---\n\n# Title\n\n---\nstatus: see notes\n";
        let updated = set_field(content, "status", "done").unwrap();
        assert!(
            updated.contains("status: done"),
            "frontmatter status should be updated"
        );
        assert!(
            updated.contains("status: see notes"),
            "body line must not be modified"
        );
    }

    #[test]
    fn set_frontmatter_field_refuses_content_without_frontmatter() {
        // A `---` block later in the body is not frontmatter.
        let content = "# Title\n\n---\nstatus: open\n---\n";
        assert!(set_field(content, "status", "done").is_err());
    }

    #[test]
    fn remove_frontmatter_field_removes_existing_field() {
        let content = "---\nstatus: open\nmilestone: v1\narea: core\n---\n\n# Title\n";
        let updated = remove_field(content, "milestone").unwrap();
        assert!(!updated.contains("milestone:"));
        assert!(updated.contains("status: open"));
        assert!(updated.contains("area: core"));
    }

    #[test]
    fn remove_frontmatter_field_noop_when_field_absent() {
        let content = "---\nstatus: open\narea: core\n---\n\n# Title\n";
        let updated = remove_field(content, "milestone").unwrap();
        assert_eq!(updated, content);
    }

    #[test]
    fn remove_frontmatter_field_ignores_hr_in_body() {
        let content = "---\nstatus: open\nmilestone: v1\n---\n\n# Title\n\n---\nmilestone: fake\n";
        let updated = remove_field(content, "milestone").unwrap();
        assert!(!updated.contains("milestone: v1"));
        assert!(updated.contains("milestone: fake"));
    }

    #[test]
    fn frontmatter_has_type_detects_presence_and_absence() {
        assert_eq!(
            type_key_of("---\ntype: Issue\nstatus: open\n---\n\n# T\n"),
            Some(true)
        );
        assert_eq!(type_key_of("---\nstatus: open\n---\n\n# T\n"), Some(false));
    }

    #[test]
    fn frontmatter_has_type_counts_an_empty_or_null_value_as_present() {
        assert_eq!(
            type_key_of("---\ntype:\nstatus: open\n---\n\n# T\n"),
            Some(true)
        );
        assert_eq!(
            type_key_of("---\ntype: null\nstatus: open\n---\n\n# T\n"),
            Some(true)
        );
    }

    #[test]
    fn frontmatter_has_type_is_none_without_parseable_frontmatter() {
        assert_eq!(type_key_of("# T\n"), None);
        assert_eq!(type_key_of("---\nnot valid yaml: [\n---\n\n# T\n"), None);
    }

    #[test]
    fn frontmatter_has_type_ignores_type_inside_a_multiline_value() {
        let content = "---\nstatus: open\nnote: |\n  type: not a key\n---\n\n# T\n";
        assert_eq!(type_key_of(content), Some(false));
    }

    #[test]
    fn insert_type_field_prepends_and_keeps_other_lines() {
        let content = "---\nstatus: open\nextra: kept # comment\n---\n\n# T\n";
        assert_eq!(
            insert_type(content).unwrap(),
            "---\ntype: Issue\nstatus: open\nextra: kept # comment\n---\n\n# T\n"
        );
    }

    #[test]
    fn insert_type_field_refuses_content_without_frontmatter() {
        assert!(insert_type("# T\n").is_err());
    }

    fn labels_of(content: &str) -> String {
        content
            .lines()
            .find(|l| l.starts_with("labels:"))
            .unwrap()
            .to_string()
    }

    #[test]
    fn set_frontmatter_labels_quotes_only_when_needed() {
        let labels: Vec<String> = ["bug", "found_at:0.17.0", "a: b", ":x", "#x", "", "true"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let content = "---\nstatus: open\nlabels: []\n---\n\n# T\n";
        let updated = set_labels(content, &labels).unwrap();
        assert_eq!(
            labels_of(&updated),
            "labels: [bug, found_at:0.17.0, 'a: b', ':x', '#x', '', 'true']"
        );
        assert_eq!(labels_of(&set_labels(content, &[]).unwrap()), "labels: []");
    }

    #[test]
    fn set_frontmatter_labels_round_trips_through_the_parser() {
        let labels: Vec<String> = [
            "a: b",
            "#x",
            "x #y",
            "@me",
            "it's",
            "- x",
            ":x",
            "say \"hi\"",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let content = "---\nstatus: open\nlabels: [old]\n---\n\n# T\n";
        let updated = set_labels(content, &labels).unwrap();
        assert_eq!(parse(&updated).labels, labels);
    }

    #[test]
    fn set_frontmatter_labels_never_writes_a_label_it_cannot_read_back() {
        // Only a hand-edited file can hold such a label; validate_label rejects
        // new ones. yaml-edit before 0.3.6 rendered it as invalid YAML, which
        // the edit must refuse; later versions quote it. Either way, the file
        // must never end up with a label that reads back differently.
        let content = "---\nstatus: open\nlabels: [old]\n---\n\n# T\n";
        if let Ok(updated) = set_labels(content, &["a\nb".to_string()]) {
            assert_eq!(parse(&updated).labels, ["a\nb"]);
        }
    }

    #[test]
    fn set_frontmatter_labels_replaces_a_block_sequence() {
        for content in [
            "---\nstatus: open\nlabels:\n  - a\n  - b\nnote: kept\n---\n\n# T\n",
            "---\nstatus: open\nlabels:\n- a\n- b\nnote: kept\n---\n\n# T\n",
        ] {
            let labels = vec!["a".to_string(), "b".to_string(), "c".to_string()];
            let updated = set_labels(content, &labels).unwrap();
            assert_eq!(
                updated,
                "---\nstatus: open\nlabels: [a, b, c]\nnote: kept\n---\n\n# T\n"
            );
        }
    }

    #[test]
    fn frontmatter_edits_keep_comments_and_unknown_keys() {
        let content =
            "---\n# lead\nstatus: open  # inline\ncustom: x\nlabels: [a]\n# tail\n---\n\n# T\n";
        let updated = set_field(content, "status", "done").unwrap();
        let updated = set_labels(&updated, &["b".to_string()]).unwrap();
        assert_eq!(
            updated,
            "---\n# lead\nstatus: done  # inline\ncustom: x\nlabels: [b]\n# tail\n---\n\n# T\n"
        );
    }

    #[test]
    fn frontmatter_edits_quote_strings_that_look_like_other_types() {
        let content = "---\nstatus: open\n---\n\n# T\n";
        let updated = set_field(content, "milestone", "1.0").unwrap();
        assert!(updated.contains("milestone: '1.0'"));
    }

    #[test]
    fn frontmatter_edits_refuse_invalid_or_empty_frontmatter() {
        for content in [
            "---\nnot valid yaml: [\n---\n\n# T\n",
            "---\nstatus: open\nstatus: done\n---\n\n# T\n",
            "---\nstatus: open\nfoo: 1\nfoo: 2\n---\n\n# T\n",
            "---\n# only a comment\n---\n\n# T\n",
            "---\n---\n\n# T\n",
            "---\nstatus: open\n\n# no closing fence\n",
            "# no frontmatter\n",
        ] {
            assert!(set_field(content, "status", "done").is_err());
        }
    }

    #[test]
    fn frontmatter_edits_name_why_the_frontmatter_cannot_be_edited() {
        for (content, message) in [
            ("---\n---\n\n# T\n", "frontmatter has no keys to edit"),
            ("---\n---", "frontmatter has no keys to edit"),
            (
                "---\n---\nstatus: open\n---\n\n# T\n",
                "frontmatter has no keys to edit",
            ),
            (
                "---\nstatus: open\n\n# T\n",
                "frontmatter has no closing `---` line",
            ),
        ] {
            let err = set_field(content, "status", "done").unwrap_err();
            assert_eq!(err.to_string(), message);
        }
    }

    #[test]
    fn frontmatter_edits_read_a_leading_dash_line_as_frontmatter_content() {
        let err = set_field("---\n----\nstatus: open\n---\n\n# T\n", "status", "done").unwrap_err();
        assert!(
            err.to_string().starts_with("frontmatter is not valid YAML"),
            "{err}"
        );
    }

    #[test]
    fn frontmatter_edits_refuse_a_closing_line_that_only_starts_with_three_dashes() {
        let err = set_field("---\nstatus: open\n----\n\n# T\n", "status", "done").unwrap_err();
        assert_eq!(err.to_string(), "frontmatter has no closing `---` line");
    }

    #[test]
    fn frontmatter_edits_handle_a_closing_fence_without_newline() {
        let updated = set_field("---\nstatus: open\n---", "status", "done").unwrap();
        assert_eq!(updated, "---\nstatus: done\n---");
    }

    #[test]
    fn frontmatter_has_type_is_none_for_frontmatter_without_keys() {
        assert_eq!(type_key_of("---\n# c\n---\n\n# T\n"), None);
        assert_eq!(type_key_of("---\n---\ntype: Issue\n---\n"), None);
    }

    // ── status change times ──────────────────────────────────────────────────

    const T1: &str = "2026-12-18T09:00:00+09:00";
    const T2: &str = "2026-12-19T10:30:00+09:00";

    fn fm_value(content: &str, field: &str) -> Option<String> {
        let fm = IssueDocument::parse(content).ok()?.frontmatter();
        let map: HashMap<String, serde_json::Value> = from_yaml(fm).ok()?;
        map.get(field)?.as_str().map(str::to_owned)
    }

    #[test]
    fn in_progress_writes_started_at_the_first_time() {
        let content = "---\nstatus: open\n---\n\n# T\n";
        let updated = set_status(content, Status::InProgress, T1).unwrap();
        assert_eq!(fm_value(&updated, "status").as_deref(), Some("in-progress"));
        assert_eq!(fm_value(&updated, STARTED_AT).as_deref(), Some(T1));
        assert_eq!(fm_value(&updated, CLOSED_AT), None);
    }

    #[test]
    fn in_progress_keeps_an_earlier_started_at() {
        let content = format!("---\nstatus: pending\nstarted_at: {T1}\n---\n\n# T\n");
        let updated = set_status(&content, Status::InProgress, T2).unwrap();
        assert_eq!(fm_value(&updated, STARTED_AT).as_deref(), Some(T1));
    }

    #[test]
    fn in_progress_fills_a_started_at_left_empty() {
        for empty in ["", " ~", " null", " ''", " \"\""] {
            let content = format!("---\nstatus: open\nstarted_at:{empty}\n---\n\n# T\n");
            let updated = set_status(&content, Status::InProgress, T1).unwrap();
            assert_eq!(
                fm_value(&updated, STARTED_AT).as_deref(),
                Some(T1),
                "{empty:?}"
            );
        }
    }

    #[test]
    fn done_writes_closed_at_and_keeps_started_at() {
        let content = format!("---\nstatus: in-progress\nstarted_at: {T1}\n---\n\n# T\n");
        let updated = set_status(&content, Status::Done, T2).unwrap();
        assert_eq!(fm_value(&updated, "status").as_deref(), Some("done"));
        assert_eq!(fm_value(&updated, STARTED_AT).as_deref(), Some(T1));
        assert_eq!(fm_value(&updated, CLOSED_AT).as_deref(), Some(T2));
    }

    #[test]
    fn done_without_a_start_leaves_started_at_absent() {
        let content = "---\nstatus: open\n---\n\n# T\n";
        let updated = set_status(content, Status::Done, T1).unwrap();
        assert_eq!(fm_value(&updated, STARTED_AT), None);
        assert_eq!(fm_value(&updated, CLOSED_AT).as_deref(), Some(T1));
    }

    #[test]
    fn done_replaces_an_earlier_closed_at() {
        let content = format!("---\nstatus: open\nclosed_at: {T1}\n---\n\n# T\n");
        let updated = set_status(&content, Status::Done, T2).unwrap();
        assert_eq!(fm_value(&updated, CLOSED_AT).as_deref(), Some(T2));
    }

    #[test]
    fn leaving_done_removes_closed_at_and_keeps_the_other_times() {
        for status in [Status::Open, Status::Pending, Status::InProgress] {
            let content = format!(
                "---\nstatus: done\ncreated_at: {T1}\nstarted_at: {T1}\nclosed_at: {T2}\n---\n\n# T\n"
            );
            let updated = set_status(&content, status, T2).unwrap();
            assert_eq!(fm_value(&updated, CLOSED_AT), None, "{status}");
            assert_eq!(
                fm_value(&updated, CREATED_AT).as_deref(),
                Some(T1),
                "{status}"
            );
            assert_eq!(
                fm_value(&updated, STARTED_AT).as_deref(),
                Some(T1),
                "{status}"
            );
        }
    }

    #[test]
    fn set_frontmatter_field_keeps_the_trailing_comment() {
        let content = "---\nstatus: open  # note\npriority: high\n---\n\n# Title\n";
        let updated = set_field(content, "status", "done").unwrap();
        assert_eq!(
            updated,
            "---\nstatus: done  # note\npriority: high\n---\n\n# Title\n"
        );
    }

    #[test]
    fn remove_frontmatter_field_drops_only_that_key() {
        let content = "---\nstatus: open\nmilestone: v1\n---\n\n# Title\n";
        let updated = remove_field(content, "milestone").unwrap();
        assert_eq!(updated, "---\nstatus: open\n---\n\n# Title\n");
    }
}
