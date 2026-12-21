//! `renga reopen` command handler.

use std::path::PathBuf;

use anyhow::Result;

use crate::{
    cli::ReopenArgs, commands::now_rfc3339, domain::issue::Status, store::find::find_issue_files,
    store::find::parse_issue, store::find::read_issue_file, store::layout::issue_root,
    store::write::relocate_issue_unless_taken, store::write::Relocation, store::Context,
    store::FbimError,
};

use super::transition::{self, set_status_for_transition};

/// Run the reopen command.
pub fn run(args: ReopenArgs, ctx: &Context) -> Result<()> {
    transition::run_each(&args.ids, ctx, |id| reopen_one(id, ctx))
}

fn reopen_one(id: &str, ctx: &Context) -> Result<PathBuf> {
    // Which of several files sharing the ID to reopen is not decidable, so
    // refuse rather than depend on the order in which they are found.
    let mut paths = find_issue_files(&ctx.issues_dir, id)?;
    if paths.len() > 1 {
        let listed: Vec<String> = paths
            .iter()
            .map(|p| {
                p.strip_prefix(&ctx.issues_dir)
                    .unwrap_or(p)
                    .display()
                    .to_string()
            })
            .collect();
        anyhow::bail!(
            "cannot reopen {id}: ID {id} is used by {} files ({}); run `renga validate {id}`",
            paths.len(),
            listed.join(", ")
        );
    }
    let path = paths
        .pop()
        .ok_or_else(|| FbimError::IssueNotFound(id.to_owned()))?;

    let content = read_issue_file(&path)?;
    // Tolerate unparseable frontmatter here (mirrors the pre-group_by
    // behavior): fall back to no area, which places the issue at the flat
    // `issues/open/` directory regardless of group_by.
    let parsed = parse_issue(&path, &content).ok();
    let area = parsed.as_ref().map_or("", |issue| issue.area.as_str());
    let updated = set_status_for_transition(&content, &path, Status::Open, &now_rfc3339());

    let open_dir = super::canonical_dir(ctx, area, &Status::Open.to_string());
    if issue_root(&path).parent() == Some(open_dir.as_path()) {
        if let Some(issue) = &parsed {
            if issue.status == Status::Open {
                anyhow::bail!("issue {} already exists as an open issue", id);
            }
        }
    }

    match relocate_issue_unless_taken(&path, &updated, &open_dir)? {
        Relocation::Moved(dest) => Ok(dest),
        Relocation::Taken(taken) => anyhow::bail!(
            "cannot reopen {}: {} already exists as an open issue",
            id,
            taken.display()
        ),
    }
}
