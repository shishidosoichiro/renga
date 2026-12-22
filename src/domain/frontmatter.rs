//! Reading and editing frontmatter. Every function takes the text of an
//! issue file; the edits return the edited text.

use std::{collections::HashMap, path::Path, str::FromStr};

use anyhow::{Context as _, Result};
use serde::de::IgnoredAny;

use crate::domain::{issue::Status, yaml::from_yaml_without_repeated_keys};

/// Apply `edit` to the frontmatter mapping and return the updated file content.
///
/// The frontmatter is edited through a lossless YAML syntax tree, so only the
/// values that `edit` touches change: comments, key order, and the formatting
/// of every other key are kept, and a value written in any YAML style (for
/// example a block sequence) is replaced as a whole. The body is never
/// touched. Content without frontmatter is returned unchanged.
///
/// Fails when the frontmatter is not valid YAML or holds no keys: such an
/// issue has status `unknown`, which renga treats as read-only.
fn edit_frontmatter(content: &str, edit: impl FnOnce(&yaml_edit::Mapping)) -> Result<String> {
    if content.starts_with("---\r\n") {
        anyhow::bail!("frontmatter with CRLF line endings cannot be edited");
    }
    if !content.starts_with("---\n") {
        return Ok(content.to_string());
    }
    let Some((fm, after)) = frontmatter_bounds(content) else {
        anyhow::bail!("frontmatter has no closing `---` line");
    };

    // Refuse to edit frontmatter that is not valid YAML or repeats a key:
    // with a key written twice, it is unclear which one an edit should
    // change. This check is stricter than the reader, which reads past a
    // repeated key that `FrontmatterRaw` does not name.
    from_yaml_without_repeated_keys::<IgnoredAny>(fm)
        .map_err(|e| anyhow::anyhow!("frontmatter is not valid YAML: {e}"))?;
    let file = yaml_edit::YamlFile::from_str(&format!("{fm}\n"))
        .map_err(|e| anyhow::anyhow!("frontmatter is not valid YAML: {e}"))?;
    let mapping = file
        .documents()
        .next()
        .and_then(|doc| doc.as_mapping())
        .context("frontmatter has no keys to edit")?;
    edit(&mapping);

    let mut fm = file.to_string();
    if !fm.ends_with('\n') {
        fm.push('\n');
    }
    // Never write what the same strict check would refuse. yaml-edit before
    // 0.3.6 rendered some values invalidly (e.g. a string with a line break
    // inside `[ ]`), and Cargo.toml still accepts those versions.
    from_yaml_without_repeated_keys::<IgnoredAny>(&fm)
        .map_err(|e| anyhow::anyhow!("editing the frontmatter would produce invalid YAML: {e}"))?;
    Ok(format!("---\n{fm}{after}"))
}

/// Set a single frontmatter field, keeping everything else as written.
///
/// The value is written as a YAML string, quoted only when needed. If the
/// field is missing it is added after the existing keys. See
/// `edit_frontmatter` for what is preserved and when this fails.
pub fn set_frontmatter_field(content: &str, field: &str, value: &str) -> Result<String> {
    edit_frontmatter(content, |m| m.set(field, value))
}

/// Remove a single frontmatter field, keeping everything else as written.
///
/// Content without the field is returned unchanged. See `edit_frontmatter` for
/// what is preserved and when this fails.
pub fn remove_frontmatter_field(content: &str, field: &str) -> Result<String> {
    edit_frontmatter(content, |m| {
        m.remove(field);
    })
}

/// The frontmatter field that records when an issue was created.
pub(crate) const CREATED_AT: &str = "created_at";

/// The frontmatter field that records when an issue was first started.
pub(crate) const STARTED_AT: &str = "started_at";

