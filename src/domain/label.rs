//! Label validation and the label filter of `renga list`.

use anyhow::Result;

/// Validate a label string for use in YAML flow sequences.
///
/// Labels are stored as unquoted scalars inside a YAML inline sequence
/// (`labels: [bug, urgent]`). Characters that act as YAML flow-sequence
/// delimiters (`,`, `[`, `]`, `{`, `}`) would silently corrupt the sequence
/// if left unquoted, so they are rejected here.
///
/// # Errors
///
/// Returns an error when `label` contains `,`, `[`, `]`, `{`, or `}`, or ends
/// with `*`.
///
/// A trailing `*` is reserved for prefix matching in `renga list --label`, so
/// a label ending in `*` could never be matched exactly.
pub fn validate_label(label: &str) -> Result<()> {
    validate_label_chars(label)?;
    if label.ends_with('*') {
        anyhow::bail!(
            "label '{label}' ends with '*', which is reserved for prefix matching in `renga list --label`"
        );
    }
    Ok(())
}

/// Check only the characters that would break the inline YAML label list.
///
/// Used when removing a label, so a label that predates the trailing-`*`
/// rule can still be removed. Line breaks are rejected because yaml-edit 0.3
/// renders such a string inside `[ ]` as invalid YAML, which
/// `edit_frontmatter` would then refuse to write.
pub(crate) fn validate_label_chars(label: &str) -> Result<()> {
    if label.contains(['\n', '\r']) {
        anyhow::bail!("label {label:?} contains a line break");
    }
    for ch in [',', '[', ']', '{', '}'] {
        if label.contains(ch) {
            anyhow::bail!(
                "label '{}' contains invalid character '{}'; use a separate --label flag for each label",
                label,
                ch
            );
        }
    }
    Ok(())
}

/// Label conditions for `renga list`: labels an issue must have and labels it
/// must not have.
///
/// A pattern ending in `*` matches any label that starts with the text before
/// the `*`; any other pattern must match a label exactly.
#[derive(Debug, Default)]
pub struct LabelFilter {
    include: Vec<String>,
    exclude: Vec<String>,
}

impl LabelFilter {
    /// Build a filter from patterns that must all match (`include`) and
    /// patterns none of which may match (`exclude`).
    pub fn new(include: Vec<String>, exclude: Vec<String>) -> Self {
        Self { include, exclude }
    }

    /// Whether an issue with these labels passes the filter.
    ///
    /// An issue without labels passes any filter that has no `include`
    /// patterns.
    pub fn matches(&self, labels: &[String]) -> bool {
        let has = |pattern: &String| labels.iter().any(|l| label_matches(pattern, l));
        self.include.iter().all(has) && !self.exclude.iter().any(has)
    }
}

fn label_matches(pattern: &str, label: &str) -> bool {
    match pattern.strip_suffix('*') {
        Some(prefix) => label.starts_with(prefix),
        None => label == pattern,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn label_filter_treats_inner_star_as_a_literal() {
        let filter = LabelFilter::new(vec!["a*b".into()], vec![]);
        assert!(filter.matches(&["a*b".to_string()]));
        assert!(!filter.matches(&["axb".to_string()]));
    }

    #[test]
    fn label_filter_without_patterns_matches_everything() {
        let filter = LabelFilter::default();
        assert!(filter.matches(&[]));
        assert!(filter.matches(&["bug".to_string()]));
    }

    #[test]
    fn label_filter_include_is_exact_unless_starred() {
        let exact = LabelFilter::new(vec!["found_at".into()], vec![]);
        assert!(!exact.matches(&["found_at:0.1.0".to_string()]));
        let prefix = LabelFilter::new(vec!["found_at*".into()], vec![]);
        assert!(prefix.matches(&["found_at:0.1.0".to_string()]));
    }

    #[test]
    fn label_filter_include_requires_every_pattern() {
        let filter = LabelFilter::new(vec!["a".into(), "b".into()], vec![]);
        assert!(filter.matches(&["a".to_string(), "b".to_string()]));
        assert!(!filter.matches(&["a".to_string()]));
    }

    #[test]
    fn label_filter_exclude_passes_unlabelled_issues() {
        let filter = LabelFilter::new(vec![], vec!["inbox".into()]);
        assert!(filter.matches(&[]));
        assert!(!filter.matches(&["inbox".to_string()]));
    }

    #[test]
    fn validate_label_chars_allows_trailing_star() {
        assert!(validate_label_chars("old*").is_ok());
        assert!(validate_label_chars("a,b").is_err());
    }

    #[test]
    fn validate_label_rejects_line_breaks() {
        assert!(validate_label("a\nb").is_err());
        assert!(validate_label("a\rb").is_err());
        assert!(validate_label_chars("a\nb").is_err());
    }

    #[test]
    fn validate_label_rejects_flow_delimiters_and_a_trailing_star() {
        assert!(validate_label("bug").is_ok());
        assert!(validate_label("a*b").is_ok());
        assert!(validate_label("bug, urgent").is_err());
        assert!(validate_label("[invalid]").is_err());
        assert!(validate_label("rollback:*").is_err());
    }

    #[test]
    fn label_filter_requires_an_include_match_and_no_exclude_match() {
        let filter = LabelFilter::new(vec!["found_at:*".into()], vec!["wontfix".into()]);
        assert!(filter.matches(&["found_at:0.17.0".to_string()]));
        assert!(!filter.matches(&["found_at:0.17.0".to_string(), "wontfix".to_string()]));
        assert!(!filter.matches(&[]));
    }
}
