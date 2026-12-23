//! `renga reopen` command handler.

use std::path::PathBuf;

use anyhow::Result;

use crate::{
    cli::ReopenArgs, commands::now_rfc3339, domain::issue::Status, store::find::find_only_issue,
    store::find::read_issue_file, store::layout::issue_root,
    store::write::relocate_issue_unless_taken, store::write::Relocation, store::Context,
    store::FbimError,
};

use super::transition::{self, set_status_for_transition};

/// Run the reopen command.
pub fn run(args: ReopenArgs, ctx: &Context) -> Result<()> {
    transition::run_each(&args.ids, ctx, |id| reopen_one(id, ctx))
}

fn reopen_one(id: &str, ctx: &Context) -> Result<PathBuf> {
    let path = find_only_issue(&ctx.issues_dir, id)?
        .ok_or_else(|| FbimError::IssueNotFound(id.to_owned()))?;

    let content = read_issue_file(&path)?;
    let moved = set_status_for_transition(&content, &path, Status::Open, &now_rfc3339())?;

    let open_dir = super::canonical_dir(ctx, &moved.after.area, &Status::Open.to_string());
    if issue_root(&path).parent() == Some(open_dir.as_path()) && moved.before.status == Status::Open
    {
        anyhow::bail!("issue {} already exists as an open issue", id);
    }

    match relocate_issue_unless_taken(&path, &moved.content, &open_dir)? {
        Relocation::Moved(dest) => Ok(dest),
        Relocation::Taken(taken) => anyhow::bail!(
            "cannot reopen {}: {} already exists as an open issue",
            id,
            taken.display()
        ),
    }
}
