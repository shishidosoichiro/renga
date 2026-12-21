//! `renga list` command handler.

use anyhow::{Context as _, Result};
use serde::Serialize;

use crate::{
    cli::ListArgs, domain::issue::Priority, domain::issue::Status, domain::label::LabelFilter,
    store::find::all_issues, store::Context,
};

/// Run the list command.
pub fn run(args: ListArgs, ctx: &Context) -> Result<()> {
    ctx.check_issues_dir()?;

    let status_filter: Vec<Status> = match args.status.as_deref() {
        Some(s) => s
            .split(',')
            .map(|p| {
                p.trim()
                    .parse::<Status>()
                    .with_context(|| format!("unknown status: '{}'", p.trim()))
            })
            .collect::<Result<Vec<_>>>()?,
        None => vec![Status::Open, Status::Pending, Status::InProgress],
    };

    let label_filter = LabelFilter::new(args.label, args.not_label);
    let listing = all_issues(
        &ctx.issues_dir,
        Some(&status_filter),
        args.area.as_deref(),
        None,
        args.milestone.as_deref(),
        args.assignee.as_deref(),
    )?;
    super::print_warnings(listing.warnings);
    let issues: Vec<_> = listing
        .issues
        .into_iter()
        .filter(|i| label_filter.matches(&i.labels))
        .collect();

    if args.count {
        println!("{}", issues.len());
    } else if args.json {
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
        let rows: Vec<IssueJson> = issues
            .iter()
            .map(|i| IssueJson {
                id: &i.id,
                file: i
                    .path
                    .strip_prefix(root)
                    .unwrap_or(&i.path)
                    .to_string_lossy()
                    .to_string(),
                status: match i.status {
                    Status::Open => "open",
                    Status::Pending => "pending",
                    Status::InProgress => "in-progress",
                    Status::Done => "done",
                    Status::Unknown => "unknown",
                },
                priority: match i.priority {
                    Priority::High => "high",
                    Priority::Medium => "medium",
                    Priority::Low => "low",
                    Priority::Unknown => "-",
                },
                area: &i.area,
                labels: &i.labels,
                milestone: i.milestone.as_deref(),
                assignee: i.assignee.as_deref(),
                created_at: i.created_at.as_deref(),
                started_at: i.started_at.as_deref(),
                closed_at: i.closed_at.as_deref(),
                title: &i.title,
            })
            .collect();

        println!("{}", serde_json::to_string_pretty(&rows)?);
    } else {
        for i in &issues {
            println!(
                "[{}] {:8} {:6} {:16} {}",
                i.id, i.status, i.priority, i.area, i.title
            );
        }
    }

    Ok(())
}
