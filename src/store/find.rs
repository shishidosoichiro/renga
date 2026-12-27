//! Finding, listing, numbering, and loading issue files.

use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result};
use walkdir::{DirEntry, WalkDir};

use crate::{
    domain::{
        document::IssueDocument,
        issue::{frontmatter_status, title_or, Issue, Priority, Status},
    },
    store::layout::{
        extract_id, file_stem_title, id_prefix, is_issue_file_name, issue_file_id, status_dir_name,
    },
};

/// Result of resolving an active issue by ID.
pub struct ActiveIssuePath {
    /// Path to the issue file.
    pub path: PathBuf,
    /// Warning to display when the issue was found through a recoverable
    /// status-directory mismatch.
    pub warning: Option<StatusDirectoryMismatch>,
}

/// A recoverable mismatch between frontmatter status and the status directory.
pub struct StatusDirectoryMismatch {
    /// Numeric issue ID requested by the user.
    pub id: String,
    /// Directory where the file is currently stored.
    pub actual_dir: String,
    /// Status declared by frontmatter.
    pub frontmatter_status: Status,
}

impl StatusDirectoryMismatch {
    /// The warning to show: what is wrong, then how to fix it.
    pub fn messages(&self) -> [String; 2] {
        [
            format!(
                "issue {} is stored in {}/ but frontmatter status is {}",
                self.id, self.actual_dir, self.frontmatter_status
            ),
            format!(
                "run `renga validate {} --auto-correct` to fix the directory layout",
                self.id
            ),
        ]
    }
}

/// Parse an issue from the content of the file at `path`, reading its ID and
/// fallback title from the file name.
pub(crate) fn parse_issue(path: &Path, content: &str) -> Result<Issue> {
    let doc = IssueDocument::parse_at(path, content)?;
    Issue::from_document(extract_id(path), path, &doc, &file_stem_title(path))
}

/// Read the issue file at `path` as text.
///
/// The error does not name the path: add it with `with_context` where the
/// message needs it.
pub(crate) fn read_issue_file(path: &Path) -> Result<String> {
    Ok(std::fs::read_to_string(path)?)
}

/// Issue files that sit directly in `issues_dir`, the layout from before
/// per-status directories, which `renga migrate` moves into them.
pub(crate) fn legacy_flat_issue_files(issues_dir: &Path) -> Vec<PathBuf> {
    WalkDir::new(issues_dir)
        .min_depth(1)
        .max_depth(1)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
        .filter(|e| is_issue_file_name(&e.file_name().to_string_lossy()))
        .map(|e| e.path().to_path_buf())
        .collect()
}

/// Read the file at `path` and parse it as an issue.
pub(crate) fn load_issue(path: &Path) -> Result<Issue> {
    let content = read_issue_file(path).with_context(|| format!("reading {}", path.display()))?;
    parse_issue(path, &content)
}

/// Search for an active issue by ID.
///
/// Normal `done/` issues are excluded. If the file is misplaced under `done/`
/// but its frontmatter status is active (`open`, `pending`, or `in-progress`),
/// it is returned with a warning so callers can keep the visible active issue
/// operable while guiding the user to repair the directory layout.
///
/// Fails when several files use the ID; see [`find_only_issue`].
pub fn find_active_issue(issues_dir: &Path, id: &str) -> Result<Option<ActiveIssuePath>> {
    let Some(path) = find_only_issue(issues_dir, id)? else {
        return Ok(None);
    };
    active_issue_at(path, id)
}

