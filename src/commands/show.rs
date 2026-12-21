//! `renga show` command handler.

use anyhow::Result;
use serde::Serialize;

use crate::{
    cli::ShowArgs, domain::issue::Priority, domain::issue::Status, store::find::find_only_issue,
    store::find::load_issue, store::find::read_issue_file, store::Context, store::FbimError,
};

/// Run the show command.
pub fn run(args: ShowArgs, ctx: &Context) -> Result<()> {
    ctx.check_issues_dir()?;

    let path = find_only_issue(&ctx.issues_dir, &args.id)?
        .ok_or_else(|| FbimError::IssueNotFound(args.id.clone()))?;

    if args.json {
        let issue = load_issue(&path)?;

        #[derive(Serialize)]
        struct IssueJson<'a> {
            id: &'a str,
            file: String,
            status: &'a str,
            priority: &'a str,
            area: &'a str,
            labels: &'a [String],
            milestone: Option<&'a str>,
            assignee: Option<&'a str>,
            created_at: Option<&'a str>,
            started_at: Option<&'a str>,
            closed_at: Option<&'a str>,
            title: &'a str,
        }

        let root = ctx.issues_dir.parent().unwrap_or(&ctx.issues_dir);
        let row = IssueJson {
            id: &issue.id,
            file: issue
                .path
                .strip_prefix(root)
                .unwrap_or(&issue.path)
                .to_string_lossy()
                .to_string(),
            status: match issue.status {
                Status::Open => "open",
                Status::Pending => "pending",
                Status::InProgress => "in-progress",
                Status::Done => "done",
                Status::Unknown => "unknown",
            },
            priority: match issue.priority {
                Priority::High => "high",
                Priority::Medium => "medium",
                Priority::Low => "low",
                Priority::Unknown => "-",
            },
            area: &issue.area,
            labels: &issue.labels,
            milestone: issue.milestone.as_deref(),
            assignee: issue.assignee.as_deref(),
            created_at: issue.created_at.as_deref(),
            started_at: issue.started_at.as_deref(),
            closed_at: issue.closed_at.as_deref(),
            title: &issue.title,
        };
        println!("{}", serde_json::to_string_pretty(&row)?);
    } else {
        let content = read_issue_file(&path)?;
        print!("{content}");
    }

    Ok(())
}
