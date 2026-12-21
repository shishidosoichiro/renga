//! `renga validate` command handler.

use anyhow::{Context as _, Result};
use std::{
    borrow::Cow,
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
};

use crate::{
    cli::ValidateArgs, domain::issue::frontmatter_status, domain::issue::Issue,
    domain::issue::Status, store::find::parse_issue, store::find::read_issue_file,
    store::find::scan_issue_files, store::layout::canonical_status_dir, store::layout::id_prefix,
    store::layout::is_dir_based, store::layout::issue_file_id, store::layout::issue_root,
    store::layout::validate_area_for_group_by, store::write::relocate_issue_unless_taken,
    store::write::Relocation, store::Context,
};

/// A single validation finding.
#[derive(Debug)]
pub struct Finding {
    /// Relative path to the issue file, for display.
    pub path: String,
    /// Human-readable description of the problem.
    pub message: Cow<'static, str>,
    /// Whether this finding is an error (true) or a warning (false).
    pub is_error: bool,
}

struct Correction {
    from: String,
    to: String,
}

struct ValidateResult {
    findings: Vec<Finding>,
    corrections: Vec<Correction>,
}

/// Validate issue files and return findings, moving misplaced files when
/// `auto_correct` is set.
///
/// Checks for:
/// - Directories and issue files that cannot be read (with the cause; the
///   rest is still checked)
/// - Unparseable frontmatter (YAML parse failure)
/// - Invalid `status` value (parsed as `Status::Unknown`)
/// - Status directory mismatch
/// - Duplicate IDs across the issues tree
/// - Missing `schema_version` field (warning only)
fn validate_inner(ctx: &Context, ids: &[String], auto_correct: bool) -> Result<ValidateResult> {
    ctx.check_issues_dir()?;

    let selected_ids = parse_selected_ids(ids)?;

    let scan = scan_issue_files(&ctx.issues_dir);
    let mut files: Vec<PathBuf> = scan
        .files
        .into_iter()
        .filter(|path| match &selected_ids {
            Some(ids) => path_id_matches(path, ids),
            None => true,
        })
        .collect();
    files.sort();

    // Reported even when IDs are selected: whether one of them is inside
    // is unknown.
    let mut findings: Vec<Finding> = scan
        .unreadable
        .iter()
        .map(|entry| Finding {
            path: rel_path(&entry.path, &ctx.issues_dir),
            message: format!("cannot be read: {}", entry.error).into(),
            is_error: true,
        })
        .collect();
    let mut corrections: Vec<Correction> = Vec::new();
    let mut id_map: HashMap<u64, Vec<String>> = HashMap::new();
    let mut issues: Vec<(Issue, bool)> = Vec::new();
    let mut found_ids: HashSet<u64> = HashSet::new();

    for path in &files {
        let rel = rel_path(path, &ctx.issues_dir);
        if let Some(id) = path_id(path) {
            found_ids.insert(id);
            id_map.entry(id).or_default().push(rel.clone());
        }

        let content = match read_issue_file(path) {
            Ok(content) => content,
            Err(e) => {
                findings.push(Finding {
                    path: rel,
                    message: format!("cannot be read: {e:#}").into(),
                    is_error: true,
                });
                continue;
            }
        };
        match parse_issue(path, &content) {
            Ok(issue) => {
                // `parse_issue` has just read the same frontmatter, so this
                // does not fail; an empty `status:` declares no status.
                let has_status = matches!(frontmatter_status(path, &content), Ok(Some(_)));
                issues.push((issue, has_status));
            }
            Err(_) => {
                findings.push(Finding {
                    path: rel,
                    message: "unparseable frontmatter".into(),
                    is_error: true,
                });
            }
        }
    }

    if let Some(ids) = &selected_ids {
        for id in ids {
            if !found_ids.contains(id) {
                findings.push(Finding {
                    path: format!("id:{id}"),
                    message: "issue not found".into(),
                    is_error: true,
                });
            }
        }
    }

    for (issue, has_status) in &issues {
        let rel = rel_path(&issue.path, &ctx.issues_dir);

        if issue.status == Status::Unknown {
            findings.push(Finding {
                path: rel.clone(),
                message: "invalid status value".into(),
                is_error: true,
            });
        } else if !has_status {
            findings.push(Finding {
                path: rel.clone(),
                message: "missing status".into(),
                is_error: true,
            });
        } else if let Some(status_str) = writable_status_dir(issue.status) {
            if validate_area_for_group_by(&issue.area, &ctx.config.group_by).is_err() {
                findings.push(Finding {
                    path: rel.clone(),
                    message: "area collides with a reserved status directory name".into(),
                    is_error: true,
                });
            } else {
                let expected_dir = canonical_status_dir(
                    &ctx.issues_dir,
                    &ctx.config.group_by,
                    &issue.area,
                    status_str,
                );
                let actual_dir = issue_root(&issue.path).parent();
                if actual_dir != Some(expected_dir.as_path()) {
                    if auto_correct {
                        match correct_status_directory(issue, &expected_dir, ctx) {
                            Ok(correction) => corrections.push(correction),
                            Err(_) => findings.push(Finding {
                                path: rel.clone(),
                                message: "status directory mismatch (auto-correct failed)".into(),
                                is_error: true,
                            }),
                        }
                    } else {
                        findings.push(Finding {
                            path: rel.clone(),
                            message: "status directory mismatch".into(),
                            is_error: true,
                        });
                    }
                }
            }
        }

        if issue.schema_version.is_none() {
            findings.push(Finding {
                path: rel,
                message: "missing schema_version (file predates the field)".into(),
                is_error: false,
            });
        }
    }

    for paths in id_map.values() {
        if paths.len() > 1 {
            for p in paths {
                findings.push(Finding {
                    path: p.clone(),
                    message: "duplicate ID".into(),
                    is_error: true,
                });
            }
        }
    }

    findings.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(ValidateResult {
        findings,
        corrections,
    })
}