/// The issue at `path` as an active issue: as it is when it is not under
/// `done/`, with a warning when it is under `done/` but its frontmatter status
/// is active, and `None` otherwise.
fn active_issue_at(path: PathBuf, id: &str) -> Result<Option<ActiveIssuePath>> {
    let actual_dir = status_dir_name(&path);
    if actual_dir.as_deref() != Some("done") {
        return Ok(Some(ActiveIssuePath {
            path,
            warning: None,
        }));
    }

    let Some(frontmatter_status) = explicit_frontmatter_status(&path)? else {
        return Ok(None);
    };
    if !matches!(
        frontmatter_status,
        Status::Open | Status::Pending | Status::InProgress
    ) {
        return Ok(None);
    }

    Ok(Some(ActiveIssuePath {
        path,
        warning: Some(StatusDirectoryMismatch {
            id: id.to_string(),
            actual_dir: actual_dir.unwrap_or_else(|| "done".to_string()),
            frontmatter_status,
        }),
    }))
}

/// Search for an issue that `update`/`edit` may modify.
///
/// Extends [`find_active_issue`] by also matching a normal `done/` issue
/// (frontmatter `status: done`, correctly stored under `done/`). This lets
/// field edits (labels, assignee, milestone, body, title) remain possible on
/// closed issues without requiring `reopen` first, following GitHub/GitLab/Jira
/// convention. The status *transition* commands `done`, `pending`, and
/// `in-progress` must keep calling [`find_active_issue`] directly so they stay
/// restricted to active issues; `reopen` targets done issues and uses
/// [`find_only_issue`] instead.
///
/// The misplaced-file warning behavior of [`find_active_issue`] is preserved
/// unchanged; no warning is emitted for a normal done issue since its directory
/// and frontmatter status agree. Fails when several files use the ID.
pub fn find_editable_issue(issues_dir: &Path, id: &str) -> Result<Option<ActiveIssuePath>> {
    let Some(path) = find_only_issue(issues_dir, id)? else {
        return Ok(None);
    };
    if let Some(active) = active_issue_at(path.clone(), id)? {
        return Ok(Some(active));
    }
    let Some(frontmatter_status) = explicit_frontmatter_status(&path)? else {
        return Ok(None);
    };
    if frontmatter_status != Status::Done {
        return Ok(None);
    }
    Ok(Some(ActiveIssuePath {
        path,
        warning: None,
    }))
}

/// Whether `entry` is a directory-based issue's own directory.
///
/// Callers walking the issues tree must not descend into one: its contents
/// belong to the issue, so a file inside it named `N-slug.md` is an attachment,
/// not an issue of its own (see issue #241).
///
/// A `group_by` area directory can carry an ID prefix too — area `2024 Q1`
/// slugs to `2024-q1` — so the name alone cannot decide this. An area is
/// recognised by its shape instead: it sits directly under the issues root and
/// holds status subdirectories (`issues/<area>/<status>/`). Requiring both
/// keeps an issue that merely happens to hold an attachment folder named
/// `done/` from being read as an area.
///
/// Assumes `entry` comes from a walk rooted at the issues directory, so depth 1
/// means a direct child of it.
fn is_dir_based_issue(entry: &DirEntry) -> bool {
    if !entry.file_type().is_dir() {
        return false;
    }
    if id_prefix(&entry.file_name().to_string_lossy()).is_none() {
        return false;
    }
    !is_area_dir(entry)
}

/// Whether `entry` is a `group_by` area directory rather than an issue.
fn is_area_dir(entry: &DirEntry) -> bool {
    entry.depth() == 1
        && Status::all_values()
            .iter()
            .any(|status| entry.path().join(status.to_string()).is_dir())
}

/// An entry under the issues directory that could not be read, so the
/// issues inside it, if any, are unknown.
#[derive(Debug)]
pub(crate) struct UnreadableEntry {
    /// The directory or file that could not be read.
    pub(crate) path: PathBuf,
    /// Why it could not be read.
    pub(crate) error: std::io::Error,
}

impl std::fmt::Display for UnreadableEntry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "cannot read {}: {}", self.path.display(), self.error)
    }
}

impl std::error::Error for UnreadableEntry {}

