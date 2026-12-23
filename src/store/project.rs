//! Project root discovery by walking up the filesystem.

use std::path::{Path, PathBuf};

use super::config::Config;

/// Walk up from the current directory to find the project root.
///
/// The root is the nearest directory that holds a `.renga.yml` file or an
/// `issues/` directory. Falls back to the current directory if nothing is
/// found upstream. Where the issues live is decided from the configuration
/// loaded from the root (see [`issues_dir`]).
pub fn find_project_root() -> PathBuf {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    find_project_root_from(&cwd)
}

fn find_project_root_from(start: &Path) -> PathBuf {
    start
        .ancestors()
        .find(|dir| dir.join(".renga.yml").exists() || dir.join("issues").is_dir())
        .unwrap_or(start)
        .to_path_buf()
}

/// The issues directory: `issues_dir` from `.renga.yml`, relative to
/// `project_root` unless it is absolute.
pub fn issues_dir(project_root: &Path, config: &Config) -> PathBuf {
    project_root.join(&config.issues_dir)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    #[test]
    fn finds_root_by_issues_dir() {
        let dir = TempDir::new().unwrap();
        fs::create_dir(dir.path().join("issues")).unwrap();
        // canonicalize to resolve macOS /var -> /private/var symlink
        let canonical = dir.path().canonicalize().unwrap();

        assert_eq!(find_project_root_from(&canonical), canonical);
    }

    #[test]
    fn finds_root_by_renga_yml() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join(".renga.yml"), "issues_dir: my-issues\n").unwrap();
        let canonical = dir.path().canonicalize().unwrap();

        let root = find_project_root_from(&canonical);
        let config = Config::load(&root).unwrap();

        assert_eq!(root, canonical);
        assert_eq!(issues_dir(&root, &config), canonical.join("my-issues"));
    }

    #[test]
    fn reads_issues_dir_as_yaml() {
        let dir = TempDir::new().unwrap();
        fs::write(
            dir.path().join(".renga.yml"),
            "area_labels:\n  issues_dir: nested\nissues_dir: tickets  # where issues live\n",
        )
        .unwrap();
        let root = find_project_root_from(dir.path());
        let config = Config::load(&root).unwrap();

        assert_eq!(issues_dir(&root, &config), dir.path().join("tickets"));
    }

    #[test]
    fn keeps_an_absolute_issues_dir() {
        let dir = TempDir::new().unwrap();
        let elsewhere = TempDir::new().unwrap();
        fs::write(
            dir.path().join(".renga.yml"),
            format!("issues_dir: {}\n", elsewhere.path().display()),
        )
        .unwrap();
        let config = Config::load(dir.path()).unwrap();

        assert_eq!(issues_dir(dir.path(), &config), elsewhere.path());
    }

    #[test]
    fn finds_root_from_subdirectory() {
        let dir = TempDir::new().unwrap();
        fs::create_dir(dir.path().join("issues")).unwrap();
        let subdir = dir.path().join("docs").join("adr");
        fs::create_dir_all(&subdir).unwrap();
        let canonical_root = dir.path().canonicalize().unwrap();

        let root = find_project_root_from(&subdir.canonicalize().unwrap());

        assert_eq!(root, canonical_root);
    }
}
