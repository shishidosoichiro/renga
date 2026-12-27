//! `renga update` command handler.

use std::{io::Read, path::Path};

use anyhow::{Context as _, Result};
use serde::Deserialize;

use crate::{
    cli::UpdateArgs, commands::now_rfc3339, domain::document::trim_blank_lines,
    domain::document::DocumentEdit, domain::document::IssueDocument, domain::label::validate_label,
    domain::label::validate_label_chars, domain::markdown::heading_line,
    domain::markdown::title_heading, store::find::find_editable_issue, store::find::parse_issue,
    store::find::read_issue_file, store::layout::validate_area_for_group_by,
    store::write::convert_dir_to_flat, store::write::convert_flat_to_dir,
    store::write::relocate_issue, store::Context, store::FbimError,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdateJsonInput {
    title: Option<String>,
    priority: Option<String>,
    area: Option<String>,
    status: Option<String>,
    milestone: Option<String>,
    assignee: Option<String>,
    labels: Option<Vec<String>>,
    #[serde(default)]
    add_labels: Vec<String>,
    #[serde(default)]
    remove_labels: Vec<String>,
    body: Option<String>,
    append: Option<String>,
}

struct UpdateInput {
    id: String,
    title: Option<String>,
    priority: Option<String>,
    area: Option<String>,
    status: Option<String>,
    milestone: Option<String>,
    assignee: Option<String>,
    labels: Option<Vec<String>>,
    add_labels: Vec<String>,
    remove_labels: Vec<String>,
    body: Option<String>,
    append: Option<String>,
    dir: Option<bool>,
}

/// Run the update command.
pub fn run(args: UpdateArgs, ctx: &Context) -> Result<()> {
    ctx.check_issues_dir()?;

    let input = read_input(args)?;
    validate_input(&input, &ctx.config.group_by)?;

    let active = find_editable_issue(&ctx.issues_dir, &input.id)?
        .ok_or_else(|| FbimError::IssueNotFound(input.id.clone()))?;
    if let Some(warning) = &active.warning {
        super::print_warnings(warning.messages());
    }
    let path = active.path;

    if let Some(use_dir) = input.dir {
        ensure_no_other_fields_with_dir(&input)?;
        return if use_dir {
            convert_to_dir(&path, ctx)
        } else {
            convert_to_file(&path, ctx)
        };
    }

    let content = read_issue_file(&path)?;
    let issue = parse_issue(&path, &content)?;
    let doc = IssueDocument::parse_at(&path, &content)?;

    let mut edit = DocumentEdit::default();
    if let Some(priority) = &input.priority {
        edit.set("priority", priority.as_str());
    }
    if let Some(area) = &input.area {
        edit.set("area", area.as_str());
    }
    if let Some(status) = &input.status {
        edit.status(status.parse()?, now_rfc3339());
    }
    if let Some(milestone) = &input.milestone {
        if milestone.is_empty() {
            edit.remove("milestone");
        } else {
            edit.set("milestone", milestone.as_str());
        }
    }
    if let Some(assignee) = &input.assignee {
        if assignee.is_empty() {
            edit.remove("assignee");
        } else {
            edit.set("assignee", assignee.as_str());
        }
    }
    let mut labels = input.labels.clone();
    if let Some(labels) = &labels {
        for l in labels {
            validate_label(l)?;
        }
    }
    if !input.add_labels.is_empty() || !input.remove_labels.is_empty() {
        for l in &input.add_labels {
            validate_label(l)?;
        }
        for l in &input.remove_labels {
            validate_label_chars(l)?;
        }
        let mut merged = labels.unwrap_or(issue.labels);
        for l in &input.add_labels {
            if !merged.contains(l) {
                merged.push(l.clone());
            }
        }
        merged.retain(|l| !input.remove_labels.contains(l));
        labels = Some(merged);
    }
    if let Some(labels) = labels {
        edit.labels(labels);
    }
    if let Some(new_title) = &input.title {
        edit.title(new_title.as_str());
    }
    if let Some(body_text) = &input.body {
        // A body without a title heading keeps the title: the new one when
        // `--title` is given too, otherwise the current heading, or one made
        // from the file name.
        let body_with_title = if has_heading(body_text) {
            body_text.clone()
        } else {
            let heading = match &input.title {
                // Only the first line of a title that holds a line break
                // becomes the heading, as when the heading is read back.
                Some(title) => format!("{}\n", heading_line(title))
                    .lines()
                    .next()
                    .unwrap_or("# ")
                    .to_string(),
                None => title_heading(doc.body())
                    .map(|h| h.source(doc.body()).to_string())
                    .unwrap_or_else(|| {
                        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("issue");
                        format!("# {stem}")
                    }),
            };
            format!("{heading}\n\n{}", trim_blank_lines(body_text))
        };
        edit.body(body_with_title);
    }
    if let Some(text) = &input.append {
        edit.append(text.as_str());
    }
    let content = doc.edit(&edit)?;

    // Always relocate to the canonical (area, status) directory. This is a
    // no-op write-in-place when the issue is already there, and also
    // self-heals a misplaced active issue found via find_editable_issue's
    // recoverable-mismatch path.
    let issue = parse_issue(&path, &content)?;
    let dest_dir = super::canonical_dir(ctx, &issue.area, &issue.status.to_string());
    let dest = relocate_issue(&path, &content, &dest_dir)?;
    super::write_readme(ctx)?;
    println!("{}", dest.display());

    Ok(())
}

fn read_input(args: UpdateArgs) -> Result<UpdateInput> {
    if args.json {
        ensure_no_cli_fields_with_json(&args)?;
        let mut buf = String::new();
        std::io::stdin()
            .read_to_string(&mut buf)
            .context("failed to read JSON from stdin")?;
        let json: UpdateJsonInput =
            serde_json::from_str(&buf).context("failed to parse JSON input")?;
        return Ok(UpdateInput {
            id: args.id,
            title: json.title,
            priority: json.priority,
            area: json.area,
            status: json.status,
            milestone: json.milestone,
            assignee: json.assignee,
            labels: json.labels,
            add_labels: json.add_labels,
            remove_labels: json.remove_labels,
            body: json.body,
            append: json.append,
            dir: None,
        });
    }

    let body = read_text_arg(args.body, "body")?;
    let append = read_text_arg(args.append, "appended text")?;

    Ok(UpdateInput {
        id: args.id,
        title: if args.title.is_empty() {
            None
        } else {
            Some(args.title.join(" "))
        },
        priority: args.priority,
        area: args.area,
        status: args.status,
        milestone: args.milestone,
        assignee: args.assignee,
        labels: if args.label.is_empty() {
            None
        } else {
            Some(args.label)
        },
        add_labels: args.add_label,
        remove_labels: args.remove_label,
        body,
        append,
        dir: args.dir,
    })
}

/// Whether `body` has a title heading (see [`title_heading`]), which
/// `--body` uses as the title.
fn has_heading(body: &str) -> bool {
    title_heading(body).is_some()
}

/// Returns the value of a text argument, reading it from stdin when it is `-`.
fn read_text_arg(arg: Option<String>, what: &str) -> Result<Option<String>> {
    match arg.as_deref() {
        Some("-") => {
            let mut buf = String::new();
            std::io::stdin()
                .read_to_string(&mut buf)
                .with_context(|| format!("failed to read {what} from stdin"))?;
            Ok(Some(buf))
        }
        _ => Ok(arg),
    }
}

fn ensure_no_cli_fields_with_json(args: &UpdateArgs) -> Result<()> {
    if !args.title.is_empty()
        || args.priority.is_some()
        || args.area.is_some()
        || args.status.is_some()
        || args.milestone.is_some()
        || args.assignee.is_some()
        || !args.label.is_empty()
        || !args.add_label.is_empty()
        || !args.remove_label.is_empty()
        || args.body.is_some()
        || args.append.is_some()
        || args.dir.is_some()
    {
        anyhow::bail!("--json cannot be combined with update field arguments");
    }
    Ok(())
}

fn ensure_no_other_fields_with_dir(input: &UpdateInput) -> Result<()> {
    if input.title.is_some()
        || input.priority.is_some()
        || input.area.is_some()
        || input.status.is_some()
        || input.milestone.is_some()
        || input.assignee.is_some()
        || input.labels.is_some()
        || !input.add_labels.is_empty()
        || !input.remove_labels.is_empty()
        || input.body.is_some()
        || input.append.is_some()
    {
        anyhow::bail!("--dir cannot be combined with other update fields");
    }
    Ok(())
}

fn convert_to_dir(path: &Path, ctx: &Context) -> Result<()> {
    let readme = convert_flat_to_dir(path)?;
    super::write_readme(ctx)?;
    println!("{}", readme.display());
    Ok(())
}

fn convert_to_file(path: &Path, ctx: &Context) -> Result<()> {
    let dest = convert_dir_to_flat(path)?;
    super::write_readme(ctx)?;
    println!("{}", dest.display());
    Ok(())
}

fn validate_input(input: &UpdateInput, group_by: &[String]) -> Result<()> {
    if let Some(priority) = &input.priority {
        match priority.as_str() {
            "high" | "medium" | "low" => {}
            _ => anyhow::bail!(
                "invalid priority '{}': must be high, medium, or low",
                priority
            ),
        }
    }
    if let Some(status) = &input.status {
        match status.as_str() {
            "open" | "pending" | "in-progress" => {}
            _ => anyhow::bail!(
                "invalid status '{}': must be open, pending, or in-progress",
                status
            ),
        }
    }
    if let Some(area) = &input.area {
        validate_area_for_group_by(area, group_by)?;
    }
    if let (Some(_), Some(body)) = (&input.title, &input.body) {
        if has_heading(body) {
            anyhow::bail!(
                "a title cannot be combined with a body that has its own level-1 heading; remove one of them"
            );
        }
    }
    if let Some(text) = &input.append {
        if input.body.is_some() {
            anyhow::bail!("body and append cannot be combined");
        }
        if text.trim().is_empty() {
            anyhow::bail!("nothing to append");
        }
    }
    Ok(())
}