impl UnreadableEntry {
    /// The entry a walk of `issues_dir` failed on. walkdir names no path when
    /// listing a directory fails midway, so fall back to `issues_dir`.
    fn from_walk(e: walkdir::Error, issues_dir: &Path) -> Self {
        let path = e.path().unwrap_or(issues_dir).to_path_buf();
        // The bare I/O error, since `path` already says where. Only a
        // filesystem loop has none, and the walk does not follow links, so
        // that does not happen; walkdir's own description covers it anyway.
        let description = e.to_string();
        let error = e
            .into_io_error()
            .unwrap_or_else(|| std::io::Error::other(description));
        UnreadableEntry { path, error }
    }
}

/// What [`scan_issue_files`] found.
pub(crate) struct IssueFileScan {
    /// The primary file of every issue that could be reached.
    pub(crate) files: Vec<PathBuf>,
    /// The entries that could not be read; issues inside them are missing
    /// from `files`.
    pub(crate) unreadable: Vec<UnreadableEntry>,
}

/// Recursively collect the primary file path of every issue under `issues_dir`
/// (flat `N-slug.md` files and `N-slug/README.md` for directory-based issues),
/// regardless of nesting depth above the status directory, together with the
/// entries that could not be read.
pub(crate) fn scan_issue_files(issues_dir: &Path) -> IssueFileScan {
    let mut scan = IssueFileScan {
        files: Vec::new(),
        unreadable: Vec::new(),
    };
    for item in walk_issue_files(issues_dir) {
        match item {
            Ok(path) => scan.files.push(path),
            Err(entry) => scan.unreadable.push(entry),
        }
    }
    scan
}

/// The issue files of [`scan_issue_files`], skipping what cannot be read. A
/// caller that must not miss an issue uses [`scan_issue_files`] or
/// [`find_issue_files`] instead.
pub(crate) fn collect_issue_files(issues_dir: &Path) -> Vec<PathBuf> {
    scan_issue_files(issues_dir).files
}

/// The walk behind [`scan_issue_files`] and [`find_issue_files`]: the
/// primary file of each issue, or an error for an entry that cannot be read,
/// so that each caller decides what to do with it.
fn walk_issue_files(issues_dir: &Path) -> impl Iterator<Item = Result<PathBuf, UnreadableEntry>> {
    // Sorted so that issues sharing an ID keep the same relative order on
    // every filesystem (callers sort by ID with a stable sort).
    let root = issues_dir.to_path_buf();
    let mut it = WalkDir::new(issues_dir)
        .min_depth(1)
        .sort_by_file_name()
        .into_iter();
    std::iter::from_fn(move || loop {
        let entry = match it.next()? {
            Ok(entry) => entry,
            Err(e) => return Some(Err(UnreadableEntry::from_walk(e, &root))),
        };
        if is_dir_based_issue(&entry) {
            it.skip_current_dir();
            let readme = entry.path().join("README.md");
            // `exists()` would read an unreadable directory as one without
            // a README.md, and so as no issue at all.
            match readme.try_exists() {
                Ok(true) => return Some(Ok(readme)),
                Ok(false) => continue,
                Err(error) => {
                    return Some(Err(UnreadableEntry {
                        path: entry.path().to_path_buf(),
                        error,
                    }))
                }
            }
        }
        if entry.file_type().is_file() && is_issue_file_name(&entry.file_name().to_string_lossy()) {
            return Some(Ok(entry.path().to_path_buf()));
        }
    })
}

/// Every issue file whose ID equals `id` (compared as integers, so `"42"` and
/// `"00042"` match the same files), in file-name order.
///
/// The ID is parsed as an integer; an ID that is not one is an error. A
/// directory that cannot be read is an error too, since a file with the ID
/// might be inside it.
pub(crate) fn find_issue_files(issues_dir: &Path, id: &str) -> Result<Vec<PathBuf>> {
    let num: u64 = id
        .parse()
        .with_context(|| format!("invalid issue ID: {id}"))?;
    let mut files = Vec::new();
    for path in walk_issue_files(issues_dir) {
        let path = path?;
        if extract_id(&path).parse::<u64>().ok() == Some(num) {
            files.push(path);
        }
    }
    Ok(files)
}

