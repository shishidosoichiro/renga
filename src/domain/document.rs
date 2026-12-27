//! The text of an issue file, split into its frontmatter and its body.
//!
//! [`IssueDocument::parse`] is the only function that decides where the
//! frontmatter ends and the body begins. [`IssueDocument::edit`] and
//! [`IssueDocument::new_file`] are the only functions that put the text of an
//! issue file together.

use std::path::Path;

use anyhow::Result;

use crate::domain::{
    frontmatter::{edit_yaml, has_type_key, FieldEdit, ISSUE_TYPE},
    issue::Status,
    markdown::{heading_line, title_heading},
};

/// Why the text of a file has no frontmatter to split off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub(crate) enum DocumentError {
    /// The text does not start with a `---` line.
    #[error("no frontmatter")]
    Missing,
    /// The text starts with a `---` line, but no later line closes it.
    #[error("frontmatter has no closing `---` line")]
    Unclosed,
    /// The text starts with a `---` line that ends in CRLF.
    #[error("frontmatter with CRLF line endings cannot be read")]
    Crlf,
}

/// The text of an issue file, split into its frontmatter and its body.
///
/// The frontmatter starts after a `---` line at the very start of the text
/// and ends at the next line that is exactly `---`; the body is what follows.
/// A closing `---` at the end of the text with no newline after it leaves the
/// body empty. A `---` line right after the opening one closes an empty
/// frontmatter. A line that only starts with `---`, such as `----` or `--- `
/// with a trailing space, does not close the frontmatter.
#[derive(Debug, Clone, Copy)]
pub(crate) struct IssueDocument<'a> {
    text: &'a str,
    /// The frontmatter, without the `---` lines and without the newline
    /// before the closing one.
    frontmatter: &'a str,
    /// The text from the closing `---` line to the end.
    closing: &'a str,
}

impl<'a> IssueDocument<'a> {
    /// Split `text` into its frontmatter and its body.
    pub(crate) fn parse(text: &'a str) -> Result<Self, DocumentError> {
        let Some(rest) = text.strip_prefix("---\n") else {
            return Err(if text.starts_with("---\r\n") {
                DocumentError::Crlf
            } else {
                DocumentError::Missing
            });
        };
        let (frontmatter, closing) = if rest == "---" || rest.starts_with("---\n") {
            ("", rest)
        } else if let Some(pos) = rest.find("\n---\n") {
            (&rest[..pos], &rest[pos + 1..])
        } else {
            let fm = rest.strip_suffix("\n---").ok_or(DocumentError::Unclosed)?;
            (fm, &rest[fm.len() + 1..])
        };
        Ok(IssueDocument {
            text,
            frontmatter,
            closing,
        })
    }

    /// Like [`IssueDocument::parse`], but the error names `path`.
    pub(crate) fn parse_at(path: &Path, text: &'a str) -> Result<Self> {
        Self::parse(text).map_err(|e| anyhow::anyhow!("{e} in {}", path.display()))
    }

