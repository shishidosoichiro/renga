//! Helpers shared by the commands that move issues between statuses:
//! `done`, `pending`, `in-progress`, and `reopen`.

use std::path::{Path, PathBuf};

use anyhow::Result;

use crate::{
    commands::now_rfc3339,
    domain::{frontmatter::set_status_and_times, issue::Status},
    store::find::{find_active_issue, parse_issue, read_issue_file},
    store::write::relocate_issue,
    store::{Context, FbimError},
};

/// Move each issue in `ids` with `move_one`, then regenerate
/// `issues/README.md`.
///
/// Prints the new path of each moved issue on stdout, and an `error: ` line
/// on stderr for each one that could not be moved. The other IDs are still
/// tried. Exits with code 1 if any of them failed.
///
/// Returns an error without moving anything when the issues directory is
/// missing, and returns an error when the README cannot be written.
pub(super) fn run_each(
    ids: &[String],
    ctx: &Context,
    move_one: impl Fn(&str) -> Result<PathBuf>,
) -> Result<()> {
    ctx.check_issues_dir()?;

    let mut had_error = false;
    for id in ids {
        match move_one(id) {
            Ok(dest) => println!("{}", dest.display()),
            Err(e) => {
                eprintln!("error: {e}");
                had_error = true;
            }
        }
    }

    super::write_readme(ctx)?;

    if had_error {
        std::process::exit(1);
    }
    Ok(())
}

/// Move the open, pending, or in-progress issue `id` to `status`, and return
/// its new path.
///
/// `status` is `Done`, `Pending`, or `InProgress`. Reopening goes through
/// `reopen`, which also finds done issues and refuses to overwrite an open
/// one.
pub(super) fn move_active(id: &str, ctx: &Context, status: Status) -> Result<PathBuf> {
    let active = find_active_issue(&ctx.issues_dir, id)?
        .ok_or_else(|| FbimError::IssueNotFound(id.to_owned()))?;
    if let Some(warning) = &active.warning {
        super::print_warnings(warning.messages());
    }
    let path = active.path;

    let content = read_issue_file(&path)?;
    // Tolerate unparseable frontmatter (pre-group_by behavior): fall back to
    // no area, which places the issue in the flat status directory (such as
    // `issues/done/`) regardless of group_by.
    let area = parse_issue(&path, &content).map_or_else(|_| String::new(), |issue| issue.area);
    let updated = set_status_for_transition(&content, &path, status, &now_rfc3339());

    let dest_dir = super::canonical_dir(ctx, &area, &status.to_string());
    relocate_issue(&path, &updated, &dest_dir)
}

/// Set `status` for a status transition, and record when it happened (see
/// [`set_status_and_times`]).
///
/// These commands must keep working on an issue whose frontmatter cannot be
/// edited as YAML (issue #232): the file is still moved to its new status
/// directory. In that case the content is returned unchanged with a warning,
/// since rewriting invalid YAML line by line would only leave it invalid.
pub(super) fn set_status_for_transition(
    content: &str,
    path: &Path,
    status: Status,
    now: &str,
) -> String {
    match set_status_and_times(content, status, now) {
        Ok(updated) => updated,
        Err(e) => {
            super::print_warnings([format!(
                "{}: {e:#}; moving the file without updating its frontmatter",
                path.display()
            )]);
            content.to_string()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transition_on_invalid_yaml_leaves_content_unchanged() {
        let content = "---\nstatus: [open\n---\n\n# T\n";
        let updated = set_status_for_transition(
            content,
            Path::new("1-t.md"),
            Status::Done,
            "2026-12-18T09:00:00+09:00",
        );
        assert_eq!(updated, content);
    }
}