/// The one issue file whose ID equals `id`, or `None` when there is none.
///
/// Fails when several files use the ID: which of them the user means is not
/// decidable, so a command that acts on one issue refuses rather than pick one
/// by the order the files are found in. The message names the files relative
/// to `issues_dir` and points to `renga validate`, which reports them as
/// duplicates.
pub(crate) fn find_only_issue(issues_dir: &Path, id: &str) -> Result<Option<PathBuf>> {
    let mut paths = find_issue_files(issues_dir, id)?;
    if paths.len() > 1 {
        let listed: Vec<String> = paths
            .iter()
            .map(|p| {
                p.strip_prefix(issues_dir)
                    .unwrap_or(p)
                    .display()
                    .to_string()
            })
            .collect();
        anyhow::bail!(
            "ID {id} is used by {} files ({}); rename or remove all but one (`renga validate {id}` lists them)",
            paths.len(),
            listed.join(", ")
        );
    }
    Ok(paths.pop())
}

/// What [`all_issues`] found.
pub(crate) struct Listing {
    /// The issues that passed the filters, in ID order.
    pub(crate) issues: Vec<Issue>,
    /// One message for each issue file or directory that could not be read.
    /// Such a file gets an unknown status; its warning is kept even when the
    /// filters drop it from `issues`.
    pub(crate) warnings: Vec<String>,
}

/// Collect issues from `issues_dir` recursively, applying optional filters.
///
/// It does not fail. A file that cannot be read, or whose frontmatter cannot
/// be parsed, becomes an issue with an unknown status, which the filters may
/// then drop; an unreadable file also gets a message in
/// [`Listing::warnings`]. So does a directory that cannot be read, since the
/// issues inside it are missing from the listing.
///
/// `status_filter`:
/// - `None` — return all issues regardless of status
/// - `Some(statuses)` — return only issues whose status is in the slice
///
/// `label_filter` matches one label exactly. For several labels, prefixes, or
/// excluded labels, pass `None` and filter the result with [`LabelFilter`](crate::domain::label::LabelFilter).
pub fn all_issues(
    issues_dir: &Path,
    status_filter: Option<&[Status]>,
    area_filter: Option<&str>,
    label_filter: Option<&str>,
    milestone_filter: Option<&str>,
    assignee_filter: Option<&str>,
) -> Listing {
    let IssueFileScan {
        mut files,
        unreadable,
    } = scan_issue_files(issues_dir);

    files.sort_by_key(|p| extract_id(p).parse::<u64>().unwrap_or(0));

    let mut results = Vec::new();
    let mut warnings: Vec<String> = unreadable.iter().map(ToString::to_string).collect();
    for path in files {
        // A file that cannot be read still exists, so keep going rather than
        // aborting the whole listing: it falls through to the unknown-status
        // fallback below. Warn, because an unknown-status issue drops out of
        // the default `list` filter and would otherwise disappear without a
        // word. `renga validate` reports the I/O error in full.
        let content = match std::fs::read_to_string(&path) {
            Ok(content) => content,
            Err(e) => {
                warnings.push(format!("cannot read {}: {e}", path.display()));
                String::new()
            }
        };
        let issue = match parse_issue(&path, &content) {
            Ok(i) => i,
            Err(_) => {
                let title_src = IssueDocument::parse(&content)
                    .map(|d| d.body())
                    .unwrap_or(&content);
                Issue {
                    schema_version: None,
                    id: extract_id(&path),
                    path: path.clone(),
                    status: Status::Unknown,
                    priority: Priority::Unknown,
                    area: String::new(),
                    labels: vec![],
                    milestone: None,
                    assignee: None,
                    created_at: None,
                    started_at: None,
                    closed_at: None,
                    title: title_or(title_src, &file_stem_title(&path)),
                    raw_content: content,
                }
            }
        };

        if let Some(statuses) = status_filter {
            if !statuses.contains(&issue.status) {
                continue;
            }
        }
        if let Some(area) = area_filter {
            if issue.area != area {
                continue;
            }
        }
        if let Some(label) = label_filter {
            if !issue.labels.iter().any(|l| l == label) {
                continue;
            }
        }
        if let Some(milestone) = milestone_filter {
            if issue.milestone.as_deref() != Some(milestone) {
                continue;
            }
        }
        if let Some(assignee) = assignee_filter {
            if issue.assignee.as_deref() != Some(assignee) {
                continue;
            }
        }
        results.push(issue);
    }

    Listing {
        issues: results,
        warnings,
    }
}