    /// The whole text of the file.
    pub(crate) fn text(&self) -> &'a str {
        self.text
    }

    /// The frontmatter, without the `---` lines and without the newline
    /// before the closing one.
    pub(crate) fn frontmatter(&self) -> &'a str {
        self.frontmatter
    }

    /// The text after the closing `---` line.
    pub(crate) fn body(&self) -> &'a str {
        self.closing.strip_prefix("---\n").unwrap_or("")
    }

    /// Whether the frontmatter declares a `type` key; see [`has_type_key`].
    pub(crate) fn has_type_key(&self) -> Option<bool> {
        has_type_key(self.frontmatter)
    }

    /// The text of the file with `edit` applied.
    ///
    /// The changes are made in this order: the frontmatter, the title, the
    /// body, and the appended text. When only the frontmatter changes, the
    /// text from the closing `---` line on is kept byte for byte. When the
    /// title or the body changes, the file is written as the frontmatter, one
    /// blank line, and the body.
    ///
    /// Fails when the frontmatter must change but cannot be edited (see
    /// [`edit_yaml`]).
    pub(crate) fn edit(&self, edit: &DocumentEdit) -> Result<String> {
        let new_frontmatter = if edit.fields.is_empty() {
            None
        } else {
            Some(edit_yaml(self.frontmatter, &edit.fields)?)
        };

        let mut body = None;
        if let Some(title) = &edit.title {
            body = Some(replace_or_prepend_heading(
                self.body().trim_start_matches('\n'),
                title,
            ));
        }
        if let Some(text) = &edit.body {
            body = Some(format!("{text}\n"));
        }

        let content = match (body, &new_frontmatter) {
            (Some(body), Some(fm)) => {
                let fm = fm.strip_suffix('\n').unwrap_or(fm);
                format!("---\n{fm}\n---\n\n{body}")
            }
            (Some(body), None) => format!("---\n{}\n---\n\n{body}", self.frontmatter),
            (None, Some(fm)) => format!("---\n{fm}{}", self.closing),
            (None, None) => self.text.to_string(),
        };

        Ok(match &edit.append {
            Some(text) => append(&content, text),
            None => content,
        })
    }

    /// The text of a new issue file: `type`, `schema_version`, `status:
    /// open`, `priority`, an empty `area`, and empty `labels`, then the title
    /// and the body, with `edit` applied.
    ///
    /// `priority` is written as is, so the caller checks it first.
    pub(crate) fn new_file(
        priority: &str,
        title: &str,
        body: Option<&str>,
        edit: &DocumentEdit,
    ) -> Result<String> {
        let body_section = match body {
            Some(b) if !b.is_empty() => format!("\n{b}\n"),
            _ => "\n".to_string(),
        };
        let heading = heading_line(title);
        let skeleton = format!(
            "---\ntype: {ISSUE_TYPE}\nschema_version: 1\nstatus: open\npriority: {priority}\narea:\nlabels: []\n---\n\n{heading}\n{body_section}"
        );
        IssueDocument::parse(&skeleton)?.edit(edit)
    }
}

/// The changes to make to an issue file in one [`IssueDocument::edit`].
#[derive(Debug, Default, Clone)]
pub(crate) struct DocumentEdit {
    fields: Vec<FieldEdit>,
    title: Option<String>,
    body: Option<String>,
    append: Option<String>,
}

impl DocumentEdit {
    /// Set a frontmatter key (see [`FieldEdit::Set`]).
    pub(crate) fn set(&mut self, key: &'static str, value: impl Into<String>) -> &mut Self {
        self.fields.push(FieldEdit::Set(key, value.into()));
        self
    }

    /// Remove a frontmatter key (see [`FieldEdit::Remove`]).
    pub(crate) fn remove(&mut self, key: &'static str) -> &mut Self {
        self.fields.push(FieldEdit::Remove(key));
        self
    }

    /// Set the labels (see [`FieldEdit::Labels`]).
    pub(crate) fn labels(&mut self, labels: Vec<String>) -> &mut Self {
        self.fields.push(FieldEdit::Labels(labels));
        self
    }

    /// Set the status and record when it changed (see [`FieldEdit::Status`]).
    pub(crate) fn status(&mut self, status: Status, now: impl Into<String>) -> &mut Self {
        self.fields.push(FieldEdit::Status {
            status,
            now: now.into(),
        });
        self
    }

    /// Add `type: Issue` as the first key (see [`FieldEdit::InsertType`]).
    pub(crate) fn insert_type(&mut self) -> &mut Self {
        self.fields.push(FieldEdit::InsertType);
        self
    }

    /// Replace the title heading of the body with a `# ` heading for
    /// `title`, or put the heading before the body when it has none.
    pub(crate) fn title(&mut self, title: impl Into<String>) -> &mut Self {
        self.title = Some(title.into());
        self
    }

    /// Replace the body. The new body is written as given, followed by a
    /// newline. It replaces the body that a [`DocumentEdit::title`] in the
    /// same edit wrote, title included.
    pub(crate) fn body(&mut self, body: impl Into<String>) -> &mut Self {
        self.body = Some(body.into());
        self
    }

