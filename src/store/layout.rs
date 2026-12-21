//! How issue files are named and where they belong in the issues directory.

use std::path::{Path, PathBuf};

use anyhow::Result;

use crate::domain::issue::Status;

/// Maximum byte length of a slug produced by [`make_slug`] (see issue #214).
const SLUG_MAX_BYTES: usize = 80;

/// Generate a kebab-case slug from a title (max 80 bytes, see issue #214).
///
/// Unicode alphanumeric characters are preserved, so Japanese and other
/// non-ASCII titles produce meaningful slugs. The limit is measured in bytes
/// rather than characters, since a UTF-8 byte roughly tracks how much
/// information a character carries regardless of script (e.g. a Japanese
/// character is ~3 bytes against 1 for ASCII). If the cut lands in the
/// middle of a multi-byte character, it is rounded down to the previous
/// character boundary so the slug is never more than `SLUG_MAX_BYTES` and is
/// always valid UTF-8.
pub fn make_slug(title: &str) -> String {
    let lower = title.to_lowercase();
    let slug = replace_non_alnum_runs(&lower);
    let slug = slug.trim_matches('-');

    let mut cut = slug.len().min(SLUG_MAX_BYTES);
    while cut > 0 && !slug.is_char_boundary(cut) {
        cut -= 1;
    }
    let slug = &slug[..cut];

    let slug = slug.trim_end_matches('-');
    if slug.is_empty() {
        "issue".to_string()
    } else {
        slug.to_string()
    }
}

/// Reject an `area` value that would collide with a reserved status
/// directory name once nested under `group_by`.
///
/// An area whose slug merely *looks* like an issue ID (`2024 Q1` ->
/// `2024-q1`) is fine: an area directory is told from an issue directory by
/// shape — a direct child of the issues root holding status subdirectories —
/// not by name.
///
/// A no-op when `group_by` is empty or `area` is empty — the collision only
/// matters once the area is actually used as a directory segment.
pub fn validate_area_for_group_by(area: &str, group_by: &[String]) -> Result<()> {
    if group_by.is_empty() || area.is_empty() {
        return Ok(());
    }
    let slug = make_slug(area);
    if Status::all_values().iter().any(|s| s.to_string() == slug) {
        anyhow::bail!(
            "area '{area}' is not allowed: its slug '{slug}' collides with a reserved status directory name"
        );
    }
    Ok(())
}

/// Returns `true` if the issue is stored as `N-title/README.md`.
pub fn is_dir_based(path: &Path) -> bool {
    path.file_name().map(|n| n == "README.md").unwrap_or(false)
}

/// Returns the filesystem entry that represents this issue.
///
/// For directory-based issues (`N-title/README.md`) this is the parent
/// directory. For flat-file issues this is the file itself. Use this when
/// you need the path to rename or remove the issue as a whole.
pub fn issue_root(path: &Path) -> &Path {
    if is_dir_based(path) {
        path.parent().unwrap_or(path)
    } else {
        path
    }
}

/// Compute the canonical directory for an issue's status file, honoring the
/// `group_by` project config.
///
/// When `group_by` is non-empty and `area` is non-empty, the area is
/// slugified (via [`make_slug`]) and nested above the status directory:
/// `<issues_dir>/<area-slug>/<status>`. Otherwise (no `group_by`, or an
/// issue with no `area`), this is `<issues_dir>/<status>`, matching the
/// classic flat layout.
pub fn canonical_status_dir(
    issues_dir: &Path,
    group_by: &[String],
    area: &str,
    status: &str,
) -> PathBuf {
    // An area rejected by `validate_area_for_group_by` is treated like no area
    // at all, the same way an unparseable frontmatter is: renga must never
    // build the very directory layout its own `create` refuses to produce.
    // `validate` still reports the area itself as an error.
    if !group_by.is_empty()
        && !area.is_empty()
        && validate_area_for_group_by(area, group_by).is_ok()
    {
        issues_dir.join(make_slug(area)).join(status)
    } else {
        issues_dir.join(status)
    }
}

/// Extract the numeric ID string from an issue's filename or directory name.
pub(crate) fn extract_id(path: &Path) -> String {
    if is_dir_based(path) {
        return path
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .and_then(id_prefix)
            .map(str::to_string)
            .unwrap_or_default();
    }
    path.file_stem()
        .and_then(|s| s.to_str())
        .and_then(id_prefix)
        .map(str::to_string)
        .unwrap_or_default()
}

/// Whether `name` is the name of a flat issue file: `<ID>-<anything>.md`,
/// with the ID in ASCII digits (see [`issue_file_id`]).
pub(crate) fn is_issue_file_name(name: &str) -> bool {
    issue_file_id(name).is_some()
}