/// Generate the next issue ID by scanning existing files.
///
/// Returns a plain integer string with no zero-padding (e.g. `"1"`, `"42"`).
/// Existing zero-padded filenames (e.g. `00042-foo.md`) are recognised and
/// their numeric value is included when computing the next ID.
pub fn next_id(issues_dir: &Path) -> Result<String> {
    let mut max: u64 = 0;

    // `min_depth(1)` keeps the issues directory's own name out of the scan —
    // `issues_dir: 2024-tickets` must not reserve ID 2024.
    let mut it = WalkDir::new(issues_dir).min_depth(1).into_iter();
    while let Some(entry) = it.next() {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();

        if entry.file_type().is_dir() {
            // A `group_by` area directory can carry an ID prefix (area
            // "2024 Q1" -> `2024-q1/`) without being an issue, so it must not
            // reserve an ID either.
            if !is_dir_based_issue(&entry) {
                continue;
            }
            if let Some(n) = id_prefix(&name).and_then(|id| id.parse::<u64>().ok()) {
                max = max.max(n);
            }
            // Count the directory itself, then stop: attachments inside it are
            // not issues and must not reserve IDs.
            it.skip_current_dir();
            continue;
        }

        if let Some(n) = issue_file_id(&name).and_then(|id| id.parse::<u64>().ok()) {
            max = max.max(n);
        }
    }

    Ok(format!("{}", max + 1))
}