    /// Append text to the end of the file, after one blank line (see
    /// [`append`]).
    pub(crate) fn append(&mut self, text: impl Into<String>) -> &mut Self {
        self.append = Some(text.into());
        self
    }
}

/// Replace the lines of the title heading of `body` (see [`title_heading`])
/// with the heading line for `title` (see [`heading_line`]), keeping the line
/// break after them.
///
/// If no heading exists, prepends the heading line and a blank line to the
/// body.
fn replace_or_prepend_heading(body: &str, title: &str) -> String {
    let heading = heading_line(title);
    let Some(h) = title_heading(body) else {
        return format!("{heading}\n\n{body}");
    };
    let line_break = &body[h.lines.clone()][h.source(body).len()..];
    format!(
        "{}{heading}{line_break}{}",
        &body[..h.lines.start],
        &body[h.lines.end..]
    )
}

/// Appends `text` to the end of `content`, after one blank line.
///
/// Leading and trailing newlines of `text` and trailing newlines of `content`
/// are dropped, so repeated appends stay one blank line apart. Everything
/// before the end of `content` is kept byte for byte.
fn append(content: &str, text: &str) -> String {
    format!(
        "{}\n\n{}\n",
        content.trim_end_matches('\n'),
        text.trim_matches('\n')
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn split(content: &str) -> Option<(&str, &str)> {
        IssueDocument::parse(content)
            .ok()
            .map(|d| (d.frontmatter(), d.body()))
    }

    #[test]
    fn parse_closes_only_at_a_line_that_is_exactly_three_dashes() {
        assert_eq!(split("---\na: 1\n---\n\n# T\n"), Some(("a: 1", "\n# T\n")));
        assert_eq!(split("---\na: 1\n---"), Some(("a: 1", "")));
        assert_eq!(split("---\n---\n\n# T\n"), Some(("", "\n# T\n")));
        assert_eq!(split("---\n---"), Some(("", "")));
        assert_eq!(split("---\n---\n"), Some(("", "")));
        assert_eq!(
            split("---\n---\nstatus: open\n---\n\n# T\n"),
            Some(("", "status: open\n---\n\n# T\n"))
        );
        for content in [
            "---\na: 1\n----\n\n# T\n",
            "---\na: 1\n--- x\n\n# T\n",
            "---\na: 1\n--- \n\n# T\n",
            "---\na: 1\n----",
        ] {
            assert_eq!(split(content), None, "{content:?}");
        }
        assert_eq!(
            split("---\na: |\n  ----\n---\n# T\n"),
            Some(("a: |\n  ----", "# T\n"))
        );
    }

    #[test]
    fn parse_at_names_why_there_is_no_frontmatter() {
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
            let err = IssueDocument::parse_at(path, content).unwrap_err();
            assert_eq!(err.to_string(), message);
        }
        let doc = IssueDocument::parse_at(path, "---\na: 1\n---\n# T\n").unwrap();
        assert_eq!((doc.frontmatter(), doc.body()), ("a: 1", "# T\n"));
    }

    #[test]
    fn an_empty_edit_returns_the_text_unchanged() {
        let content = "---\na: 1\n---\nbody without a heading";
        let doc = IssueDocument::parse(content).unwrap();
        assert_eq!(doc.edit(&DocumentEdit::default()).unwrap(), content);
    }

    #[test]
    fn a_title_or_body_edit_writes_one_blank_line_after_the_frontmatter() {
        let doc = IssueDocument::parse("---\na: 1\n---\n\n\n# Old\n\ntext\n").unwrap();
        assert_eq!(
            doc.edit(DocumentEdit::default().title("New")).unwrap(),
            "---\na: 1\n---\n\n# New\n\ntext\n"
        );
        assert_eq!(
            doc.edit(DocumentEdit::default().body("# B\n\nnew"))
                .unwrap(),
            "---\na: 1\n---\n\n# B\n\nnew\n"
        );
    }

    #[test]
    fn a_body_edit_replaces_a_title_edit_made_with_it() {
        let doc = IssueDocument::parse("---\na: 1\n---\n\n# Old\n").unwrap();
        assert_eq!(
            doc.edit(DocumentEdit::default().title("New").body("# B"))
                .unwrap(),
            "---\na: 1\n---\n\n# B\n"
        );
    }

    #[test]
    fn edits_to_the_frontmatter_and_the_body_are_made_together() {
        let doc = IssueDocument::parse("---\nstatus: open\n---\n\n# Old\n").unwrap();
        let mut edit = DocumentEdit::default();
        edit.set("milestone", "v1").title("New").append("\nmore\n");
        assert_eq!(
            doc.edit(&edit).unwrap(),
            "---\nstatus: open\nmilestone: v1\n---\n\n# New\n\nmore\n"
        );
    }

    #[test]
    fn append_to_body_adds_text_after_one_blank_line() {
        assert_eq!(
            append("---\na: 1\n---\n\n# T\n\nbody\n", "more"),
            "---\na: 1\n---\n\n# T\n\nbody\n\nmore\n"
        );
    }

    #[test]
    fn append_to_body_after_a_frontmatter_with_no_body() {
        assert_eq!(
            append("---\na: 1\n---\n", "more"),
            "---\na: 1\n---\n\nmore\n"
        );
    }

    #[test]
    fn append_to_body_drops_extra_newlines_around_the_join() {
        assert_eq!(
            append("---\na: 1\n---\n\nbody\n\n\n", "\n\nmore\n\n"),
            "---\na: 1\n---\n\nbody\n\nmore\n"
        );
    }

    #[test]
    fn append_to_body_keeps_inner_blank_lines_and_headings_of_the_text() {
        assert_eq!(
            append("---\na: 1\n---\n\nbody", "# Log\n\nline"),
            "---\na: 1\n---\n\nbody\n\n# Log\n\nline\n"
        );
    }

    #[test]
    fn new_file_writes_the_skeleton_and_applies_the_edit() {
        let mut edit = DocumentEdit::default();
        edit.set("area", "core").labels(vec!["bug".into()]);
        assert_eq!(
            IssueDocument::new_file("high", "T", Some("text"), &edit).unwrap(),
            "---\ntype: Issue\nschema_version: 1\nstatus: open\npriority: high\narea: core\nlabels: [bug]\n---\n\n# T\n\ntext\n"
        );
        assert_eq!(
            IssueDocument::new_file("low", "T", Some(""), &DocumentEdit::default()).unwrap(),
            "---\ntype: Issue\nschema_version: 1\nstatus: open\npriority: low\narea:\nlabels: []\n---\n\n# T\n\n"
        );
    }

    #[test]
    fn replace_or_prepend_heading_replaces_or_adds_the_title() {
        assert_eq!(
            replace_or_prepend_heading("# Old\n\nbody\n", "New"),
            "# New\n\nbody\n"
        );
        assert_eq!(
            replace_or_prepend_heading("no heading\n", "Title"),
            "# Title\n\nno heading\n"
        );
    }

    #[test]
    fn replace_or_prepend_heading_changes_only_the_heading_lines() {
        for (body, expected) in [
            ("a\r\n# Old\r\nb\r\n", "a\r\n# New\r\nb\r\n"),
            ("a\r# Old\rb\r", "a\r# New\rb\r"),
            ("a\n\n# Old", "a\n\n# New"),
            ("Old\n===\n\nb\n", "# New\n\nb\n"),
            ("#\n\n# Later\n", "# New\n\n# Later\n"),
        ] {
            assert_eq!(
                replace_or_prepend_heading(body, "New"),
                expected,
                "{body:?}"
            );
        }
        assert_eq!(replace_or_prepend_heading("# Old\n", "C #"), "# C # #\n");
    }

    #[test]
    fn replace_or_prepend_heading_skips_code_blocks() {
        assert_eq!(
            replace_or_prepend_heading("```\n# c\n```\n\n# Old\n", "New"),
            "```\n# c\n```\n\n# New\n"
        );
        assert_eq!(
            replace_or_prepend_heading("```\n# c\n```\n", "T"),
            "# T\n\n```\n# c\n```\n"
        );
    }
}
