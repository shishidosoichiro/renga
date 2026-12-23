//! Issues, their statuses and priorities, and parsing an issue from the text of its file.

use std::{
    fmt,
    path::{Path, PathBuf},
    str::FromStr,
};

use anyhow::{Context as _, Result};
use serde::{Deserialize, Serialize};

use crate::domain::{frontmatter::require_frontmatter, yaml::from_yaml};

/// Status of an issue.
///
/// `Unknown` is assigned when a Markdown file cannot be parsed as an issue
/// (e.g. frontmatter is absent). It is read-only: renga never writes it to a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    /// The issue is open and needs action.
    Open,
    /// The issue is blocked or deferred.
    Pending,
    /// The issue is actively being worked on.
    #[serde(rename = "in-progress")]
    InProgress,
    /// The issue is complete.
    Done,
    /// The status could not be determined (e.g. frontmatter is missing).
    #[serde(other)]
    Unknown,
}

impl Status {
    /// Returns all status values accepted by `list --status`.
    pub fn all_values() -> &'static [Status] {
        &[
            Status::Open,
            Status::Pending,
            Status::InProgress,
            Status::Done,
            Status::Unknown,
        ]
    }
}

impl fmt::Display for Status {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Status::Open => write!(f, "open"),
            Status::Pending => write!(f, "pending"),
            Status::InProgress => write!(f, "in-progress"),
            Status::Done => write!(f, "done"),
            Status::Unknown => write!(f, "unknown"),
        }
    }
}

impl FromStr for Status {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self> {
        match s {
            "open" => Ok(Status::Open),
            "pending" => Ok(Status::Pending),
            "in-progress" => Ok(Status::InProgress),
            "done" => Ok(Status::Done),
            "unknown" => Ok(Status::Unknown),
            other => Err(anyhow::anyhow!("unknown status: {other}")),
        }
    }
}

/// Priority of an issue.
///
/// `Unknown` is assigned when a file has no frontmatter or the `priority`
/// field is absent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Priority {
    /// High priority.
    High,
    /// Medium priority.
    Medium,
    /// Low priority.
    Low,
    /// Priority is not set (file has no frontmatter or missing field).
    Unknown,
}

impl fmt::Display for Priority {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Priority::High => write!(f, "high"),
            Priority::Medium => write!(f, "medium"),
            Priority::Low => write!(f, "low"),
            Priority::Unknown => write!(f, "-"),
        }
    }
}

impl FromStr for Priority {
    type Err = anyhow::Error;

    fn from_str(s: &str) -> Result<Self> {
        match s {
            "high" => Ok(Priority::High),
            "medium" => Ok(Priority::Medium),
            "low" => Ok(Priority::Low),
            "-" => Ok(Priority::Unknown),
            other => Err(anyhow::anyhow!("unknown priority: {other}")),
        }
    }
}

#[derive(Deserialize)]
struct FrontmatterRaw {
    schema_version: Option<u32>,
    status: Option<Status>,
    priority: Option<Priority>,
    area: Option<String>,
    #[serde(default)]
    labels: Vec<String>,
    milestone: Option<String>,
    assignee: Option<String>,
    created_at: Option<String>,
    started_at: Option<String>,
    closed_at: Option<String>,
}

/// A parsed issue file.
#[derive(Debug)]
pub struct Issue {
    /// Schema version declared in frontmatter (`schema_version` field).
    ///
    /// `None` means the field is absent (file predates the field). `Some(1)`
    /// is the current version. Files without this field are handled the same
    /// as version 1.
    pub schema_version: Option<u32>,
    /// Integer ID extracted from the filename prefix (e.g. `"42"`).
    ///
    /// The ID lives only in the filename — not in frontmatter or body.
    /// Legacy zero-padded filenames (e.g. `00042-foo.md`) are supported;
    /// their ID string preserves the original form from the filename.
    pub id: String,
    /// Absolute path to the issue file.
    pub path: PathBuf,
    /// Current status.
    pub status: Status,
    /// Priority.
    pub priority: Priority,
    /// Area category (e.g. `"core"`, `"cli"`).
    pub area: String,
    /// Labels attached to the issue.
    pub labels: Vec<String>,
    /// Milestone the issue belongs to (e.g. `"v1.0"`, `"2026-Q3"`). Optional.
    pub milestone: Option<String>,
    /// Assignee responsible for the issue (e.g. `"alice"`, `"app-implementer"`). Optional.
    pub assignee: Option<String>,
    /// When the issue was created (`created_at` field), as written in the
    /// file. renga writes RFC 3339 with the local UTC offset, to the second.
    ///
    /// `None` when the field is absent (the issue predates the field).
    pub created_at: Option<String>,
    /// When the issue was first moved to `in-progress` (`started_at` field),
    /// as written in the file.
    ///
    /// renga writes it on the first move to `in-progress` and keeps it on
    /// later moves. `None` when the field is absent.
    pub started_at: Option<String>,
    /// When the issue was last closed (`closed_at` field), as written in the
    /// file.
    ///
    /// renga writes it on every move to `done` and removes it on a move to
    /// any other status. `None` when the field is absent.
    pub closed_at: Option<String>,
    /// Title extracted from the first `# Heading` line in the body.
    ///
    /// The title lives only in the body — not in frontmatter.
    /// Falls back to the `fallback_title` that the caller of [`Issue::parse`]
    /// passes in when no heading is found.
    pub title: String,
    /// Raw file content, preserved for display and in-place updates.
    pub raw_content: String,
}

