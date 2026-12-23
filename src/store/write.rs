//! Creating, rewriting, and moving issue files, and converting them between
//! the flat and directory forms.

use std::{
    io::Write as _,
    path::{Path, PathBuf},
};

use anyhow::{Context as _, Result};

use crate::store::layout::{dir_form_root, is_dir_based, issue_root};

/// Create a new issue in `dir` from `content`, and return the path of its
/// primary file.
///
/// The issue is the file `<entry_name>.md`, or with `use_dir` the directory
/// `<entry_name>/` holding `README.md`. `dir` is created if missing. Fails
/// rather than overwrite anything already at that path.
pub(crate) fn create_issue(
    dir: &Path,
    entry_name: &str,
    use_dir: bool,
    content: &str,
) -> Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    let path = if use_dir {
        let issue_dir = dir.join(entry_name);
        std::fs::create_dir(&issue_dir)
            .with_context(|| format!("failed to create {}", issue_dir.display()))?;
        issue_dir.join("README.md")
    } else {
        dir.join(format!("{entry_name}.md"))
    };
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .with_context(|| format!("failed to create {}", path.display()))?
        .write_all(content.as_bytes())?;
    Ok(path)
}

/// Overwrite the issue file at `path` with `content`, in place.
///
/// The error does not name the path: add it with `with_context` where the
/// message needs it.
pub(crate) fn write_issue_file(path: &Path, content: &str) -> Result<()> {
    Ok(std::fs::write(path, content)?)
}

/// What a move that refuses to overwrite did.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Relocation {
    /// The issue moved; this is the path of its primary file now.
    Moved(PathBuf),
    /// Nothing moved, because this file or directory already occupies the
    /// destination.
    Taken(PathBuf),
}

/// The entry that the issue at `path` becomes in `dest_dir`, and whether
/// another file or directory of that name already occupies it. The issue's
/// own entry does not count.
fn destination_entry(path: &Path, dest_dir: &Path) -> Result<(PathBuf, bool)> {
    let src_root = issue_root(path);
    let entry_name = src_root
        .file_name()
        .with_context(|| format!("invalid path: {}", path.display()))?;
    let dest_entry = dest_dir.join(entry_name);
    let taken = dest_entry != src_root && dest_entry.exists();
    Ok((dest_entry, taken))
}

/// Whether `a` and `b` name the same file or directory.
///
/// Comparing the paths as strings is not enough: on a case-insensitive file
/// system, or through a symbolic link, two different strings can name one
/// file. Treating them as different would write the file and then remove it.
///
/// Only [`relocate_issue`] uses this, to never remove the file it has just
/// written. Whether an issue sits in the right directory is still decided by
/// comparing paths as strings, so `Core/` and `core/` count as different
/// places (they are, on a case-sensitive file system).
fn same_entry(a: &Path, b: &Path) -> Result<bool> {
    if a == b {
        return Ok(true);
    }
    match same_file::is_same_file(a, b) {
        Ok(same) => Ok(same),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e)
            .with_context(|| format!("failed to compare {} with {}", a.display(), b.display())),
    }
}

/// Like [`relocate_issue`], but leave everything as it is and return
/// [`Relocation::Taken`] when another file or directory of the same name is
/// already in `dest_dir`.
pub(crate) fn relocate_issue_unless_taken(
    path: &Path,
    content: &str,
    dest_dir: &Path,
) -> Result<Relocation> {
    let (dest_entry, taken) = destination_entry(path, dest_dir)?;
    if taken {
        return Ok(Relocation::Taken(dest_entry));
    }
    relocate_issue(path, content, dest_dir).map(Relocation::Moved)
}

/// Move the issue at `path` into `dest_dir` with a single rename, without
/// rewriting it, unless another file or directory of the same name is
/// already there. `dest_dir` must exist.
pub(crate) fn move_issue_unless_taken(path: &Path, dest_dir: &Path) -> Result<Relocation> {
    let (dest_root, taken) = destination_entry(path, dest_dir)?;
    if taken {
        return Ok(Relocation::Taken(dest_root));
    }
    std::fs::rename(issue_root(path), &dest_root)?;
    let primary = if is_dir_based(path) {
        dest_root.join("README.md")
    } else {
        dest_root
    };
    Ok(Relocation::Moved(primary))
}

