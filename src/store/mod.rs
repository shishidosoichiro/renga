//! The store layer: where issues live on disk, and reading and writing them.
//!
//! Only the filesystem and the current directory are touched here; nothing
//! is printed and the clock is not read (see the Layers section of
//! ARCHITECTURE.md).

use std::path::PathBuf;

use anyhow::Result;

pub(crate) mod config;
pub(crate) mod find;
pub(crate) mod layout;
pub(crate) mod project;
pub(crate) mod readme;
pub(crate) mod write;

/// Errors that renga defines for its own operations.
#[derive(Debug, thiserror::Error)]
pub(crate) enum FbimError {
    /// No issue file found for the given ID.
    #[error("issue {0} not found")]
    IssueNotFound(String),
    /// The issues directory could not be found.
    #[error("issues directory not found (run 'renga init')")]
    IssuesDirNotFound,
}

/// The directories directly under the issues directory, one for each status.
const STATUS_DIRS: [&str; 5] = ["open", "pending", "in-progress", "done", "unknown"];

/// Runtime context shared across all command handlers.
pub(crate) struct Context {
    /// The project root directory (where `.renga.yml` or `issues/` was found).
    pub(crate) project_root: PathBuf,
    /// The issues directory.
    pub(crate) issues_dir: PathBuf,
    /// The project configuration.
    pub(crate) config: config::Config,
}

impl Context {
    /// Whether the issues directory exists.
    pub(crate) fn has_issues_dir(&self) -> bool {
        self.issues_dir.exists()
    }

    /// Return an error if the issues directory does not exist.
    pub(crate) fn check_issues_dir(&self) -> Result<()> {
        if !self.has_issues_dir() {
            return Err(FbimError::IssuesDirNotFound.into());
        }
        Ok(())
    }

    /// Whether every directory in [`STATUS_DIRS`] exists.
    pub(crate) fn has_status_dirs(&self) -> bool {
        STATUS_DIRS.iter().all(|s| self.status_dir(s).exists())
    }

    /// Create every directory in [`STATUS_DIRS`] that does not exist yet,
    /// along with the issues directory itself.
    pub(crate) fn create_status_dirs(&self) -> Result<()> {
        for status in STATUS_DIRS {
            std::fs::create_dir_all(self.status_dir(status))?;
        }
        Ok(())
    }

    /// Return the subdirectory for a given status name (e.g. `"open"`, `"done"`).
    pub(crate) fn status_dir(&self, status: &str) -> PathBuf {
        self.issues_dir.join(status)
    }

    /// Return the canonical directory for an issue with the given `area` and
    /// `status`, honoring the project's `group_by` config.
    ///
    /// Also returns warnings when `area` cannot serve as a directory segment,
    /// since the issue then lands at the flat `issues/<status>/` and would
    /// otherwise lose its grouping without a word. See
    /// [`layout::canonical_status_dir`] for the placement rules.
    pub(crate) fn canonical_dir(&self, area: &str, status: &str) -> (PathBuf, Vec<String>) {
        let warnings = match layout::validate_area_for_group_by(area, &self.config.group_by) {
            Ok(()) => Vec::new(),
            Err(e) => vec![
                e.to_string(),
                format!("filing under {status}/ without the area grouping"),
            ],
        };
        let dir =
            layout::canonical_status_dir(&self.issues_dir, &self.config.group_by, area, status);
        (dir, warnings)
    }
}