impl Issue {
    /// Parse an issue from the content of its file.
    ///
    /// The ID and the title to use when the body has no `# ` heading come
    /// from the file name, which only the store reads, so the caller passes
    /// them in. `path` is kept on the issue and named in error messages.
    pub(crate) fn parse(
        id: String,
        path: &Path,
        content: &str,
        fallback_title: &str,
    ) -> Result<Self> {
        let (fm_str, body) = require_frontmatter(path, content)?;
        let fm: FrontmatterRaw = from_yaml(fm_str)
            .with_context(|| format!("invalid frontmatter in {}", path.display()))?;

        Ok(Issue {
            schema_version: fm.schema_version,
            id,
            path: path.to_path_buf(),
            status: fm.status.unwrap_or(Status::Open),
            priority: fm.priority.unwrap_or(Priority::Medium),
            area: fm.area.unwrap_or_default(),
            labels: fm.labels,
            milestone: fm.milestone,
            assignee: fm.assignee,
            created_at: fm.created_at,
            started_at: fm.started_at,
            closed_at: fm.closed_at,
            title: title_or(body, fallback_title),
            raw_content: content.to_string(),
        })
    }
}

/// The `status` written in the frontmatter of `content`, or `None` when the
/// key is absent or its value is empty. `path` is named in error messages.
pub(crate) fn frontmatter_status(path: &Path, content: &str) -> Result<Option<Status>> {
    let (fm_str, _) = require_frontmatter(path, content)?;
    let fm: FrontmatterRaw =
        from_yaml(fm_str).with_context(|| format!("invalid frontmatter in {}", path.display()))?;
    Ok(fm.status)
}

/// The title from the body's first `# ` heading (see [`first_heading`]), or
/// `fallback` when the body has none.
pub(crate) fn title_or(body: &str, fallback: &str) -> String {
    let t = extract_title(body);
    if t.is_empty() {
        fallback.to_string()
    } else {
        t
    }
}

/// Replace the first `# Heading` line in `body` (see [`first_heading`]) with
/// `# {title}`.
///
/// If no heading exists, prepends `# {title}\n\n` to the body.
pub fn replace_or_prepend_heading(body: &str, title: &str) -> String {
    let heading = format!("# {title}");
    let Some(index) = heading_index(body) else {
        return format!("{heading}\n\n{body}");
    };
    let mut out = String::with_capacity(body.len() + heading.len());
    for (i, line) in body.lines().enumerate() {
        out.push_str(if i == index { &heading } else { line });
        out.push('\n');
    }
    out
}

/// The first `# ` heading line of `body`, skipping fenced code blocks.
///
/// This is the line renga reads the title from. A `# ` line inside a code
/// block, such as a shell comment, is not a heading.
pub(crate) fn first_heading(body: &str) -> Option<&str> {
    body.lines().nth(heading_index(body)?)
}

/// The index in `body.lines()` of the first `# ` heading line outside fenced
/// code blocks.
///
/// Fences follow CommonMark: a line indented by at most three spaces that
/// starts with at least three backticks or tildes opens a block, and a line of
/// at least as many of the same character, also indented by at most three
/// spaces and with nothing after them but spaces and tabs, closes it. An
/// opening backtick fence must not have a backtick in its info string. A block
/// that is never closed runs to the end of the body.
///
/// Containers such as lists and block quotes are not tracked, so a fence inside
/// one is treated as if it stood at the top level.
fn heading_index(body: &str) -> Option<usize> {
    let mut fence: Option<(char, usize)> = None;
    for (i, line) in body.lines().enumerate() {
        let run = fence_run(line);
        match fence {
            Some((c, len)) => {
                if let Some((rc, rlen, rest)) = run {
                    if rc == c && rlen >= len && rest.trim_matches([' ', '\t']).is_empty() {
                        fence = None;
                    }
                }
            }
            None => {
                if let Some((rc, rlen, rest)) = run {
                    if rc == '~' || !rest.contains('`') {
                        fence = Some((rc, rlen));
                        continue;
                    }
                }
                if line.starts_with("# ") {
                    return Some(i);
                }
            }
        }
    }
    None
}

/// The fence character, the length of its run, and the rest of the line, if
/// `line` starts with a fence of three or more backticks or tildes.
fn fence_run(line: &str) -> Option<(char, usize, &str)> {
    let trimmed = line.trim_start_matches(' ');
    if line.len() - trimmed.len() > 3 {
        return None;
    }
    let c = trimmed.chars().next().filter(|c| *c == '`' || *c == '~')?;
    let rest = trimmed.trim_start_matches(c);
    let len = trimmed.len() - rest.len();
    (len >= 3).then_some((c, len, rest))
}