/// The frontmatter field that records when an issue was last closed.
pub(crate) const CLOSED_AT: &str = "closed_at";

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
///
/// See `edit_frontmatter` for what is preserved and when this fails.
pub(crate) fn set_status_and_times(content: &str, status: Status, now: &str) -> Result<String> {
    edit_frontmatter(content, |m| {
        m.set("status", status.to_string());
        match status {
            Status::Done => m.set(CLOSED_AT, now),
            Status::InProgress => {
                if !has_value(m, STARTED_AT) {
                    m.set(STARTED_AT, now);
                }
                m.remove(CLOSED_AT);
            }
            Status::Open | Status::Pending | Status::Unknown => {
                m.remove(CLOSED_AT);
            }
        }
    })
}

/// Whether `field` is present with a value: not `null`, `~`, or an empty
/// string (quoted or not).
fn has_value(m: &yaml_edit::Mapping, field: &str) -> bool {
    m.get(field).is_some_and(|v| match v.as_scalar() {
        Some(s) => !s.is_null() && !s.as_string().is_empty(),
        None => true,
    })
}

/// Set the `labels` field to a one-line flow sequence such as
/// `[bug, 'a: b']`, quoting each label only when YAML needs it.
///
/// The labels are passed as a flow sequence on purpose: yaml-edit 0.3 writes
/// an invalid `labels: - a` when given a plain list.
pub(crate) fn set_frontmatter_labels(content: &str, labels: &[String]) -> Result<String> {
    edit_frontmatter(content, |m| {
        let seq = yaml_edit::Sequence::new_flow();
        for l in labels {
            seq.push(l.as_str());
        }
        m.set("labels", seq);
    })
}

/// The OKF `type` value renga writes into issue frontmatter.
pub(crate) const ISSUE_TYPE: &str = "Issue";

/// Whether the frontmatter declares a `type` key.
///
/// Returns `None` when the file has no frontmatter, it cannot be parsed, or it
/// holds no keys, so callers can leave such files to `validate`. The key is looked up through the
/// YAML parser rather than by line prefix, so a `type:` line inside a
/// multi-line value is not mistaken for the key. A key whose value is empty or
/// `null` still counts as present; adding another `type` line would duplicate
/// the key.
pub(crate) fn frontmatter_has_type(content: &str) -> Option<bool> {
    let (fm_str, _) = split_frontmatter(content)?;
    // An empty frontmatter reads as `None`, like any frontmatter that is not
    // a mapping.
    let keys: HashMap<String, IgnoredAny> =
        from_yaml_without_repeated_keys::<Option<_>>(fm_str).ok()??;
    Some(keys.contains_key("type"))
}

/// Add `type: Issue` as the first frontmatter key, keeping everything else as
/// written.
///
/// Callers must check [`frontmatter_has_type`] first: if `type` already exists,
/// its value is overwritten in place.
pub(crate) fn insert_type_field(content: &str) -> Result<String> {
    edit_frontmatter(content, |m| m.insert_at_index(0, "type", ISSUE_TYPE))
}

/// Split `content` into its frontmatter and its body.
///
/// The frontmatter starts after a `---` line at the very start of `content`
/// and ends at the next line that is exactly `---`; the body is what
/// follows. A closing `---` at the end of `content` with no newline after it
/// leaves the body empty. A `---` line right after the opening one closes an
/// empty frontmatter (`""`). A line that only starts with `---`, such as
/// `----` or `--- ` with a trailing space, does not close the frontmatter.
/// `None` when `content` does not start with `---\n` or nothing closes the
/// frontmatter.
pub(crate) fn split_frontmatter(content: &str) -> Option<(&str, &str)> {
    let (fm, closing) = frontmatter_bounds(content)?;
    Some((fm, closing.strip_prefix("---\n").unwrap_or("")))
}