/// The ID in the file name `name` (`42` for `42-fix-bug.md`), or `None`
/// when `name` is not the name of a flat issue file. Leading zeros are kept
/// (`0042` for `0042-fix-bug.md`).
pub(crate) fn issue_file_id(name: &str) -> Option<&str> {
    let stem = name.strip_suffix(".md")?;
    id_prefix(stem)
}

/// The digits before the first `-` in `s` (`42` for `42-fix-bug`), or `None`
/// when `s` has no `-` or what precedes it is empty or not all ASCII digits.
pub(crate) fn id_prefix(s: &str) -> Option<&str> {
    let (id, _) = s.split_once('-')?;
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some(id)
}

fn replace_non_alnum_runs(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut last_was_separator = false;
    for ch in s.chars() {
        if ch.is_alphanumeric() {
            out.push(ch);
            last_was_separator = false;
        } else if !last_was_separator {
            out.push('-');
            last_was_separator = true;
        }
    }
    out
}

/// Returns the name of the directory that directly contains this issue.
///
/// This is the status directory (e.g. `"open"`, `"done"`) regardless of how
/// many directory levels sit above it (e.g. under a `group_by` area
/// nesting), since it is always the issue's immediate parent — `issue_root`
/// already collapses directory-based vs. flat-file issues to a single
/// filesystem entry.
pub(crate) fn status_dir_name(path: &Path) -> Option<String> {
    issue_root(path)
        .parent()?
        .file_name()?
        .to_str()
        .map(str::to_string)
}