fn parse_selected_ids(ids: &[String]) -> Result<Option<HashSet<u64>>> {
    if ids.is_empty() {
        return Ok(None);
    }
    let mut selected = HashSet::new();
    for id in ids {
        let n: u64 = id
            .parse()
            .with_context(|| format!("invalid issue ID: {id}"))?;
        if n == 0 {
            anyhow::bail!("invalid issue ID: {id}");
        }
        selected.insert(n);
    }
    Ok(Some(selected))
}

fn path_id_matches(path: &Path, ids: &HashSet<u64>) -> bool {
    match path_id(path) {
        Some(id) => ids.contains(&id),
        None => false,
    }
}

fn path_id(path: &Path) -> Option<u64> {
    if is_dir_based(path) {
        path.parent()
            .and_then(|p| p.file_name())
            .and_then(|s| s.to_str())
            .and_then(id_prefix)
            .and_then(|id| id.parse::<u64>().ok())
    } else {
        path.file_name()
            .and_then(|s| s.to_str())
            .and_then(issue_file_id)
            .and_then(|id| id.parse::<u64>().ok())
    }
}

fn rel_path(path: &Path, issues_dir: &Path) -> String {
    let rel = path.strip_prefix(issues_dir).unwrap_or(path);
    if rel.as_os_str().is_empty() {
        // The issues directory itself.
        return ".".to_string();
    }
    rel.to_string_lossy().to_string()
}

fn writable_status_dir(status: Status) -> Option<&'static str> {
    match status {
        Status::Open => Some("open"),
        Status::Pending => Some("pending"),
        Status::InProgress => Some("in-progress"),
        Status::Done => Some("done"),
        Status::Unknown => None,
    }
}

fn correct_status_directory(issue: &Issue, dest_dir: &Path, ctx: &Context) -> Result<Correction> {
    let dest_path = match relocate_issue_unless_taken(&issue.path, &issue.raw_content, dest_dir)? {
        Relocation::Moved(dest_path) => dest_path,
        Relocation::Taken(dest_entry) => anyhow::bail!("{} already exists", dest_entry.display()),
    };
    let from = rel_path(&issue.path, &ctx.issues_dir);
    let to = rel_path(&dest_path, &ctx.issues_dir);
    Ok(Correction { from, to })
}

/// Run the validate command.
pub fn run(args: ValidateArgs, ctx: &Context) -> Result<()> {
    let result = validate_inner(ctx, &args.ids, args.auto_correct)?;
    if args.auto_correct && !result.corrections.is_empty() {
        super::write_readme(ctx)?;
    }

    let errors: Vec<_> = result.findings.iter().filter(|f| f.is_error).collect();
    let warnings: Vec<_> = result.findings.iter().filter(|f| !f.is_error).collect();

    for correction in &result.corrections {
        println!("corrected: {} -> {}", correction.from, correction.to);
    }
    for f in &result.findings {
        let level = if f.is_error { "error" } else { "warning" };
        println!("{level}: {}: {}", f.path, f.message);
    }

    if result.findings.is_empty() && result.corrections.is_empty() {
        println!("ok");
    } else if !result.corrections.is_empty() {
        println!("{} correction(s)", result.corrections.len());
    } else {
        println!("{} error(s), {} warning(s)", errors.len(), warnings.len());
    }

    if !errors.is_empty() {
        std::process::exit(1);
    }

    Ok(())
}