/// Like [`split_frontmatter`], but fails with the reason when there is no
/// frontmatter to split: `content` does not start with `---\n`, or nothing
/// closes the frontmatter. When the file uses CRLF line endings, the error
/// says so. `path` is named in the error.
pub(crate) fn require_frontmatter<'a>(path: &Path, content: &'a str) -> Result<(&'a str, &'a str)> {
    split_frontmatter(content).with_context(|| {
        if content.starts_with("---\n") {
            format!(
                "frontmatter has no closing `---` line in {}",
                path.display()
            )
        } else if content.starts_with("---\r\n") {
            format!(
                "frontmatter with CRLF line endings cannot be read in {}",
                path.display()
            )
        } else {
            format!("no frontmatter in {}", path.display())
        }
    })
}

/// The frontmatter of `content`, and the rest of `content` from its closing
/// `---` line on. The rules are those of [`split_frontmatter`].
fn frontmatter_bounds(content: &str) -> Option<(&str, &str)> {
    let rest = content.strip_prefix("---\n")?;
    if rest == "---" || rest.starts_with("---\n") {
        Some(("", rest))
    } else if let Some(pos) = rest.find("\n---\n") {
        Some((&rest[..pos], &rest[pos + 1..]))
    } else {
        let fm = rest.strip_suffix("\n---")?;
        Some((fm, &rest[fm.len() + 1..]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{issue::Issue, yaml::from_yaml};
    use std::path::Path;

    #[test]
    fn set_frontmatter_field_updates_status() {
        let content = "---\nstatus: open\npriority: high\narea: core\n---\n\n# Title\n";
        let updated = set_frontmatter_field(content, "status", "done").unwrap();
        assert!(updated.contains("status: done"));
        assert!(updated.contains("priority: high"));
        assert!(updated.contains("area: core"));
        assert!(updated.ends_with('\n'));
    }

    #[test]
    fn set_frontmatter_field_adds_missing_field() {
        let content = "---\nstatus: open\npriority: high\n---\n\n# Title\n";
        let updated = set_frontmatter_field(content, "milestone", "v1").unwrap();
        assert!(updated.contains("status: open"));
        assert!(updated.contains("priority: high"));
        assert!(updated.contains("milestone: v1\n---"));
        assert!(updated.ends_with('\n'));
    }

    #[test]
    fn set_frontmatter_field_ignores_hr_in_body() {
        // '---' in the body must not re-enable frontmatter parsing
        let content = "---\nstatus: open\n---\n\n# Title\n\n---\nstatus: see notes\n";
        let updated = set_frontmatter_field(content, "status", "done").unwrap();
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
    fn set_frontmatter_field_no_frontmatter_content_unchanged() {
        // content without frontmatter must be returned as-is
        let content = "# Title\n\n---\nstatus: open\n---\n";
        let updated = set_frontmatter_field(content, "status", "done").unwrap();
        assert_eq!(updated, content);
    }

    #[test]
    fn remove_frontmatter_field_removes_existing_field() {
        let content = "---\nstatus: open\nmilestone: v1\narea: core\n---\n\n# Title\n";
        let updated = remove_frontmatter_field(content, "milestone").unwrap();
        assert!(!updated.contains("milestone:"));
        assert!(updated.contains("status: open"));
        assert!(updated.contains("area: core"));
    }

    #[test]
    fn remove_frontmatter_field_noop_when_field_absent() {
        let content = "---\nstatus: open\narea: core\n---\n\n# Title\n";
        let updated = remove_frontmatter_field(content, "milestone").unwrap();
        assert_eq!(updated, content);
    }

    #[test]
    fn remove_frontmatter_field_ignores_hr_in_body() {
        let content = "---\nstatus: open\nmilestone: v1\n---\n\n# Title\n\n---\nmilestone: fake\n";
        let updated = remove_frontmatter_field(content, "milestone").unwrap();
        assert!(!updated.contains("milestone: v1"));
        assert!(updated.contains("milestone: fake"));
    }

    #[test]
    fn frontmatter_has_type_detects_presence_and_absence() {
        assert_eq!(
            frontmatter_has_type("---\ntype: Issue\nstatus: open\n---\n\n# T\n"),
            Some(true)
        );
        assert_eq!(
            frontmatter_has_type("---\nstatus: open\n---\n\n# T\n"),
            Some(false)
        );
    }

    #[test]
    fn frontmatter_has_type_counts_an_empty_or_null_value_as_present() {
        assert_eq!(
            frontmatter_has_type("---\ntype:\nstatus: open\n---\n\n# T\n"),
            Some(true)
        );
        assert_eq!(
            frontmatter_has_type("---\ntype: null\nstatus: open\n---\n\n# T\n"),
            Some(true)
        );
    }

    #[test]
    fn frontmatter_has_type_is_none_without_parseable_frontmatter() {
        assert_eq!(frontmatter_has_type("# T\n"), None);
        assert_eq!(
            frontmatter_has_type("---\nnot valid yaml: [\n---\n\n# T\n"),
            None
        );
    }

    #[test]
    fn frontmatter_has_type_ignores_type_inside_a_multiline_value() {
        let content = "---\nstatus: open\nnote: |\n  type: not a key\n---\n\n# T\n";
        assert_eq!(frontmatter_has_type(content), Some(false));
    }

    #[test]
    fn insert_type_field_prepends_and_keeps_other_lines() {
        let content = "---\nstatus: open\nextra: kept # comment\n---\n\n# T\n";
        assert_eq!(
            insert_type_field(content).unwrap(),
            "---\ntype: Issue\nstatus: open\nextra: kept # comment\n---\n\n# T\n"
        );
    }

    #[test]
    fn insert_type_field_leaves_content_without_frontmatter_unchanged() {
        assert_eq!(insert_type_field("# T\n").unwrap(), "# T\n");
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
        let updated = set_frontmatter_labels(content, &labels).unwrap();
        assert_eq!(
            labels_of(&updated),
            "labels: [bug, found_at:0.17.0, 'a: b', ':x', '#x', '', 'true']"
        );
        assert_eq!(
            labels_of(&set_frontmatter_labels(content, &[]).unwrap()),
            "labels: []"
        );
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
        let updated = set_frontmatter_labels(content, &labels).unwrap();
        let issue = Issue::parse(
            "1".to_string(),
            Path::new("issues/open/1-t.md"),
            &updated,
            "t",
        )
        .unwrap();
        assert_eq!(issue.labels, labels);
    }

    #[test]
    fn set_frontmatter_labels_never_writes_a_label_it_cannot_read_back() {
        // Only a hand-edited file can hold such a label; validate_label rejects
        // new ones. yaml-edit before 0.3.6 rendered it as invalid YAML, which
        // the edit must refuse; later versions quote it. Either way, the file
        // must never end up with a label that reads back differently.
        let content = "---\nstatus: open\nlabels: [old]\n---\n\n# T\n";
        if let Ok(updated) = set_frontmatter_labels(content, &["a\nb".to_string()]) {
            let issue = Issue::parse("1".to_string(), Path::new("1-t.md"), &updated, "t").unwrap();
            assert_eq!(issue.labels, ["a\nb"]);
        }
    }

    #[test]
    fn set_frontmatter_labels_replaces_a_block_sequence() {
        for content in [
            "---\nstatus: open\nlabels:\n  - a\n  - b\nnote: kept\n---\n\n# T\n",
            "---\nstatus: open\nlabels:\n- a\n- b\nnote: kept\n---\n\n# T\n",
        ] {
            let labels = vec!["a".to_string(), "b".to_string(), "c".to_string()];
            let updated = set_frontmatter_labels(content, &labels).unwrap();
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
        let updated = set_frontmatter_field(content, "status", "done").unwrap();
        let updated = set_frontmatter_labels(&updated, &["b".to_string()]).unwrap();
        assert_eq!(
            updated,
            "---\n# lead\nstatus: done  # inline\ncustom: x\nlabels: [b]\n# tail\n---\n\n# T\n"
        );
    }

    #[test]
    fn frontmatter_edits_quote_strings_that_look_like_other_types() {
        let content = "---\nstatus: open\n---\n\n# T\n";
        let updated = set_frontmatter_field(content, "milestone", "1.0").unwrap();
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
            "---\r\nstatus: open\r\n---\r\n\r\n# T\r\n",
        ] {
            assert!(set_frontmatter_field(content, "status", "done").is_err());
        }
        assert_eq!(
            set_frontmatter_field("# no frontmatter\n", "status", "done").unwrap(),
            "# no frontmatter\n"
        );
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
            let err = set_frontmatter_field(content, "status", "done").unwrap_err();
            assert_eq!(err.to_string(), message);
        }
    }

    #[test]
    fn split_frontmatter_closes_only_at_a_line_that_is_exactly_three_dashes() {
        assert_eq!(
            split_frontmatter("---\na: 1\n---\n\n# T\n"),
            Some(("a: 1", "\n# T\n"))
        );
        assert_eq!(split_frontmatter("---\na: 1\n---"), Some(("a: 1", "")));
        assert_eq!(
            split_frontmatter("---\n---\n\n# T\n"),
            Some(("", "\n# T\n"))
        );
        assert_eq!(split_frontmatter("---\n---"), Some(("", "")));
        assert_eq!(split_frontmatter("---\n---\n"), Some(("", "")));
        assert_eq!(
            split_frontmatter("---\n---\nstatus: open\n---\n\n# T\n"),
            Some(("", "status: open\n---\n\n# T\n"))
        );
        for content in [
            "---\na: 1\n----\n\n# T\n",
            "---\na: 1\n--- x\n\n# T\n",
            "---\na: 1\n--- \n\n# T\n",
            "---\na: 1\n----",
        ] {
            assert_eq!(split_frontmatter(content), None, "{content:?}");
        }
        assert_eq!(
            split_frontmatter("---\na: |\n  ----\n---\n# T\n"),
            Some(("a: |\n  ----", "# T\n"))
        );
    }

    #[test]
    fn frontmatter_edits_read_a_leading_dash_line_as_frontmatter_content() {
        let err = set_frontmatter_field("---\n----\nstatus: open\n---\n\n# T\n", "status", "done")
            .unwrap_err();
        assert!(
            err.to_string().starts_with("frontmatter is not valid YAML"),
            "{err}"
        );
    }

    #[test]
    fn require_frontmatter_names_why_there_is_none() {
        let path = Path::new("issues/open/1-t.md");
        for (content, message) in [
            ("# T\n", "no frontmatter in issues/open/1-t.md"),
            (
                "---\r\nstatus: open\r\n---\r\n",
                "frontmatter with CRLF line endings cannot be read in issues/open/1-t.md",
            ),
            (
                "---\nstatus: open\n\n# T\n",
                "frontmatter has no closing `---` line in issues/open/1-t.md",
            ),
        ] {
            let err = require_frontmatter(path, content).unwrap_err();
            assert_eq!(err.to_string(), message);
        }
        assert_eq!(
            require_frontmatter(path, "---\na: 1\n---\n# T\n").unwrap(),
            ("a: 1", "# T\n")
        );
    }

    #[test]
    fn frontmatter_edits_refuse_a_closing_line_that_only_starts_with_three_dashes() {
        let err = set_frontmatter_field("---\nstatus: open\n----\n\n# T\n", "status", "done")
            .unwrap_err();
        assert_eq!(err.to_string(), "frontmatter has no closing `---` line");
    }

    #[test]
    fn frontmatter_edits_handle_a_closing_fence_without_newline() {
        let updated = set_frontmatter_field("---\nstatus: open\n---", "status", "done").unwrap();
        assert_eq!(updated, "---\nstatus: done\n---");
    }

    #[test]
    fn frontmatter_has_type_is_none_for_frontmatter_without_keys() {
        assert_eq!(frontmatter_has_type("---\n# c\n---\n\n# T\n"), None);
        assert_eq!(frontmatter_has_type("---\n---\ntype: Issue\n---\n"), None);
    }

    // ── status change times ──────────────────────────────────────────────────

    const T1: &str = "2026-12-18T09:00:00+09:00";
    const T2: &str = "2026-12-19T10:30:00+09:00";

    fn fm_value(content: &str, field: &str) -> Option<String> {
        let (fm, _) = split_frontmatter(content)?;
        let map: HashMap<String, serde_json::Value> = from_yaml(fm).ok()?;
        map.get(field)?.as_str().map(str::to_owned)
    }

    #[test]
    fn in_progress_writes_started_at_the_first_time() {
        let content = "---\nstatus: open\n---\n\n# T\n";
        let updated = set_status_and_times(content, Status::InProgress, T1).unwrap();
        assert_eq!(fm_value(&updated, "status").as_deref(), Some("in-progress"));
        assert_eq!(fm_value(&updated, STARTED_AT).as_deref(), Some(T1));
        assert_eq!(fm_value(&updated, CLOSED_AT), None);
    }

    #[test]
    fn in_progress_keeps_an_earlier_started_at() {
        let content = format!("---\nstatus: pending\nstarted_at: {T1}\n---\n\n# T\n");
        let updated = set_status_and_times(&content, Status::InProgress, T2).unwrap();
        assert_eq!(fm_value(&updated, STARTED_AT).as_deref(), Some(T1));
    }

    #[test]
    fn in_progress_fills_a_started_at_left_empty() {
        for empty in ["", " ~", " null", " ''", " \"\""] {
            let content = format!("---\nstatus: open\nstarted_at:{empty}\n---\n\n# T\n");
            let updated = set_status_and_times(&content, Status::InProgress, T1).unwrap();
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
        let updated = set_status_and_times(&content, Status::Done, T2).unwrap();
        assert_eq!(fm_value(&updated, "status").as_deref(), Some("done"));
        assert_eq!(fm_value(&updated, STARTED_AT).as_deref(), Some(T1));
        assert_eq!(fm_value(&updated, CLOSED_AT).as_deref(), Some(T2));
    }

    #[test]
    fn done_without_a_start_leaves_started_at_absent() {
        let content = "---\nstatus: open\n---\n\n# T\n";
        let updated = set_status_and_times(content, Status::Done, T1).unwrap();
        assert_eq!(fm_value(&updated, STARTED_AT), None);
        assert_eq!(fm_value(&updated, CLOSED_AT).as_deref(), Some(T1));
    }

    #[test]
    fn done_replaces_an_earlier_closed_at() {
        let content = format!("---\nstatus: open\nclosed_at: {T1}\n---\n\n# T\n");
        let updated = set_status_and_times(&content, Status::Done, T2).unwrap();
        assert_eq!(fm_value(&updated, CLOSED_AT).as_deref(), Some(T2));
    }

    #[test]
    fn leaving_done_removes_closed_at_and_keeps_the_other_times() {
        for status in [Status::Open, Status::Pending, Status::InProgress] {
            let content = format!(
                "---\nstatus: done\ncreated_at: {T1}\nstarted_at: {T1}\nclosed_at: {T2}\n---\n\n# T\n"
            );
            let updated = set_status_and_times(&content, status, T2).unwrap();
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
        let updated = set_frontmatter_field(content, "status", "done").unwrap();
        assert_eq!(
            updated,
            "---\nstatus: done  # note\npriority: high\n---\n\n# Title\n"
        );
    }

    #[test]
    fn remove_frontmatter_field_drops_only_that_key() {
        let content = "---\nstatus: open\nmilestone: v1\n---\n\n# Title\n";
        let updated = remove_frontmatter_field(content, "milestone").unwrap();
        assert_eq!(updated, "---\nstatus: open\n---\n\n# Title\n");
    }
}
