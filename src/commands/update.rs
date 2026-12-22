//! `renga update` command handler.

use std::{io::Read, path::Path};

use anyhow::{Context as _, Result};
use serde::Deserialize;

use crate::{
    cli::UpdateArgs, commands::now_rfc3339, domain::frontmatter::remove_frontmatter_field,
    domain::frontmatter::require_frontmatter, domain::frontmatter::set_frontmatter_field,
    domain::frontmatter::set_frontmatter_labels, domain::frontmatter::set_status_and_times,
    domain::issue::replace_or_prepend_heading, domain::label::validate_label,
    domain::label::validate_label_chars, store::find::find_editable_issue,
    store::find::parse_issue, store::find::read_issue_file,
    store::layout::validate_area_for_group_by, store::write::convert_dir_to_flat,
    store::write::convert_flat_to_dir, store::write::relocate_issue, store::Context,
    store::FbimError,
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

    let mut content = read_issue_file(&path)?;
    parse_issue(&path, &content)?;

    if let Some(priority) = &input.priority {
        content = set_frontmatter_field(&content, "priority", priority)?;
    }
    if let Some(area) = &input.area {
        content = set_frontmatter_field(&content, "area", area)?;
    }
    if let Some(status) = &input.status {
        content = set_status_and_times(&content, status.parse()?, &now_rfc3339())?;
    }
    if let Some(milestone) = &input.milestone {
        content = if milestone.is_empty() {
            remove_frontmatter_field(&content, "milestone")?
        } else {
            set_frontmatter_field(&content, "milestone", milestone)?
        };
    }
    if let Some(assignee) = &input.assignee {
        content = if assignee.is_empty() {
            remove_frontmatter_field(&content, "assignee")?
        } else {
            set_frontmatter_field(&content, "assignee", assignee)?
        };
    }
    if let Some(labels) = &input.labels {
        for l in labels {
            validate_label(l)?;
        }
        content = set_frontmatter_labels(&content, labels)?;
    }
    if !input.add_labels.is_empty() || !input.remove_labels.is_empty() {
        for l in &input.add_labels {
            validate_label(l)?;
        }
        for l in &input.remove_labels {
            validate_label_chars(l)?;
        }
        let issue = parse_issue(&path, &content)?;
        let mut labels = issue.labels.clone();
        for l in &input.add_labels {
            if !labels.contains(l) {
                labels.push(l.clone());
            }
        }
        labels.retain(|l| !input.remove_labels.contains(l));
        content = set_frontmatter_labels(&content, &labels)?;
    }
    if let Some(new_title) = &input.title {
        let (fm_str, body) = require_frontmatter(&path, &content)?;
        // The body starts with the blank line(s) after the closing `---`. Drop
        // them so exactly one blank line is written back, instead of one more
        // on every rename.
        let new_body = replace_or_prepend_heading(body.trim_start_matches('\n'), new_title);
        content = format!("---\n{fm_str}\n---\n\n{new_body}");
    }
    if let Some(body_text) = &input.body {
        let (fm_str, existing_body) = require_frontmatter(&path, &content)?;
        let body_with_title = if has_heading(body_text) {
            body_text.clone()
        } else {
            let existing_heading = existing_body
                .lines()
                .find(|l| l.starts_with("# "))
                .map(|l| l.to_string())
                .unwrap_or_else(|| {
                    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("issue");
                    format!("# {stem}")
                });
            format!("{existing_heading}\n\n{body_text}")
        };
        content = format!("---\n{fm_str}\n---\n\n{body_with_title}\n");
    }
    if let Some(text) = &input.append {
        content = append_to_body(&content, text);
    }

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

/// Whether `body` has a `# ` heading line, which `--body` uses as the title.
fn has_heading(body: &str) -> bool {
    body.lines().any(|l| l.starts_with("# "))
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

/// Appends `text` to the end of `content`, after one blank line.
///
/// Leading and trailing newlines of `text` and trailing newlines of `content`
/// are dropped, so repeated appends stay one blank line apart. Everything
/// before the end of `content` is kept byte for byte.
fn append_to_body(content: &str, text: &str) -> String {
    format!(
        "{}\n\n{}\n",
        content.trim_end_matches('\n'),
        text.trim_matches('\n')
    )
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
                "a title cannot be combined with a body that has its own `# ` heading; remove one of them"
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn append_to_body_adds_text_after_one_blank_line() {
        assert_eq!(
            append_to_body("---\na: 1\n---\n\n# T\n\nbody\n", "more"),
            "---\na: 1\n---\n\n# T\n\nbody\n\nmore\n"
        );
    }

    #[test]
    fn append_to_body_after_a_frontmatter_with_no_body() {
        assert_eq!(
            append_to_body("---\na: 1\n---\n", "more"),
            "---\na: 1\n---\n\nmore\n"
        );
    }

    #[test]
    fn append_to_body_drops_extra_newlines_around_the_join() {
        assert_eq!(
            append_to_body("---\na: 1\n---\n\nbody\n\n\n", "\n\nmore\n\n"),
            "---\na: 1\n---\n\nbody\n\nmore\n"
        );
    }

    #[test]
    fn append_to_body_keeps_inner_blank_lines_and_headings_of_the_text() {
        assert_eq!(
            append_to_body("---\na: 1\n---\n\nbody", "# Log\n\nline"),
            "---\na: 1\n---\n\nbody\n\n# Log\n\nline\n"
        );
    }
}