/// The name an issue goes by when its body has no title: the file name
/// without `.md`, or the directory name for a directory-based issue. Like a
/// file name, the directory name loses whatever follows its last `.`.
pub(crate) fn file_stem_title(path: &Path) -> String {
    issue_root(path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or_default()
        .to_string()
}

/// The directory that the flat-file issue at `path` (`N-slug.md`) becomes
/// when converted to a directory-based issue (`N-slug/`), next to the file.
/// `None` when the path has no parent or no file name, or the file name is
/// not valid UTF-8.
pub(crate) fn dir_form_root(path: &Path) -> Option<PathBuf> {
    let stem = path.file_stem()?.to_str()?;
    Some(path.parent()?.join(stem))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn make_slug_converts_title() {
        assert_eq!(make_slug("Hello World"), "hello-world");
        assert_eq!(make_slug("  --  "), "issue");
    }

    #[test]
    fn make_slug_preserves_japanese() {
        assert_eq!(make_slug("Rust への書き直し"), "rust-への書き直し");
        assert_eq!(make_slug("日本語タイトル"), "日本語タイトル");
        assert_eq!(
            make_slug("ADR: 日本語タイトルの設計判断"),
            "adr-日本語タイトルの設計判断"
        );
        assert_eq!(
            make_slug("実装 (implementation) の話"),
            "実装-implementation-の話"
        );
        // 全角記号・中黒・全角スペースは区切り文字として扱われる
        assert_eq!(make_slug("foo・bar　baz"), "foo-bar-baz");
    }

    #[test]
    fn make_slug_truncates_ascii_at_80_bytes() {
        let long = "a".repeat(90);
        let slug = make_slug(&long);
        assert_eq!(slug.len(), 80);
        assert_eq!(slug, "a".repeat(80));
    }

    #[test]
    fn make_slug_truncates_japanese_by_byte_length_not_char_count() {
        // Each hiragana character is 3 bytes, so an 80-byte budget fits 26
        // full characters (78 bytes) — the 27th would need 3 more bytes and
        // is dropped whole rather than emitting a partial/invalid character.
        let long = "あ".repeat(40);
        let slug = make_slug(&long);
        assert_eq!(slug.len(), 78);
        assert_eq!(slug, "あ".repeat(26));
    }

    #[test]
    fn make_slug_rounds_down_when_cut_lands_mid_character() {
        // No separator between the 79 ASCII bytes and "あ", so the 80-byte
        // cutoff itself lands on the second byte of "あ"'s 3-byte encoding —
        // this exercises the is_char_boundary decrement directly, unlike a
        // dash-separated title where trim_end_matches('-') would do the work.
        let title = format!("{}あ", "a".repeat(79));
        let slug = make_slug(&title);
        assert_eq!(slug.len(), 79);
        assert_eq!(slug, "a".repeat(79));
    }

    #[test]
    fn make_slug_no_trailing_dash_after_truncation() {
        // 79 word bytes + the separator lands exactly on the 80-byte cutoff;
        // trimming must remove that trailing dash rather than leave it dangling.
        let title = format!("{} bb", "a".repeat(79));
        let slug = make_slug(&title);
        assert!(!slug.ends_with('-'), "slug must not end with dash: {slug}");
        assert_eq!(slug, "a".repeat(79));
    }

    #[test]
    fn issue_file_name_requires_integer_prefix_and_md_extension() {
        assert!(is_issue_file_name("1-task.md"));
        assert!(is_issue_file_name("00001-task.md"));
        assert!(!is_issue_file_name("task.md"));
        assert!(!is_issue_file_name("1-task.txt"));
        assert!(!is_issue_file_name("1task.md"));
    }

    #[test]
    fn status_dir_name_reads_immediate_parent_for_flat_file() {
        let dir = TempDir::new().unwrap();
        let open_dir = dir.path().join("open");
        std::fs::create_dir(&open_dir).unwrap();
        let path = open_dir.join("1-task.md");
        assert_eq!(status_dir_name(&path).as_deref(), Some("open"));
    }

    #[test]
    fn status_dir_name_reads_immediate_parent_for_dir_based_issue() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("done").join("1-task").join("README.md");
        assert_eq!(status_dir_name(&path).as_deref(), Some("done"));
    }

    #[test]
    fn status_dir_name_ignores_extra_nesting_above_status() {
        // Regression guard: even with directory levels above the status dir
        // (e.g. a future group_by area nesting), the immediate parent is
        // still read as the status directory name.
        let path = dir_path_buf(&["issues", "core", "done", "1-task.md"]);
        assert_eq!(status_dir_name(&path).as_deref(), Some("done"));

        let path = dir_path_buf(&["issues", "core", "done", "1-task", "README.md"]);
        assert_eq!(status_dir_name(&path).as_deref(), Some("done"));
    }

    fn dir_path_buf(components: &[&str]) -> PathBuf {
        components.iter().collect()
    }

    #[test]
    fn canonical_status_dir_flattens_slashes_in_area() {
        let issues_dir = Path::new("issues");
        let group_by = ["area".to_string()];
        assert_eq!(
            canonical_status_dir(issues_dir, &group_by, "Core/Backend", "open"),
            issues_dir.join("core-backend").join("open")
        );
    }

    #[test]
    fn canonical_status_dir_area_empty_falls_back_to_flat() {
        let issues_dir = Path::new("issues");
        let group_by = ["area".to_string()];
        assert_eq!(
            canonical_status_dir(issues_dir, &group_by, "", "open"),
            issues_dir.join("open")
        );
    }

    #[test]
    fn validate_area_for_group_by_allows_reserved_word_when_group_by_off() {
        assert!(validate_area_for_group_by("done", &[]).is_ok());
        assert!(validate_area_for_group_by("", &["area".to_string()]).is_ok());
    }

    #[test]
    fn validate_area_for_group_by_rejects_all_reserved_status_names() {
        let group_by = ["area".to_string()];
        for status in Status::all_values() {
            let name = status.to_string();
            assert!(
                validate_area_for_group_by(&name, &group_by).is_err(),
                "expected '{name}' to be rejected"
            );
        }
    }

    #[test]
    fn make_slug_lowercases_keeps_non_ascii_and_defaults_to_issue() {
        assert_eq!(make_slug("Hello World"), "hello-world");
        assert_eq!(make_slug("Rust への書き直し"), "rust-への書き直し");
        assert_eq!(make_slug(""), "issue");
    }

    #[test]
    fn validate_area_for_group_by_rejects_status_names_only_when_grouping() {
        assert!(validate_area_for_group_by("core", &["area".to_string()]).is_ok());
        assert!(validate_area_for_group_by("2024 Q1", &["area".to_string()]).is_ok());
        assert!(validate_area_for_group_by("done", &["area".to_string()]).is_err());
        assert!(validate_area_for_group_by("done", &[]).is_ok());
    }

    #[test]
    fn canonical_status_dir_nests_by_area_or_falls_back_to_flat() {
        use std::path::Path;

        let issues_dir = Path::new("issues");
        assert_eq!(
            canonical_status_dir(issues_dir, &[], "core", "open"),
            issues_dir.join("open")
        );
        assert_eq!(
            canonical_status_dir(issues_dir, &["area".to_string()], "core", "open"),
            issues_dir.join("core").join("open")
        );
        assert_eq!(
            canonical_status_dir(issues_dir, &["area".to_string()], "", "open"),
            issues_dir.join("open")
        );
        // An area colliding with a reserved status name falls back to flat.
        assert_eq!(
            canonical_status_dir(issues_dir, &["area".to_string()], "done", "open"),
            issues_dir.join("open")
        );
        // An area that merely looks like an issue ID is nested normally.
        assert_eq!(
            canonical_status_dir(issues_dir, &["area".to_string()], "2024 Q1", "open"),
            issues_dir.join("2024-q1").join("open")
        );
    }

    #[test]
    fn file_stem_title_names_a_flat_file_or_the_directory_of_a_dir_based_issue() {
        assert_eq!(
            file_stem_title(Path::new("issues/open/7-no-title.md")),
            "7-no-title"
        );
        assert_eq!(
            file_stem_title(Path::new("issues/open/8-with-files/README.md")),
            "8-with-files"
        );
    }
}
