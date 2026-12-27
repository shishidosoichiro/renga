//! `renga create` command handler.

use std::io::Read;

use anyhow::{Context as _, Result};
use serde::Deserialize;

use crate::{
    cli::CreateArgs, commands::now_rfc3339, domain::document::DocumentEdit,
    domain::document::IssueDocument, domain::frontmatter::CREATED_AT,
    domain::label::validate_label, store::find::find_issue_files, store::find::next_id,
    store::layout::make_slug, store::layout::validate_area_for_group_by,
    store::write::create_issue, store::Context,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateJsonInput {
    title: Option<String>,
    id: Option<String>,
    slug: Option<String>,
    #[serde(default = "default_priority")]
    priority: String,
    #[serde(default)]
    area: String,
    body: Option<String>,
    milestone: Option<String>,
    assignee: Option<String>,
    #[serde(default)]
    labels: Vec<String>,
    #[serde(default)]
    no_default_labels: bool,
}

struct CreateInput {
    title: String,
    id: Option<String>,
    slug: Option<String>,
    priority: String,
    area: String,
    body: Option<String>,
    milestone: Option<String>,
    assignee: Option<String>,
    labels: Vec<String>,
    no_default_labels: bool,
}

/// Run the create command.
pub fn run(args: CreateArgs, ctx: &Context) -> Result<()> {
    ctx.check_issues_dir()?;

    let use_dir = args.dir.or(ctx.config.defaults.dir).unwrap_or(false);
    let input = read_input(args)?;
    let labels = merge_default_labels(&ctx.config.defaults.labels, &input)?;

    validate_priority(&input.priority)?;
    validate_area_for_group_by(&input.area, &ctx.config.group_by)?;

    let slug = input.slug.unwrap_or_else(|| make_slug(&input.title));
    let id = match input.id {
        Some(id) => {
            let id = canonical_id(&id)?;
            if !find_issue_files(&ctx.issues_dir, &id)?.is_empty() {
                anyhow::bail!("issue {} already exists", id);
            }
            id
        }
        None => next_id(&ctx.issues_dir)?,
    };

    // Only `priority` (already validated) is written into the skeleton as is;
    // every free-form value goes through the YAML editor so it is quoted as
    // needed.
    let mut edit = DocumentEdit::default();
    if !input.area.is_empty() {
        edit.set("area", input.area.as_str());
    }
    edit.labels(labels);
    if let Some(m) = &input.milestone {
        edit.set("milestone", m.as_str());
    }
    if let Some(a) = &input.assignee {
        edit.set("assignee", a.as_str());
    }
    edit.set(CREATED_AT, now_rfc3339());
    let content =
        IssueDocument::new_file(&input.priority, &input.title, input.body.as_deref(), &edit)?;

    let open_dir = super::canonical_dir(ctx, &input.area, "open");
    let path = create_issue(&open_dir, &format!("{id}-{slug}"), use_dir, &content)?;
    super::write_readme(ctx)?;
    println!("{}", path.display());

    Ok(())
}

fn read_input(args: CreateArgs) -> Result<CreateInput> {
    if args.json {
        ensure_no_cli_fields_with_json(&args)?;
        let mut buf = String::new();
        std::io::stdin()
            .read_to_string(&mut buf)
            .context("failed to read JSON from stdin")?;
        let json: CreateJsonInput =
            serde_json::from_str(&buf).context("failed to parse JSON input")?;
        let title = json
            .title
            .filter(|title| !title.trim().is_empty())
            .context("JSON input field 'title' is required")?;
        return Ok(CreateInput {
            title,
            id: json.id,
            slug: json.slug,
            priority: json.priority,
            area: json.area,
            body: json.body,
            milestone: json.milestone,
            assignee: json.assignee,
            labels: json.labels,
            no_default_labels: json.no_default_labels,
        });
    }

    let body = match args.body.as_deref() {
        Some("-") => {
            let mut buf = String::new();
            std::io::stdin()
                .read_to_string(&mut buf)
                .context("failed to read body from stdin")?;
            Some(buf)
        }
        other => other.map(|s| s.to_string()),
    };

    Ok(CreateInput {
        title: args.title.join(" "),
        id: args.id,
        slug: args.slug,
        priority: args.priority.unwrap_or_else(default_priority),
        area: args.area,
        body,
        milestone: args.milestone,
        assignee: args.assignee,
        labels: args.label,
        no_default_labels: args.no_default_labels,
    })
}

/// Combine `defaults.labels` with the labels given for this issue.
///
/// Default labels come first and duplicates are dropped. Every resulting label
/// is validated, so a bad entry in `.renga.yml` fails here before any file is
/// created.
fn merge_default_labels(defaults: &[String], input: &CreateInput) -> Result<Vec<String>> {
    let defaults = if input.no_default_labels {
        &[][..]
    } else {
        defaults
    };
    let mut labels: Vec<String> = Vec::new();
    for l in defaults.iter().chain(&input.labels) {
        if !labels.contains(l) {
            labels.push(l.clone());
        }
    }
    for l in &labels {
        validate_label(l)?;
    }
    Ok(labels)
}

fn ensure_no_cli_fields_with_json(args: &CreateArgs) -> Result<()> {
    if !args.title.is_empty()
        || args.id.is_some()
        || args.slug.is_some()
        || args.priority.is_some()
        || !args.area.is_empty()
        || args.body.is_some()
        || args.milestone.is_some()
        || args.assignee.is_some()
        || !args.label.is_empty()
        || args.no_default_labels
        || args.dir.is_some()
    {
        anyhow::bail!("--json cannot be combined with create field arguments");
    }
    Ok(())
}

fn default_priority() -> String {
    "medium".to_string()
}

/// The requested ID (from `--id` or the JSON `id`), written without zero
/// padding.
///
/// Only ASCII digits are accepted, the same characters an ID in a file name
/// may have, so `+5` is rejected rather than read as `5`. New issues are
/// never zero-padded, so `007` becomes `7`.
fn canonical_id(id: &str) -> Result<String> {
    let invalid = || anyhow::anyhow!("invalid id '{id}': must be a positive integer");
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) {
        return Err(invalid());
    }
    let n: u64 = id
        .parse()
        .map_err(|_| anyhow::anyhow!("invalid id '{id}': too large"))?;
    if n == 0 {
        return Err(invalid());
    }
    Ok(n.to_string())
}

fn validate_priority(priority: &str) -> Result<()> {
    match priority {
        "high" | "medium" | "low" => Ok(()),
        _ => anyhow::bail!(
            "invalid priority '{}': must be high, medium, or low",
            priority
        ),
    }
}
