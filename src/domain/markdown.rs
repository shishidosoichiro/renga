//! Finding the title heading in the Markdown body of an issue.

use std::ops::Range;

use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag};

/// Where the title heading is in a body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Heading {
    /// The lines the heading takes up, from the start of its first line to
    /// the end of its last line, including the line break after it when
    /// there is one. A setext heading takes up its text lines and the `===`
    /// line under them.
    pub(crate) lines: Range<usize>,
    /// The text of the heading as written, without the `#` marks or the `===`
    /// line. Empty for a heading with no text.
    pub(crate) text: Range<usize>,
}

impl Heading {
    /// The lines of the heading as written, without the line break after
    /// the last one.
    pub(crate) fn source<'a>(&self, body: &'a str) -> &'a str {
        let lines = &body[self.lines.clone()];
        let lines = lines.strip_suffix('\n').unwrap_or(lines);
        lines.strip_suffix('\r').unwrap_or(lines)
    }

    /// The title the heading gives: its text, with each line trimmed and the
    /// lines of a setext heading joined by a space. A line may end in LF,
    /// CRLF, or CR alone, as in CommonMark.
    pub(crate) fn title(&self, body: &str) -> String {
        body[self.text.clone()]
            .split(['\r', '\n'])
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    }
}

/// The line `# {title}`, written so that it reads back as `title`.
///
/// A title whose last word is made only of `#` marks, such as `C #`, would
/// lose that word as the closing marks of the heading, so ` #` is added after
/// it: `# C # #` reads back as `C #`.
pub(crate) fn heading_line(title: &str) -> String {
    let last_word = title.trim_end().rsplit([' ', '\t']).next().unwrap_or("");
    if !last_word.is_empty() && last_word.bytes().all(|b| b == b'#') {
        format!("# {title} #")
    } else {
        format!("# {title}")
    }
}