/// Like [`convert_flat_to_dir`], but leave the file as it is and return
/// [`Relocation::Taken`] when something already occupies the directory it
/// would become.
pub(crate) fn convert_flat_to_dir_unless_taken(path: &Path) -> Result<Relocation> {
    let dir = dir_form_root(path).with_context(|| format!("invalid path: {}", path.display()))?;
    if dir.exists() {
        return Ok(Relocation::Taken(dir));
    }
    convert_flat_to_dir(path).map(Relocation::Moved)
}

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
        let in_place = same_entry(src_root, &dst_root)?;
        std::fs::write(path, content)?;
        if !in_place {
            std::fs::rename(src_root, &dst_root)?;
        }
        Ok(dst_root.join("README.md"))
    } else {
        let dest = dest_dir.join(entry_name);
        if same_entry(&dest, path)? {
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
    let dir = dir_form_root(path).with_context(|| format!("invalid path: {}", path.display()))?;
    std::fs::create_dir(&dir).with_context(|| format!("failed to create {}", dir.display()))?;
    let readme = dir.join("README.md");
    std::fs::rename(path, &readme)
        .with_context(|| format!("failed to move {} to {}", path.display(), readme.display()))?;
    Ok(readme)
}

/// Convert a directory-based issue (`N-title/README.md`) back into a flat
/// file (`N-title.md`) in the same directory, and return the file's path.
///
/// # Errors
///
/// Returns an error if the issue is already a flat file, or if its directory
/// holds anything besides `README.md`.
pub(crate) fn convert_dir_to_flat(path: &Path) -> Result<PathBuf> {
    if !is_dir_based(path) {
        anyhow::bail!("issue is already a flat file");
    }
    let issue_dir = issue_root(path);
    let entries: Vec<_> = std::fs::read_dir(issue_dir)
        .with_context(|| format!("failed to read {}", issue_dir.display()))?
        .collect::<std::io::Result<_>>()?;
    let only_readme =
        entries.len() == 1 && entries[0].file_name() == std::ffi::OsStr::new("README.md");
    if !only_readme {
        anyhow::bail!(
            "cannot collapse: {} contains files other than README.md",
            issue_dir.display()
        );
    }
    let dir_name = issue_dir
        .file_name()
        .and_then(|n| n.to_str())
        .with_context(|| format!("invalid path: {}", issue_dir.display()))?;
    let parent = issue_dir
        .parent()
        .with_context(|| format!("invalid path: {}", issue_dir.display()))?;
    let dest = parent.join(format!("{dir_name}.md"));
    std::fs::rename(path, &dest)
        .with_context(|| format!("failed to move {} to {}", path.display(), dest.display()))?;
    std::fs::remove_dir(issue_dir)
        .with_context(|| format!("failed to remove {}", issue_dir.display()))?;
    Ok(dest)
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

    #[test]
    fn create_issue_refuses_to_overwrite_an_existing_file() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("1-task.md");
        std::fs::write(&path, "old").unwrap();

        let err = create_issue(dir.path(), "1-task", false, "new").unwrap_err();

        assert!(err.to_string().starts_with("failed to create "), "{err}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "old");
    }

    /// `dest_dir` names the issue's own directory through a different path,
    /// as a case-insensitive file system does with `Core/` and `core/`.
    #[cfg(unix)]
    fn same_dir_by_another_path() -> (TempDir, PathBuf, PathBuf) {
        let dir = TempDir::new().unwrap();
        let real = dir.path().join("real");
        std::fs::create_dir(&real).unwrap();
        let alias = dir.path().join("alias");
        std::os::unix::fs::symlink(&real, &alias).unwrap();
        let path = real.join("1-task.md");
        std::fs::write(&path, "old").unwrap();
        (dir, path, alias)
    }

    #[cfg(unix)]
    #[test]
    fn relocate_issue_keeps_a_file_reached_by_another_path() {
        let (_dir, path, alias) = same_dir_by_another_path();
        let dest = relocate_issue(&path, "new", &alias).unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "new");
        assert_eq!(std::fs::read_to_string(&dest).unwrap(), "new");
        assert!(!alias.join("1-task.tmp").exists());
    }

    #[cfg(unix)]
    #[test]
    fn relocate_issue_unless_taken_leaves_a_file_reached_by_another_path_alone() {
        // The paths differ as strings, so this is not the issue's own place;
        // the caller reports it instead of rewriting or removing the file.
        let (_dir, path, alias) = same_dir_by_another_path();
        let result = relocate_issue_unless_taken(&path, "new", &alias).unwrap();
        assert!(matches!(result, Relocation::Taken(_)), "{result:?}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "old");
    }

    #[cfg(unix)]
    #[test]
    fn relocate_issue_fails_without_touching_the_source_when_it_cannot_compare() {
        use std::os::unix::fs::PermissionsExt;
        let dir = TempDir::new().unwrap();
        let (from, to) = (dir.path().join("open"), dir.path().join("done"));
        std::fs::create_dir(&from).unwrap();
        std::fs::create_dir(&to).unwrap();
        let path = from.join("1-task.md");
        std::fs::write(&path, "old").unwrap();
        // Another file of the same name that cannot be opened.
        let blocker = to.join("1-task.md");
        std::fs::write(&blocker, "other").unwrap();
        std::fs::set_permissions(&blocker, std::fs::Permissions::from_mode(0o000)).unwrap();

        let result = relocate_issue(&path, "new", &to);

        std::fs::set_permissions(&blocker, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert!(result.is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "old");
    }

    #[cfg(unix)]
    #[test]
    fn relocate_issue_keeps_a_dir_based_issue_reached_by_another_path() {
        let (_dir, path, alias) = same_dir_by_another_path();
        std::fs::remove_file(&path).unwrap();
        let root = path.with_extension("");
        std::fs::create_dir(&root).unwrap();
        let readme = root.join("README.md");
        std::fs::write(&readme, "old").unwrap();
        relocate_issue(&readme, "new", &alias).unwrap();
        assert_eq!(std::fs::read_to_string(&readme).unwrap(), "new");
    }

    #[test]
    fn relocate_issue_unless_taken_rewrites_an_issue_already_in_place() {
        // The issue's own entry in `dest_dir` does not count as taken.
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("1-task.md");
        std::fs::write(&path, "old").unwrap();

        let result = relocate_issue_unless_taken(&path, "new", dir.path()).unwrap();

        assert_eq!(result, Relocation::Moved(path.clone()));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "new");
    }

    #[test]
    fn relocate_issue_unless_taken_leaves_both_issues_alone_when_taken() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("1-task.md");
        std::fs::write(&path, "mine").unwrap();
        let done = dir.path().join("done");
        std::fs::create_dir(&done).unwrap();
        std::fs::write(done.join("1-task.md"), "theirs").unwrap();

        let result = relocate_issue_unless_taken(&path, "new", &done).unwrap();

        assert_eq!(result, Relocation::Taken(done.join("1-task.md")));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "mine");
        assert_eq!(
            std::fs::read_to_string(done.join("1-task.md")).unwrap(),
            "theirs"
        );
    }

    #[test]
    fn convert_dir_to_flat_rejects_a_flat_file() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("1-task.md");
        std::fs::write(&path, "x").unwrap();

        let err = convert_dir_to_flat(&path).unwrap_err();

        assert_eq!(err.to_string(), "issue is already a flat file");
        assert!(path.exists());
    }

    #[test]
    fn move_issue_unless_taken_renames_a_dir_based_issue_whole() {
        let dir = TempDir::new().unwrap();
        let issue_dir = dir.path().join("1-task");
        std::fs::create_dir(&issue_dir).unwrap();
        std::fs::write(issue_dir.join("README.md"), "x").unwrap();
        std::fs::write(issue_dir.join("notes.txt"), "y").unwrap();
        let open = dir.path().join("open");
        std::fs::create_dir(&open).unwrap();

        let result = move_issue_unless_taken(&issue_dir.join("README.md"), &open).unwrap();

        let moved = open.join("1-task");
        assert_eq!(result, Relocation::Moved(moved.join("README.md")));
        assert!(moved.join("notes.txt").exists());
        assert!(!issue_dir.exists());
    }
}
