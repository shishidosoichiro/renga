//! Helpers shared by the commands that move issues between statuses:
//! `done`, `pending`, `in-progress`, and `reopen`.

use std::path::{Path, PathBuf};

use anyhow::{Context as _, Result};

use crate::{
    commands::now_rfc3339,
    domain::{
        document::{DocumentEdit, IssueDocument},
        issue::{Issue, Status},
    },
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
    let moved = set_status_for_transition(&content, &path, status, &now_rfc3339())?;

    let dest_dir = super::canonical_dir(ctx, &moved.after.area, &status.to_string());
    relocate_issue(&path, &moved.content, &dest_dir)
}

/// An issue file with its status changed for a transition.
pub(super) struct Transition {
    /// The new content of the file.
    pub content: String,
    /// The issue as it was before the change.
    pub before: Issue,
    /// The issue after the change, which decides where the file goes.
    pub after: Issue,
}

/// Set `status` for a status transition and record when it happened (see
/// [`FieldEdit::Status`](crate::domain::frontmatter::FieldEdit::Status)).
///
/// Fails without touching the file when the file cannot be read as an
/// issue (for example an unknown `priority`, or no frontmatter at all), or
/// when its frontmatter cannot be edited. Moving such a file anyway would
/// leave its directory and its `status` disagreeing, and there would be no
/// area to place it by. The file is read before it is edited, so a parse
/// error points at the line as it is on disk.
pub(super) fn set_status_for_transition(
    content: &str,
    path: &Path,
    status: Status,
    now: &str,
) -> Result<Transition> {
    let fail = |e: anyhow::Error| {
        anyhow::anyhow!("{e:#}; the issue was not moved. Fix the file and try again")
    };
    // The parse error already names the file.
    let before = parse_issue(path, content).map_err(fail)?;
    let content = IssueDocument::parse_at(path, content)
        .and_then(|doc| doc.edit(DocumentEdit::default().status(status, now)))
        .with_context(|| format!("cannot update the frontmatter of {}", path.display()))
        .map_err(fail)?;
    let after = parse_issue(path, &content).map_err(fail)?;
    Ok(Transition {
        content,
        before,
        after,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: &str = "2026-12-18T09:00:00+09:00";

    #[test]
    fn transition_fails_on_frontmatter_that_cannot_be_edited() {
        // An empty frontmatter reads as an issue but has no key to edit.
        let content = "---\n---\n\n# T\n";
        let Err(err) = set_status_for_transition(content, Path::new("1-t.md"), Status::Done, NOW)
        else {
            panic!("expected an error");
        };
        assert!(err.to_string().contains("the issue was not moved"), "{err}");
    }

    #[test]
    fn transition_fails_when_the_edited_file_is_not_an_issue() {
        for content in [
            "---\nstatus: open\npriority: urgent\n---\n\n# T\n",
            "# No frontmatter\n",
        ] {
            let result = set_status_for_transition(content, Path::new("1-t.md"), Status::Done, NOW);
            assert!(result.is_err(), "{content:?}");
        }
    }

    #[test]
    fn transition_reports_a_parse_error_at_the_line_on_disk() {
        // `closed_at` is removed by reopening; the error must still point at
        // line 2 of the frontmatter, where `priority` is on disk (line 1
        // after the edit).
        let content = "---\nclosed_at: 2026-12-18T09:00:00+09:00\npriority: urgent\n---\n\n# T\n";
        let Err(err) = set_status_for_transition(content, Path::new("1-t.md"), Status::Open, NOW)
        else {
            panic!("expected an error");
        };
        assert!(err.to_string().contains("line 2"), "{err}");
    }

    #[test]
    fn transition_returns_the_edited_issue() {
        let content = "---\nstatus: open\narea: core\n---\n\n# T\n";
        let Ok(moved) = set_status_for_transition(content, Path::new("1-t.md"), Status::Done, NOW)
        else {
            panic!("expected the transition to succeed");
        };
        assert!(moved.content.contains("status: done"));
        assert_eq!(moved.before.status, Status::Open);
        assert_eq!(moved.after.area, "core");
    }
}
