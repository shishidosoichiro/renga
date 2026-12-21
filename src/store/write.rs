//! Moving issue files and converting them between the flat and directory forms.

use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result};

use crate::store::layout::{is_dir_based, issue_root};

/// Move an issue to `dest_dir`, writing `content` first.
///
/// Handles both directory-based issues (the whole `N-title/` directory is
/// renamed atomically) and flat-file issues (content is written to a
/// temporary file inside `dest_dir` and renamed into place, so the issue is
/// never briefly missing from disk). If the issue is already located at
/// `dest_dir`, no rename occurs — only the content is (re)written in place.
///
/// Returns the path to the issue's primary file after the operation
/// (`README.md` for directory-based issues, the file itself otherwise).
pub fn relocate_issue(path: &Path, content: &str, dest_dir: &Path) -> Result<PathBuf> {
    std::fs::create_dir_all(dest_dir)?;
    let entry_name = issue_root(path)
        .file_name()
        .with_context(|| format!("invalid path: {}", path.display()))?;

    if is_dir_based(path) {
        let src_root = issue_root(path);
        let dst_root = dest_dir.join(entry_name);
        std::fs::write(path, content)?;
        if src_root != dst_root {
            std::fs::rename(src_root, &dst_root)?;
        }
        Ok(dst_root.join("README.md"))
    } else {
        let dest = dest_dir.join(entry_name);
        if dest == path {
            std::fs::write(&dest, content)?;
        } else {
            let tmp = dest.with_extension("tmp");
            std::fs::write(&tmp, content)?;
            if let Err(e) = std::fs::rename(&tmp, &dest) {
                let _ = std::fs::remove_file(&tmp);
                return Err(e.into());
            }
            std::fs::remove_file(path)?;
        }
        Ok(dest)
    }
}