/// The first level-1 heading of `body` that is not inside another block.
///
/// Headings follow CommonMark, so both `# Title` (indented by up to three
/// spaces, with or without closing `#` marks) and a line underlined with
/// `===` are headings. A `#` line inside a code block, an HTML block such as
/// a comment, a block quote, or a list item is not the title.
pub(crate) fn title_heading(body: &str) -> Option<Heading> {
    let mut depth = 0usize;
    // The range of the heading once it starts, where its text starts, and
    // where the text seen so far ends.
    let mut heading: Option<(Range<usize>, usize, Option<usize>)> = None;
    for (event, range) in Parser::new_ext(body, Options::empty()).into_offset_iter() {
        if let Some((outer, text_start, text_end)) = heading.as_mut() {
            if depth == 1 && matches!(event, Event::End(_)) {
                // At the top level, only up to three spaces come before the
                // heading on its line. Looking back for them, rather than
                // for a line break, works whether lines end in LF, CRLF, or
                // CR.
                let line_start = body[..outer.start].trim_end_matches(' ').len();
                return Some(Heading {
                    lines: line_start..outer.end,
                    text: match text_end {
                        Some(end) => *text_start..*end,
                        None => outer.end..outer.end,
                    },
                });
            }
            // Text, code, emphasis and the like inside the heading.
            *text_end = Some(text_end.map_or(range.end, |end| end.max(range.end)));
        } else if depth == 0
            && matches!(
                event,
                Event::Start(Tag::Heading {
                    level: HeadingLevel::H1,
                    ..
                })
            )
        {
            // The text of a `#` heading starts after its one `#` and the
            // spaces after it, and that of a setext heading where the heading
            // starts. A setext heading may start with `#` too (`#foo` or
            // `#######` underlined with `===`), so a `#` counts only when a
            // space, a tab, a line break, or the end follows it. The events
            // inside the heading cannot tell where the text starts: an
            // escaped first character such as `\!` starts at the `!`.
            let text_start = match body[range.start..].strip_prefix('#') {
                Some(after) if after.is_empty() || after.starts_with([' ', '\t', '\r', '\n']) => {
                    body.len() - after.trim_start_matches([' ', '\t']).len()
                }
                _ => range.start,
            };
            heading = Some((range.clone(), text_start, None));
        }
        match event {
            Event::Start(_) => depth += 1,
            Event::End(_) => depth -= 1,
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn first(body: &str) -> Option<&str> {
        title_heading(body).map(|h| h.source(body))
    }

    fn title(body: &str) -> Option<String> {
        title_heading(body).map(|h| h.title(body))
    }

    #[test]
    fn hash_lines_inside_fenced_code_blocks_are_not_headings() {
        let body = "Steps:\n\n```sh\n# install deps\n```\n\n# Real\n";
        assert_eq!(first(body), Some("# Real"));
        assert_eq!(first("~~~\n# a\n~~~\n# b\n"), Some("# b"));
        // A shorter run or a different character does not close the block.
        assert_eq!(first("````\n```\n# a\n````\n# b\n"), Some("# b"));
        assert_eq!(first("```\n~~~\n# a\n```\n# b\n"), Some("# b"));
        // A closing run with text after it does not close the block.
        assert_eq!(first("```\n``` x\n# a\n```\n# b\n"), Some("# b"));
        // A longer closing run, or one followed by spaces, closes the block.
        assert_eq!(first("```\n# a\n`````\n# b\n"), Some("# b"));
        assert_eq!(first("```\n# a\n```   \n# b\n"), Some("# b"));
        // A closing run indented by four spaces does not close the block.
        assert_eq!(first("```\n# a\n    ```\n# b\n"), None);
        // A block that is never closed runs to the end.
        assert_eq!(first("```\n# a\n"), None);
        // Up to three spaces of indentation still make a fence; four do not.
        assert_eq!(first("   ```\n# a\n   ```\n# b\n"), Some("# b"));
        assert_eq!(first("    ```\n# a\n"), Some("# a"));
        // Two backticks, or a backtick in the info string, are not a fence.
        assert_eq!(first("``\n# a\n"), Some("# a"));
        assert_eq!(first("``` a`b\n# a\n"), Some("# a"));
        // A tilde fence may have backticks in its info string.
        assert_eq!(first("~~~ a`b\n# a\n~~~\n# b\n"), Some("# b"));
    }

    #[test]
    fn hash_lines_inside_html_blocks_quotes_and_lists_are_not_headings() {
        assert_eq!(first("<!--\n# a\n-->\n# b\n"), Some("# b"));
        assert_eq!(first("<details>\n# a\n\n# b\n"), Some("# b"));
        assert_eq!(first("> # a\n\n# b\n"), Some("# b"));
        assert_eq!(first("- # a\n\n# b\n"), Some("# b"));
        assert_eq!(first("## a\n# b\n"), Some("# b"));
        assert_eq!(first("#a\n"), None);
    }

    #[test]
    fn headings_follow_commonmark() {
        assert_eq!(first("   # Indented\n"), Some("   # Indented"));
        assert_eq!(title("   # Indented\n").as_deref(), Some("Indented"));
        assert_eq!(first("    # code\n"), None);
        assert_eq!(title("# Closed ##\n").as_deref(), Some("Closed"));
        assert_eq!(title("#\tTab\n").as_deref(), Some("Tab"));
        assert_eq!(title("Setext\n===\n").as_deref(), Some("Setext"));
        assert_eq!(first("Setext\n===\n\ntext\n"), Some("Setext\n==="));
        assert_eq!(title("Two\nlines\n===\n").as_deref(), Some("Two lines"));
        assert_eq!(first("Setext\n---\n"), None);
        // A setext heading may start with `#` marks that do not make a `#`
        // heading.
        assert_eq!(title("#foo\n===\n").as_deref(), Some("#foo"));
        assert_eq!(title("#5 crash\n===\n").as_deref(), Some("#5 crash"));
        assert_eq!(
            title("####### x\nfoo\n===\n").as_deref(),
            Some("####### x foo")
        );
        assert_eq!(title("#######\n===\n").as_deref(), Some("#######"));
        assert_eq!(title("####### \n===\n").as_deref(), Some("#######"));
    }

    #[test]
    fn the_title_is_the_text_as_written() {
        assert_eq!(
            title("# Fix *the* `parser`\n").as_deref(),
            Some("Fix *the* `parser`")
        );
        assert_eq!(title("# 404: page\n").as_deref(), Some("404: page"));
        assert_eq!(title("#\n").as_deref(), Some(""));
        assert_eq!(title("# \n").as_deref(), Some(""));
    }

    #[test]
    fn lines_may_end_in_cr_alone() {
        let body = "intro\r# T\rrest\r";
        let h = title_heading(body).unwrap();
        assert_eq!(&body[h.lines.clone()], "# T\r");
        assert_eq!(h.source(body), "# T");
        assert_eq!(title("Two\rlines\r===\r").as_deref(), Some("Two lines"));
        assert_eq!(
            title("Two\r\nlines\r\n===\r\n").as_deref(),
            Some("Two lines")
        );
    }

    #[test]
    fn heading_line_reads_back_as_the_title() {
        for (title, line) in [
            ("Plain", "# Plain"),
            ("C#", "# C#"),
            ("Support C #", "# Support C # #"),
            ("##", "# ## #"),
            ("a \\#", "# a \\#"),
            ("\\!", "# \\!"),
        ] {
            assert_eq!(heading_line(title), line);
            let body = format!("{line}\n");
            assert_eq!(
                title_heading(&body).map(|h| h.title(&body)).as_deref(),
                Some(title)
            );
        }
    }

    #[test]
    fn the_lines_include_the_line_break_after_the_heading() {
        let body = "intro\n\n  # T\r\nrest";
        let h = title_heading(body).unwrap();
        assert_eq!(&body[h.lines.clone()], "  # T\r\n");
        assert_eq!(h.source(body), "  # T");
        assert_eq!(title_heading("# T").unwrap().lines, 0..3);
    }
}
