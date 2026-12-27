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
}

/// The line break a file uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Newline {
    /// `\n`
    Lf,
    /// `\r\n`
    Crlf,
}

impl Newline {
    fn as_str(self) -> &'static str {
        match self {
            Newline::Lf => "\n",
            Newline::Crlf => "\r\n",
        }
    }

    /// `text` with every line break, LF, CRLF, or CR alone, written as this
    /// one.
    fn apply(self, text: &str) -> String {
        let lf = text.replace("\r\n", "\n").replace('\r', "\n");
        match self {
            Newline::Lf => lf,
            Newline::Crlf => lf.replace('\n', "\r\n"),
        }
    }
}

/// The byte order mark that some editors put at the start of a file.
const BOM: &str = "\u{feff}";

/// The text of an issue file, split into its frontmatter and its body.
///
/// The text may start with a byte order mark. The frontmatter starts after a
/// `---` line at the very start of the text and ends at the next line that is
/// exactly `---`; the body is what follows. A line may end in LF or CRLF, and
/// the line break of the opening `---` line is the one renga writes when it
/// edits the file. A closing `---` at the end of the text with no line break
/// after it leaves the body empty. A `---` line right after the opening one
/// closes an empty frontmatter. A line that only starts with `---`, such as
/// `----` or `--- ` with a trailing space, does not close the frontmatter.
#[derive(Debug, Clone, Copy)]
pub(crate) struct IssueDocument<'a> {
    text: &'a str,
    /// Whether the text starts with a byte order mark.
    bom: bool,
    /// The line break of the opening `---` line.
    newline: Newline,
    /// The frontmatter, without the `---` lines and without the line break
    /// before the closing one.
    frontmatter: &'a str,
    /// The text from the closing `---` line to the end.
    closing: &'a str,
}

impl<'a> IssueDocument<'a> {
    /// Split `text` into its frontmatter and its body.
    pub(crate) fn parse(text: &'a str) -> Result<Self, DocumentError> {
        let (bom, rest) = match text.strip_prefix(BOM) {
            Some(rest) => (true, rest),
            None => (false, text),
        };
        let (newline, rest) = if let Some(rest) = rest.strip_prefix("---\n") {
            (Newline::Lf, rest)
        } else if let Some(rest) = rest.strip_prefix("---\r\n") {
            (Newline::Crlf, rest)
        } else {
            return Err(DocumentError::Missing);
        };

        // Look at each line in turn for the closing `---` line.
        let mut start = 0;
        loop {
            let end = rest[start..].find('\n').map(|i| start + i);
            let line = match end {
                Some(end) => rest[start..end]
                    .strip_suffix('\r')
                    .unwrap_or(&rest[start..end]),
                None => &rest[start..],
            };
            if line == "---" {
                let before = &rest[..start];
                let frontmatter = before
                    .strip_suffix('\n')
                    .map_or(before, |b| b.strip_suffix('\r').unwrap_or(b));
                return Ok(IssueDocument {
                    text,
                    bom,
                    newline,
                    frontmatter,
                    closing: &rest[start..],
                });
            }
            match end {
                Some(end) => start = end + 1,
                None => return Err(DocumentError::Unclosed),
            }
        }
    }

    /// Like [`IssueDocument::parse`], but the error names `path`.
    pub(crate) fn parse_at(path: &Path, text: &'a str) -> Result<Self> {
        Self::parse(text).map_err(|e| anyhow::anyhow!("{e} in {}", path.display()))
    }

