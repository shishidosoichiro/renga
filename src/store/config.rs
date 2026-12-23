//! Configuration loaded from `.renga.yml`.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

use anyhow::{Context as _, Result};
use serde::Deserialize;

use crate::domain::yaml::from_yaml;

/// Project configuration from `.renga.yml`.
#[derive(Debug, Deserialize)]
pub struct Config {
    /// Path to the issues directory (relative to project root).
    #[serde(default = "default_issues_dir")]
    pub issues_dir: String,
    /// Ordered list of area names for README grouping.
    #[serde(default)]
    pub area_order: Vec<String>,
    /// Display labels for each area (e.g. `core` → `"Core"`).
    #[serde(default)]
    pub area_labels: HashMap<String, String>,
    /// Directory nesting level(s) to add above the status directory (e.g.
    /// `issues/<area>/<status>/...` instead of `issues/<status>/...`).
    ///
    /// Currently only a single `"area"` element is supported. An empty list
    /// (the default) keeps the classic flat-under-status layout.
    #[serde(default)]
    pub group_by: Vec<String>,
    /// Default values applied to `create` when the corresponding flag is
    /// omitted.
    #[serde(default)]
    pub defaults: Defaults,
}

/// Default values applied to `create` when the corresponding flag is
/// omitted, configured under the `defaults:` key in `.renga.yml`.
///
/// This is a namespace, not a single field, so future defaults (e.g. a
/// default assignee or priority) can be added here without introducing a
/// new top-level `.renga.yml` key each time.
#[derive(Debug, Deserialize, Default)]
pub struct Defaults {
    /// Default for `create --dir` when `--dir` is omitted on the CLI.
    /// `None` means flat, matching pre-existing behavior.
    #[serde(default)]
    pub dir: Option<bool>,
    /// Labels that `create` attaches to every new issue, in addition to any
    /// `--label` values, unless `--no-default-labels` is given.
    #[serde(default)]
    pub labels: Vec<String>,
}

fn default_issues_dir() -> String {
    "issues".to_string()
}

impl Default for Config {
    fn default() -> Self {
        Config {
            issues_dir: "issues".to_string(),
            area_order: Vec::new(),
            area_labels: std::collections::HashMap::new(),
            group_by: Vec::new(),
            defaults: Defaults::default(),
        }
    }
}

/// The path of the project's `.renga.yml`, whether or not it exists.
pub(crate) fn config_path(project_root: &Path) -> PathBuf {
    project_root.join(".renga.yml")
}

/// Whether the project has a `.renga.yml`.
pub(crate) fn config_exists(project_root: &Path) -> bool {
    config_path(project_root).exists()
}

impl Config {
    /// Load configuration from `.renga.yml` in the given directory.
    ///
    /// Returns a default [`Config`] if the file does not exist.
    /// Unknown keys in the file are silently ignored.
    pub fn load(project_root: &Path) -> Result<Self> {
        let path = config_path(project_root);
        if !path.exists() {
            return Ok(Config::default());
        }
        let content = std::fs::read_to_string(&path)?;
        let config: Config =
            from_yaml(&content).with_context(|| format!("invalid YAML in {}", path.display()))?;
        config.validate_group_by()?;
        if config.issues_dir.trim().is_empty() {
            anyhow::bail!(
                "invalid issues_dir in {}: it must not be empty",
                path.display()
            );
        }
        Ok(config)
    }

    fn validate_group_by(&self) -> Result<()> {
        match self.group_by.as_slice() {
            [] => Ok(()),
            [only] if only == "area" => Ok(()),
            _ => anyhow::bail!(
                "invalid group_by {:?}: only a single \"area\" element is supported",
                self.group_by
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn loads_default_when_no_file() {
        let dir = TempDir::new().unwrap();
        let config = Config::load(dir.path()).unwrap();
        assert_eq!(config.issues_dir, "issues");
        assert!(config.area_order.is_empty());
    }

    #[test]
    fn invalid_yaml_returns_error() {
        let dir = TempDir::new().unwrap();
        std::fs::write(dir.path().join(".renga.yml"), "area_order: [\n").unwrap();
        let err = Config::load(dir.path()).unwrap_err();
        assert!(err.to_string().contains(".renga.yml"), "{err}");
    }

    #[test]
    fn loads_area_order_from_yml() {
        let dir = TempDir::new().unwrap();
        std::fs::write(
            dir.path().join(".renga.yml"),
            "area_order: [core, cli, docs]\n",
        )
        .unwrap();
        let config = Config::load(dir.path()).unwrap();
        assert_eq!(config.area_order, ["core", "cli", "docs"]);
    }

    #[test]
    fn group_by_empty_by_default() {
        let dir = TempDir::new().unwrap();
        let config = Config::load(dir.path()).unwrap();
        assert!(config.group_by.is_empty());
    }

    #[test]
    fn loads_group_by_area_from_yml() {
        let dir = TempDir::new().unwrap();
        std::fs::write(dir.path().join(".renga.yml"), "group_by: [area]\n").unwrap();
        let config = Config::load(dir.path()).unwrap();
        assert_eq!(config.group_by, ["area"]);
    }

    #[test]
    fn group_by_rejects_multiple_elements() {
        let dir = TempDir::new().unwrap();
        std::fs::write(dir.path().join(".renga.yml"), "group_by: [area, label]\n").unwrap();
        let err = Config::load(dir.path()).unwrap_err();
        assert!(err.to_string().contains("group_by"), "{err}");
    }

    #[test]
    fn group_by_rejects_non_area_value() {
        let dir = TempDir::new().unwrap();
        std::fs::write(dir.path().join(".renga.yml"), "group_by: [label]\n").unwrap();
        let err = Config::load(dir.path()).unwrap_err();
        assert!(err.to_string().contains("group_by"), "{err}");
    }

    #[test]
    fn defaults_dir_none_by_default() {
        let dir = TempDir::new().unwrap();
        let config = Config::load(dir.path()).unwrap();
        assert_eq!(config.defaults.dir, None);
    }

    #[test]
    fn loads_defaults_dir_true_from_yml() {
        let dir = TempDir::new().unwrap();
        std::fs::write(dir.path().join(".renga.yml"), "defaults:\n  dir: true\n").unwrap();
        let config = Config::load(dir.path()).unwrap();
        assert_eq!(config.defaults.dir, Some(true));
    }

    #[test]
    fn loads_defaults_labels_from_yml() {
        let dir = TempDir::new().unwrap();
        std::fs::write(
            dir.path().join(".renga.yml"),
            "defaults:\n  labels: [inbox, triage]\n",
        )
        .unwrap();
        let config = Config::load(dir.path()).unwrap();
        assert_eq!(config.defaults.labels, vec!["inbox", "triage"]);
    }

    #[test]
    fn rejects_defaults_labels_that_are_not_a_list() {
        let dir = TempDir::new().unwrap();
        std::fs::write(
            dir.path().join(".renga.yml"),
            "defaults:\n  labels: inbox\n",
        )
        .unwrap();
        assert!(Config::load(dir.path()).is_err());
    }
}