fn explicit_frontmatter_status(path: &Path) -> Result<Option<Status>> {
    let content =
        std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    frontmatter_status(path, &content)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn parse_issue_extracts_all_fields() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("00001-test-issue.md");
        std::fs::write(
            &path,
            "---\nschema_version: 1\nstatus: open\npriority: high\narea: core\nlabels: []\n---\n\n# Test Issue\n",
        )
        .unwrap();
        let issue = load_issue(&path).unwrap();
        assert_eq!(issue.schema_version, Some(1));
        assert_eq!(issue.id, "00001");
        assert_eq!(issue.status, Status::Open);
        assert_eq!(issue.priority, Priority::High);
        assert_eq!(issue.area, "core");
        assert_eq!(issue.title, "Test Issue");
        assert!(issue.labels.is_empty());
    }

    #[test]
    fn parse_issue_schema_version_absent_gives_none() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("1-old.md");
        std::fs::write(
            &path,
            "---\nstatus: open\npriority: medium\narea: core\nlabels: []\n---\n\n# Old Issue\n",
        )
        .unwrap();
        let issue = load_issue(&path).unwrap();
        assert_eq!(issue.schema_version, None);
    }

    #[test]
    fn parse_issue_handles_4digit_id() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("0042-old.md");
        std::fs::write(
            &path,
            "---\nstatus: pending\npriority: low\narea: misc\nlabels: []\n---\n\n# Old\n",
        )
        .unwrap();
        let issue = load_issue(&path).unwrap();
        assert_eq!(issue.id, "0042");
        assert_eq!(issue.status, Status::Pending);
    }

    #[test]
    fn parse_issue_falls_back_to_stem_when_no_title() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("7-no-title.md");
        std::fs::write(
            &path,
            "---\nstatus: open\npriority: medium\narea: misc\nlabels: []\n---\n\nNo H1 heading here.\n",
        )
        .unwrap();
        let issue = load_issue(&path).unwrap();
        assert_eq!(issue.title, "7-no-title");
    }

    #[test]
    fn next_id_returns_one_when_empty() {
        let dir = TempDir::new().unwrap();
        assert_eq!(next_id(dir.path()).unwrap(), "1");
    }

    #[test]
    fn next_id_increments_from_existing() {
        let dir = TempDir::new().unwrap();
        std::fs::write(dir.path().join("3-foo.md"), "").unwrap();
        std::fs::write(dir.path().join("1-bar.md"), "").unwrap();
        assert_eq!(next_id(dir.path()).unwrap(), "4");
    }

    #[test]
    fn next_id_scans_done_subdir() {
        let dir = TempDir::new().unwrap();
        let done = dir.path().join("done");
        std::fs::create_dir(&done).unwrap();
        std::fs::write(done.join("10-old.md"), "").unwrap();
        assert_eq!(next_id(dir.path()).unwrap(), "11");
    }

    #[test]
    fn next_id_ignores_the_issues_directorys_own_name() {
        let dir = TempDir::new().unwrap();
        // `.renga.yml` may point `issues_dir` at a directory named like an
        // issue; that name is not an issue and must not reserve its number.
        let issues_dir = dir.path().join("2024-tickets");
        std::fs::create_dir(&issues_dir).unwrap();
        std::fs::write(issues_dir.join("3-foo.md"), "").unwrap();

        assert_eq!(next_id(&issues_dir).unwrap(), "4");
    }

    #[test]
    fn all_issues_lists_an_unreadable_file_as_unknown() {
        let dir = TempDir::new().unwrap();
        std::fs::write(
            dir.path().join("1-ok.md"),
            "---\nstatus: open\n---\n\n# Ok\n",
        )
        .unwrap();
        // A directory-based issue whose README.md is itself a directory: it is
        // collected, but reading it fails. Stands in for any I/O failure — the
        // listing must survive it rather than aborting or dropping the issue.
        std::fs::create_dir_all(dir.path().join("2-broken").join("README.md")).unwrap();

        let listing = all_issues(dir.path(), None, None, None, None, None);

        let ids: Vec<&str> = listing.issues.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(ids, vec!["1", "2"]);
        assert_eq!(listing.issues[1].status, Status::Unknown);
        assert_eq!(listing.warnings.len(), 1);
        assert!(listing.warnings[0].starts_with("cannot read "));
    }

    #[test]
    fn next_id_handles_zero_padded_legacy_files() {
        let dir = TempDir::new().unwrap();
        std::fs::write(dir.path().join("00003-foo.md"), "").unwrap();
        std::fs::write(dir.path().join("5-bar.md"), "").unwrap();
        assert_eq!(next_id(dir.path()).unwrap(), "6");
    }

    /// Build `<dir>/open/1-task/` as a directory-based issue holding an
    /// attachment that looks like an issue file. See issue #241.
    fn dir_based_issue_with_attachment(dir: &TempDir) -> PathBuf {
        let issue_dir = dir.path().join("open").join("1-task");
        std::fs::create_dir_all(&issue_dir).unwrap();
        std::fs::write(
            issue_dir.join("README.md"),
            "---\nstatus: open\n---\n\n# Task\n",
        )
        .unwrap();
        std::fs::write(
            issue_dir.join("9-design.md"),
            "---\nstatus: open\n---\n\n# Attached design note\n",
        )
        .unwrap();
        issue_dir
    }

    #[test]
    fn collect_issue_files_ignores_files_inside_dir_based_issue() {
        let dir = TempDir::new().unwrap();
        let issue_dir = dir_based_issue_with_attachment(&dir);

        let files = collect_issue_files(dir.path());

        assert_eq!(files, vec![issue_dir.join("README.md")]);
    }

    #[test]
    fn next_id_ignores_files_inside_dir_based_issue() {
        let dir = TempDir::new().unwrap();
        dir_based_issue_with_attachment(&dir);

        // The directory itself still counts (ID 1); the 9-design.md attachment
        // inside it must not reserve ID 9.
        assert_eq!(next_id(dir.path()).unwrap(), "2");
    }

    #[test]
    fn find_only_issue_ignores_files_inside_dir_based_issue() {
        let dir = TempDir::new().unwrap();
        let issue_dir = dir_based_issue_with_attachment(&dir);

        assert_eq!(find_only_issue(dir.path(), "9").unwrap(), None);
        assert_eq!(
            find_only_issue(dir.path(), "1").unwrap(),
            Some(issue_dir.join("README.md"))
        );
    }

    #[test]
    fn find_only_issue_ignores_attachments_in_done_dir_based_issue() {
        let dir = TempDir::new().unwrap();
        let issue_dir = dir.path().join("done").join("1-task");
        std::fs::create_dir_all(&issue_dir).unwrap();
        std::fs::write(
            issue_dir.join("README.md"),
            "---\nstatus: done\n---\n\n# Task\n",
        )
        .unwrap();
        std::fs::write(
            issue_dir.join("9-design.md"),
            "---\nstatus: open\n---\n\n# Attached\n",
        )
        .unwrap();

        // The walk must not descend into the issue's directory and surface
        // the attachment as issue 9.
        assert_eq!(find_only_issue(dir.path(), "9").unwrap(), None);
    }

    /// Build `<dir>/2024-q1/open/1-task.md` — a `group_by` area directory whose
    /// slug carries an ID prefix (area "2024 Q1"). Returns the issue path.
    fn numeric_prefixed_area_dir(dir: &TempDir) -> PathBuf {
        let area_open = dir.path().join("2024-q1").join("open");
        std::fs::create_dir_all(&area_open).unwrap();
        let path = area_open.join("1-task.md");
        std::fs::write(&path, "---\nstatus: open\narea: 2024 Q1\n---\n\n# Task\n").unwrap();
        path
    }

    #[test]
    fn collect_issue_files_descends_into_numeric_prefixed_area_dir() {
        let dir = TempDir::new().unwrap();
        let issue = numeric_prefixed_area_dir(&dir);

        assert_eq!(collect_issue_files(dir.path()), vec![issue]);
    }

    #[test]
    fn collect_issue_files_descends_into_area_dir_holding_a_readme() {
        let dir = TempDir::new().unwrap();
        let issue = numeric_prefixed_area_dir(&dir);
        // An area may carry its own README. It must not turn the area into an
        // issue and hide everything filed under it.
        std::fs::write(dir.path().join("2024-q1").join("README.md"), "# Q1 notes\n").unwrap();

        assert_eq!(collect_issue_files(dir.path()), vec![issue]);
    }

    #[test]
    fn collect_issue_files_skips_inside_dir_based_issue_missing_its_readme() {
        let dir = TempDir::new().unwrap();
        let issue_dir = dir.path().join("open").join("1-task");
        std::fs::create_dir_all(&issue_dir).unwrap();
        // No README.md: the directory represents no issue, but its contents are
        // still the issue's, not issues of their own.
        std::fs::write(
            issue_dir.join("9-design.md"),
            "---\nstatus: open\n---\n\n# Attached\n",
        )
        .unwrap();

        assert!(collect_issue_files(dir.path()).is_empty());
    }

    #[test]
    fn all_issues_unknown_fallback_uses_body_for_title() {
        let dir = TempDir::new().unwrap();
        // Invalid YAML (not: a valid mapping) but with a frontmatter block and H1 in body.
        std::fs::write(
            dir.path().join("5-bad.md"),
            "---\nnot valid yaml: [\n---\n\n# My Title\n",
        )
        .unwrap();
        let issues = all_issues(dir.path(), None, None, None, None, None).issues;
        let issue = issues.iter().find(|i| i.id == "5").unwrap();
        assert_eq!(issue.status, Status::Unknown);
        assert_eq!(issue.title, "My Title");
    }

    #[test]
    fn all_issues_unknown_fallback_uses_stem_when_no_title() {
        let dir = TempDir::new().unwrap();
        std::fs::write(
            dir.path().join("6-no-title.md"),
            "---\nnot valid yaml: [\n---\n\nno h1 here\n",
        )
        .unwrap();
        let issues = all_issues(dir.path(), None, None, None, None, None).issues;
        let issue = issues.iter().find(|i| i.id == "6").unwrap();
        assert_eq!(issue.title, "6-no-title");
    }

    #[test]
    fn find_only_issue_locates_by_numeric_id() {
        let dir = TempDir::new().unwrap();
        std::fs::write(
            dir.path().join("00005-my-issue.md"),
            "---\nstatus: open\n---\n\n# My Issue\n",
        )
        .unwrap();
        let found = find_only_issue(dir.path(), "5").unwrap();
        assert!(found.is_some());
        assert!(found.unwrap().ends_with("00005-my-issue.md"));
    }

    #[test]
    fn find_editable_issue_matches_normal_done_issue() {
        let dir = TempDir::new().unwrap();
        let done = dir.path().join("done");
        std::fs::create_dir(&done).unwrap();
        std::fs::write(done.join("1-task.md"), "---\nstatus: done\n---\n\n# Task\n").unwrap();
        let found = find_editable_issue(dir.path(), "1").unwrap();
        assert!(found.is_some());
        assert!(found.unwrap().warning.is_none());
    }

    #[test]
    fn all_issues_label_filter_matches_one_label_exactly() {
        let dir = TempDir::new().unwrap();
        let open = dir.path().join("open");
        std::fs::create_dir_all(&open).unwrap();
        std::fs::write(
            open.join("1-a.md"),
            "---\nstatus: open\nlabels: [bug]\n---\n\n# A\n",
        )
        .unwrap();
        std::fs::write(
            open.join("2-b.md"),
            "---\nstatus: open\nlabels: [bug-report]\n---\n\n# B\n",
        )
        .unwrap();
        let issues = all_issues(dir.path(), None, None, Some("bug"), None, None).issues;
        assert_eq!(issues.len(), 1);
        assert_eq!(issues[0].id, "1");
    }

    #[test]
    fn find_only_issue_refuses_an_id_used_by_several_files() {
        let dir = TempDir::new().unwrap();
        for status in ["open", "done"] {
            let d = dir.path().join("core").join(status);
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("1-foo.md"), "---\nstatus: open\n---\n\n# Foo\n").unwrap();
        }
        assert_eq!(find_issue_files(dir.path(), "1").unwrap().len(), 2);
        let err = find_only_issue(dir.path(), "1").unwrap_err().to_string();
        assert!(err.contains("ID 1 is used by 2 files"), "{err}");
    }

    #[cfg(unix)]
    #[test]
    fn find_only_issue_fails_on_a_directory_it_cannot_read() {
        use std::os::unix::fs::PermissionsExt;
        let dir = TempDir::new().unwrap();
        let open = dir.path().join("open");
        std::fs::create_dir(&open).unwrap();
        std::fs::write(open.join("5-a.md"), "---\nstatus: open\n---\n\n# A\n").unwrap();
        let hidden = dir.path().join("done").join("x");
        std::fs::create_dir_all(&hidden).unwrap();
        std::fs::write(hidden.join("5-b.md"), "---\nstatus: done\n---\n\n# B\n").unwrap();
        std::fs::set_permissions(&hidden, std::fs::Permissions::from_mode(0o000)).unwrap();

        let found = find_only_issue(dir.path(), "5");
        let listed = collect_issue_files(dir.path());
        std::fs::set_permissions(&hidden, std::fs::Permissions::from_mode(0o755)).unwrap();

        // Run as a user other than root, who could read the directory anyway.
        let err = found.unwrap_err().to_string();
        assert!(err.contains("Permission denied"), "{err}");
        assert_eq!(listed, vec![open.join("5-a.md")]);
    }
}