    /// The whole text of the file.
    pub(crate) fn text(&self) -> &'a str {
        self.text
    }

    /// The frontmatter, without the `---` lines and without the line break
    /// before the closing one.
    pub(crate) fn frontmatter(&self) -> &'a str {
        self.frontmatter
    }

    /// The text after the closing `---` line.
    pub(crate) fn body(&self) -> &'a str {
        let after = &self.closing["---".len()..];
        after
            .strip_prefix("\r\n")
            .or_else(|| after.strip_prefix('\n'))
            .unwrap_or("")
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
    /// A byte order mark at the start is kept. The lines `edit` writes
    /// outside the frontmatter end with the line break of the opening `---`
    /// line, and so do the line breaks inside the title, body, and appended
    /// text that `edit` brings. Lines added to the frontmatter end the way
    /// yaml-edit finds the frontmatter's lines ending, which is the same line
    /// break unless the file mixes the two.
    ///
    /// Fails when the frontmatter must change but cannot be edited (see
    /// [`edit_yaml`]).
    pub(crate) fn edit(&self, edit: &DocumentEdit) -> Result<String> {
        let nl = self.newline.as_str();
        let new_frontmatter = if edit.fields.is_empty() {
            None
        } else {
            Some(edit_yaml(self.frontmatter, &edit.fields, nl)?)
        };

        let mut body = None;
        if let Some(title) = &edit.title {
            body = Some(replace_or_prepend_heading(
                self.body().trim_start_matches(['\r', '\n']),
                &self.newline.apply(title),
                nl,
            ));
        }
        if let Some(text) = &edit.body {
            body = Some(format!(
                "{}{nl}",
                trim_blank_lines(&self.newline.apply(text))
            ));
        }

        let bom = if self.bom { BOM } else { "" };
        let content = match (body, &new_frontmatter) {
            (Some(body), Some(fm)) => {
                // In a file that mixes line breaks, yaml-edit may end the
                // frontmatter with either one.
                let fm = fm
                    .strip_suffix('\n')
                    .map_or(fm.as_str(), |f| f.strip_suffix('\r').unwrap_or(f));
                format!("{bom}---{nl}{fm}{nl}---{nl}{nl}{body}")
            }
            (Some(body), None) => {
                format!("{bom}---{nl}{}{nl}---{nl}{nl}{body}", self.frontmatter)
            }
            (None, Some(fm)) => format!("{bom}---{nl}{fm}{}", self.closing),
            (None, None) => self.text.to_string(),
        };

        Ok(match &edit.append {
            Some(text) => append(&content, &self.newline.apply(text), nl),
            None => content,
        })
    }

    /// The text of a new issue file: `type`, `schema_version`, `status:
    /// open`, `priority`, an empty `area`, and empty `labels`, then the title
    /// and the body, with `edit` applied.
    ///
    /// The file is written with LF line breaks, and line breaks in `title`
    /// and `body` are written as LF too. The body is written without its
    /// leading and trailing blank lines (see [`trim_blank_lines`]); a blank
    /// body leaves the heading as the last line. `priority` is written as
    /// is, so the caller checks it first.
    pub(crate) fn new_file(
        priority: &str,
        title: &str,
        body: Option<&str>,
        edit: &DocumentEdit,
    ) -> Result<String> {
        let body = body.map(|b| Newline::Lf.apply(b)).unwrap_or_default();
        let body_section = match trim_blank_lines(&body) {
            "" => String::new(),
            b => format!("\n{b}\n"),
        };
        let heading = heading_line(&Newline::Lf.apply(title));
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

    /// Replace the body. The new body is written without its leading and
    /// trailing blank lines (see [`trim_blank_lines`]), followed by a line
    /// break. It replaces the body that a [`DocumentEdit::title`] in the same
    /// edit wrote, title included.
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
/// body, ending each with `nl`. An empty body becomes the heading line alone.
fn replace_or_prepend_heading(body: &str, title: &str, nl: &str) -> String {
    let heading = heading_line(title);
    let Some(h) = title_heading(body) else {
        if body.is_empty() {
            return format!("{heading}{nl}");
        }
        return format!("{heading}{nl}{nl}{body}");
    };
    let line_break = &body[h.lines.clone()][h.source(body).len()..];
    format!(
        "{}{heading}{line_break}{}",
        &body[..h.lines.start],
        &body[h.lines.end..]
    )
}

/// Appends `text` to the end of `content`, after one blank line, with each
/// line break written as `nl`.
///
/// The blank lines at the start and end of `text` (see [`trim_blank_lines`])
/// and the line breaks at the end of `content` are dropped, so repeated
/// appends stay one blank line apart.
/// Everything before the end of `content` is kept byte for byte.
fn append(content: &str, text: &str, nl: &str) -> String {
    format!(
        "{}{nl}{nl}{}{nl}",
        content.trim_end_matches(['\r', '\n']),
        trim_blank_lines(text)
    )
}

/// `text` without the blank lines at its start and end, and without the
/// line break at its end. A line that holds only spaces and tabs counts as
/// blank. The first line that is kept keeps its indentation, so a body that
/// starts with an indented code block stays one.
///
/// This is the one rule for text that renga writes into a body: the body of
/// `create`, `update --body`, and `update --append`.
pub(crate) fn trim_blank_lines(text: &str) -> &str {
    // As in CommonMark, only spaces and tabs make a line blank.
    let is_blank = |c: char| matches!(c, ' ' | '\t' | '\r' | '\n');
    let Some(first) = text.find(|c| !is_blank(c)) else {
        return "";
    };
    let start = text[..first].rfind(['\r', '\n']).map_or(0, |i| i + 1);
    let last = text.rfind(|c| !is_blank(c)).unwrap_or(first);
    let end = text[last..]
        .find(['\r', '\n'])
        .map_or(text.len(), |i| last + i);
    &text[start..end]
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
    fn parse_reads_crlf_line_breaks_and_a_byte_order_mark() {
        for (content, fm, body) in [
            ("---\r\na: 1\r\n---\r\n\r\n# T\r\n", "a: 1", "\r\n# T\r\n"),
            ("\u{feff}---\na: 1\n---\n# T\n", "a: 1", "# T\n"),
            ("---\r\na: 1\r\n---", "a: 1", ""),
            ("---\r\n---\r\n# T", "", "# T"),
            // A file may mix line breaks; any line that is `---` closes.
            ("---\na: 1\r\n---\r\nb", "a: 1", "b"),
        ] {
            assert_eq!(split(content), Some((fm, body)), "{content:?}");
        }
        assert_eq!(split("---\r\na: 1\r\n--- \r\n"), None);
        assert_eq!(split("x\u{feff}---\na: 1\n---\n"), None);
    }

    #[test]
    fn edits_keep_crlf_line_breaks_and_a_byte_order_mark() {
        let doc =
            IssueDocument::parse("\u{feff}---\r\nstatus: open\r\n---\r\n\r\n# Old\r\n").unwrap();
        let mut edit = DocumentEdit::default();
        edit.status(Status::Done, "t")
            .set("milestone", "v1")
            .title("New")
            .append("a\nb\r\n");
        assert_eq!(
            doc.edit(&edit).unwrap(),
            "\u{feff}---\r\nstatus: done\r\nclosed_at: t\r\nmilestone: v1\r\n---\r\n\r\n# New\r\n\r\na\r\nb\r\n"
        );
        assert_eq!(
            doc.edit(DocumentEdit::default().body("# B\n\ntext"))
                .unwrap(),
            "\u{feff}---\r\nstatus: open\r\n---\r\n\r\n# B\r\n\r\ntext\r\n"
        );
        assert_eq!(
            doc.edit(DocumentEdit::default().set("area", "core"))
                .unwrap(),
            "\u{feff}---\r\nstatus: open\r\narea: core\r\n---\r\n\r\n# Old\r\n"
        );
    }

    #[test]
    fn parse_reads_more_crlf_and_byte_order_mark_forms() {
        assert_eq!(split("---\r\n---"), Some(("", "")));
        assert_eq!(
            split("\u{feff}---\r\na: 1\r\n---\r\n# T\r\n"),
            Some(("a: 1", "# T\r\n"))
        );
        let err = IssueDocument::parse_at(Path::new("1-t.md"), "\u{feff}# T\n").unwrap_err();
        assert_eq!(err.to_string(), "no frontmatter in 1-t.md");
    }

    #[test]
    fn an_edit_of_a_file_that_mixes_line_breaks_adds_no_blank_line() {
        let doc = IssueDocument::parse("---\r\nstatus: open\nlabels: []\n---\n\n# T\n").unwrap();
        let mut edit = DocumentEdit::default();
        edit.set("assignee", "bob").title("New");
        let updated = doc.edit(&edit).unwrap();
        let fm = IssueDocument::parse(&updated).unwrap().frontmatter();
        assert!(
            fm.split('\n').all(|l| !l.trim_end_matches('\r').is_empty()),
            "{updated:?}"
        );
    }

    #[test]
    fn edits_write_crlf_text_into_an_lf_file_with_lf() {
        let doc = IssueDocument::parse("---\nstatus: open\n---\n\n# T\n").unwrap();
        assert_eq!(
            doc.edit(DocumentEdit::default().append("a\r\nb\rc"))
                .unwrap(),
            "---\nstatus: open\n---\n\n# T\n\na\nb\nc\n"
        );
    }

    #[test]
    fn append_to_body_adds_text_after_one_blank_line() {
        assert_eq!(
            append("---\na: 1\n---\n\n# T\n\nbody\n", "more", "\n"),
            "---\na: 1\n---\n\n# T\n\nbody\n\nmore\n"
        );
    }

    #[test]
    fn append_to_body_after_a_frontmatter_with_no_body() {
        assert_eq!(
            append("---\na: 1\n---\n", "more", "\n"),
            "---\na: 1\n---\n\nmore\n"
        );
    }

    #[test]
    fn append_to_body_drops_extra_newlines_around_the_join() {
        assert_eq!(
            append("---\na: 1\n---\n\nbody\n\n\n", "\n\nmore\n\n", "\n"),
            "---\na: 1\n---\n\nbody\n\nmore\n"
        );
    }

    #[test]
    fn append_drops_lines_of_spaces_and_tabs_around_the_text() {
        assert_eq!(
            append("---\na: 1\n---\n\nbody\n", " \t\n  more\n\t\n", "\n"),
            "---\na: 1\n---\n\nbody\n\n  more\n"
        );
    }

    #[test]
    fn append_to_body_keeps_inner_blank_lines_and_headings_of_the_text() {
        assert_eq!(
            append("---\na: 1\n---\n\nbody", "# Log\n\nline", "\n"),
            "---\na: 1\n---\n\nbody\n\n# Log\n\nline\n"
        );
    }

    #[test]
    fn trim_blank_lines_drops_blank_lines_and_keeps_indentation() {
        for (text, trimmed) in [
            ("", ""),
            (" \t\n\r\n", ""),
            ("\n\n  a\n b  \n \n", "  a\n b  "),
            ("\r\n    code\r\n\r\n", "    code"),
            ("x", "x"),
            ("a\n\n\nb", "a\n\n\nb"),
            // Other whitespace does not make a line blank.
            ("\u{3000}\nx\n\u{a0}", "\u{3000}\nx\n\u{a0}"),
        ] {
            assert_eq!(trim_blank_lines(text), trimmed, "{text:?}");
        }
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
            IssueDocument::new_file("low", "T", Some("x\r\ny\rz"), &DocumentEdit::default())
                .unwrap(),
            "---\ntype: Issue\nschema_version: 1\nstatus: open\npriority: low\narea:\nlabels: []\n---\n\n# T\n\nx\ny\nz\n"
        );
        assert_eq!(
            IssueDocument::new_file("low", "T", Some(" \n\n"), &DocumentEdit::default()).unwrap(),
            "---\ntype: Issue\nschema_version: 1\nstatus: open\npriority: low\narea:\nlabels: []\n---\n\n# T\n"
        );
    }

    #[test]
    fn replace_or_prepend_heading_replaces_or_adds_the_title() {
        assert_eq!(
            replace_or_prepend_heading("# Old\n\nbody\n", "New", "\n"),
            "# New\n\nbody\n"
        );
        assert_eq!(
            replace_or_prepend_heading("no heading\n", "Title", "\n"),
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
                replace_or_prepend_heading(body, "New", "\n"),
                expected,
                "{body:?}"
            );
        }
        assert_eq!(
            replace_or_prepend_heading("# Old\n", "C #", "\n"),
            "# C # #\n"
        );
    }

    #[test]
    fn replace_or_prepend_heading_skips_code_blocks() {
        assert_eq!(
            replace_or_prepend_heading("```\n# c\n```\n\n# Old\n", "New", "\n"),
            "```\n# c\n```\n\n# New\n"
        );
        assert_eq!(
            replace_or_prepend_heading("```\n# c\n```\n", "T", "\n"),
            "# T\n\n```\n# c\n```\n"
        );
    }
}