fn extract_title(body: &str) -> String {
    // Strip legacy "NNN: " numeric prefix if present
    first_heading(body)
        .and_then(|line| line.strip_prefix("# "))
        .map(|rest| strip_linenum_prefix(rest.trim()).to_string())
        .unwrap_or_default()
}

fn strip_linenum_prefix(s: &str) -> &str {
    let Some((prefix, rest)) = s.split_once(':') else {
        return s;
    };
    if prefix.is_empty() || !prefix.bytes().all(|b| b.is_ascii_digit()) {
        return s;
    }
    rest.trim_start()
}

#[cfg(test)]
mod tests {
    use super::*;

    const T1: &str = "2026-12-18T09:00:00+09:00";
    const T2: &str = "2026-12-19T10:30:00+09:00";

    #[test]
    fn first_heading_skips_hash_lines_inside_fenced_code_blocks() {
        let body = "Steps:\n\n```sh\n# install deps\n```\n\n# Real\n";
        assert_eq!(first_heading(body), Some("# Real"));
        assert_eq!(first_heading("~~~\n# a\n~~~\n# b\n"), Some("# b"));
        // A shorter run or a different character does not close the block.
        assert_eq!(first_heading("````\n```\n# a\n````\n# b\n"), Some("# b"));
        assert_eq!(first_heading("```\n~~~\n# a\n```\n# b\n"), Some("# b"));
        // A closing run with text after it does not close the block.
        assert_eq!(first_heading("```\n``` x\n# a\n```\n# b\n"), Some("# b"));
        // A longer closing run, or one followed by spaces, closes the block.
        assert_eq!(first_heading("```\n# a\n`````\n# b\n"), Some("# b"));
        assert_eq!(first_heading("```\n# a\n```   \n# b\n"), Some("# b"));
        // A closing run indented by four spaces does not close the block.
        assert_eq!(first_heading("```\n# a\n    ```\n# b\n"), None);
        // A block that is never closed runs to the end.
        assert_eq!(first_heading("```\n# a\n"), None);
        // Up to three spaces of indentation still make a fence; four do not.
        assert_eq!(first_heading("   ```\n# a\n   ```\n# b\n"), Some("# b"));
        assert_eq!(first_heading("    ```\n# a\n"), Some("# a"));
        // Two backticks, or a backtick in the info string, are not a fence.
        assert_eq!(first_heading("``\n# a\n"), Some("# a"));
        assert_eq!(first_heading("``` a`b\n# a\n"), Some("# a"));
        // A tilde fence may have backticks in its info string.
        assert_eq!(first_heading("~~~ a`b\n# a\n~~~\n# b\n"), Some("# b"));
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

    #[test]
    fn extract_title_strips_legacy_line_number_prefix() {
        assert_eq!(extract_title("# 123:   Old title\n"), "Old title");
        assert_eq!(extract_title("# 123 Old title\n"), "123 Old title");
    }

    #[test]
    fn parse_reads_the_status_change_times() {
        let content = format!(
            "---\nstatus: done\ncreated_at: {T1}\nstarted_at: {T1}\nclosed_at: {T2}\n---\n\n# T\n"
        );
        let issue = Issue::parse("1".to_string(), Path::new("1-t.md"), &content, "t").unwrap();
        assert_eq!(issue.created_at.as_deref(), Some(T1));
        assert_eq!(issue.started_at.as_deref(), Some(T1));
        assert_eq!(issue.closed_at.as_deref(), Some(T2));
    }

    #[test]
    fn status_round_trips_through_strings() {
        assert_eq!(Status::Open.to_string(), "open");
        assert_eq!("pending".parse::<Status>().unwrap(), Status::Pending);
        assert_eq!("in-progress".parse::<Status>().unwrap(), Status::InProgress);
        assert_eq!(Status::InProgress.to_string(), "in-progress");
        assert_eq!(Status::Unknown.to_string(), "unknown");
        assert_eq!("unknown".parse::<Status>().unwrap(), Status::Unknown);
    }

    #[test]
    fn status_all_values_includes_done_and_unknown() {
        assert!(Status::all_values().contains(&Status::Done));
        assert!(Status::all_values().contains(&Status::Unknown));
    }

    #[test]
    fn priority_round_trips_through_strings() {
        assert_eq!(Priority::High.to_string(), "high");
        assert_eq!("low".parse::<Priority>().unwrap(), Priority::Low);
        assert_eq!(Priority::Unknown.to_string(), "-");
        assert_eq!("-".parse::<Priority>().unwrap(), Priority::Unknown);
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
    fn title_or_prefers_the_first_heading_over_the_fallback() {
        assert_eq!(
            title_or("\n# Fix login\n\nbody\n", "1-fallback"),
            "Fix login"
        );
        assert_eq!(title_or("\nNo heading here\n", "1-fallback"), "1-fallback");
    }
}