/// Convert a flat-file issue (`N-title.md`) into a directory-based issue
/// (`N-title/README.md`), in place — the containing directory is unchanged.
///
/// This is the pure filesystem mechanics shared by `update --dir=true`
/// and `migrate`'s `defaults.dir` step. Callers own README regeneration and
/// any user-facing printing.
///
/// # Errors
///
/// Returns an error if `path` is already directory-based, or if a file or
/// directory already occupies the destination.
pub(crate) fn convert_flat_to_dir(path: &Path) -> Result<PathBuf> {
    if is_dir_based(path) {
        anyhow::bail!("issue is already a directory: {}", path.display());
    }
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .with_context(|| format!("invalid path: {}", path.display()))?;
    let parent = path
        .parent()
        .with_context(|| format!("invalid path: {}", path.display()))?;
    let dir = parent.join(stem);
    std::fs::create_dir(&dir).with_context(|| format!("failed to create {}", dir.display()))?;
    let readme = dir.join("README.md");
    std::fs::rename(path, &readme)
        .with_context(|| format!("failed to move {} to {}", path.display(), readme.display()))?;
    Ok(readme)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn relocate_issue_flat_file_moves_across_dirs() {
        let dir = TempDir::new().unwrap();
        let open_dir = dir.path().join("open");
        std::fs::create_dir(&open_dir).unwrap();
        let path = open_dir.join("1-task.md");
        std::fs::write(&path, "---\nstatus: open\n---\n\n# Task\n").unwrap();

        let done_dir = dir.path().join("done");
        let updated = "---\nstatus: done\n---\n\n# Task\n";
        let dest = relocate_issue(&path, updated, &done_dir).unwrap();

        assert_eq!(dest, done_dir.join("1-task.md"));
        assert!(!path.exists());
        assert_eq!(std::fs::read_to_string(&dest).unwrap(), updated);
    }

    #[test]
    fn relocate_issue_flat_file_same_dir_writes_in_place() {
        let dir = TempDir::new().unwrap();
        let open_dir = dir.path().join("open");
        std::fs::create_dir(&open_dir).unwrap();
        let path = open_dir.join("1-task.md");
        std::fs::write(&path, "---\nstatus: open\n---\n\n# Task\n").unwrap();

        let updated = "---\nstatus: open\npriority: high\n---\n\n# Task\n";
        let dest = relocate_issue(&path, updated, &open_dir).unwrap();

        assert_eq!(dest, path);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), updated);
        assert!(!open_dir.join("1-task.tmp").exists());
    }

    #[test]
    fn relocate_issue_dir_based_moves_whole_directory() {
        let dir = TempDir::new().unwrap();
        let open_dir = dir.path().join("open");
        let issue_dir = open_dir.join("1-task");
        std::fs::create_dir_all(&issue_dir).unwrap();
        let path = issue_dir.join("README.md");
        std::fs::write(&path, "---\nstatus: open\n---\n\n# Task\n").unwrap();
        std::fs::write(issue_dir.join("notes.md"), "sibling file").unwrap();

        let done_dir = dir.path().join("done");
        let updated = "---\nstatus: done\n---\n\n# Task\n";
        let dest = relocate_issue(&path, updated, &done_dir).unwrap();

        assert_eq!(dest, done_dir.join("1-task").join("README.md"));
        assert!(!issue_dir.exists());
        assert_eq!(std::fs::read_to_string(&dest).unwrap(), updated);
        assert_eq!(
            std::fs::read_to_string(done_dir.join("1-task").join("notes.md")).unwrap(),
            "sibling file"
        );
    }

    #[test]
    fn relocate_issue_dir_based_same_dir_no_op_rename() {
        let dir = TempDir::new().unwrap();
        let open_dir = dir.path().join("open");
        let issue_dir = open_dir.join("1-task");
        std::fs::create_dir_all(&issue_dir).unwrap();
        let path = issue_dir.join("README.md");
        std::fs::write(&path, "---\nstatus: open\n---\n\n# Task\n").unwrap();
        std::fs::write(issue_dir.join("notes.md"), "sibling file").unwrap();

        let updated = "---\nstatus: open\npriority: high\n---\n\n# Task\n";
        let dest = relocate_issue(&path, updated, &open_dir).unwrap();

        assert_eq!(dest, path);
        assert!(issue_dir.exists());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), updated);
        assert_eq!(
            std::fs::read_to_string(issue_dir.join("notes.md")).unwrap(),
            "sibling file"
        );
    }

    #[test]
    fn convert_flat_to_dir_moves_file_into_directory() {
        let dir = TempDir::new().unwrap();
        let open_dir = dir.path().join("open");
        std::fs::create_dir(&open_dir).unwrap();
        let path = open_dir.join("1-task.md");
        std::fs::write(&path, "---\nstatus: open\n---\n\n# Task\n").unwrap();

        let readme = convert_flat_to_dir(&path).unwrap();

        assert_eq!(readme, open_dir.join("1-task").join("README.md"));
        assert!(!path.exists());
        assert_eq!(
            std::fs::read_to_string(&readme).unwrap(),
            "---\nstatus: open\n---\n\n# Task\n"
        );
    }

    #[test]
    fn convert_flat_to_dir_rejects_already_dir_based() {
        let dir = TempDir::new().unwrap();
        let issue_dir = dir.path().join("open").join("1-task");
        std::fs::create_dir_all(&issue_dir).unwrap();
        let readme = issue_dir.join("README.md");
        std::fs::write(&readme, "---\nstatus: open\n---\n\n# Task\n").unwrap();

        let err = convert_flat_to_dir(&readme).unwrap_err();
        assert!(err.to_string().contains("already a directory"), "{err}");
    }

    #[test]
    fn convert_flat_to_dir_errors_on_existing_destination() {
        let dir = TempDir::new().unwrap();
        let open_dir = dir.path().join("open");
        std::fs::create_dir(&open_dir).unwrap();
        let path = open_dir.join("1-task.md");
        std::fs::write(&path, "---\nstatus: open\n---\n\n# Task\n").unwrap();
        std::fs::create_dir(open_dir.join("1-task")).unwrap();

        assert!(convert_flat_to_dir(&path).is_err());
        assert!(path.exists());
    }
}
