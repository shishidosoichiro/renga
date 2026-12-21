//! `renga create` command handler.

use std::io::Read;

use anyhow::{Context as _, Result};
use serde::Deserialize;

use crate::{
    cli::CreateArgs, commands::now_rfc3339, domain::frontmatter::set_frontmatter_field,
    domain::frontmatter::set_frontmatter_labels, domain::frontmatter::CREATED_AT,
    domain::frontmatter::ISSUE_TYPE, domain::label::validate_label, store::find::find_issue,
    store::find::next_id, store::layout::make_slug, store::layout::validate_area_for_group_by,
    store::readme, store::Context,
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
            let n: u64 = id
                .parse()
                .with_context(|| format!("invalid id '{}': must be a positive integer", id))?;
            if n == 0 {
                anyhow::bail!("invalid id '{}': must be a positive integer", id);
            }
            if find_issue(&ctx.issues_dir, &id, true)?.is_some() {
                anyhow::bail!("issue {} already exists", id);
            }
            id
        }
        None => next_id(&ctx.issues_dir)?,
    };
    let open_dir = ctx.canonical_dir(&input.area, "open");
    std::fs::create_dir_all(&open_dir)?;
    let path = if use_dir {
        let dir = open_dir.join(format!("{id}-{slug}"));
        std::fs::create_dir(&dir).with_context(|| format!("failed to create {}", dir.display()))?;
        dir.join("README.md")
    } else {
        open_dir.join(format!("{id}-{slug}.md"))
    };

    let body_section = match input.body.as_deref() {
        Some(b) if !b.is_empty() => format!("\n{b}\n"),
        _ => "\n".to_string(),
    };

    // Only `priority` (already validated) is formatted into the skeleton; every
    // free-form value goes through the YAML editor so it is quoted as needed.
    let mut content = format!(
        "---\ntype: {ISSUE_TYPE}\nschema_version: 1\nstatus: open\npriority: {}\narea:\nlabels: []\n---\n\n# {}\n{}",
        input.priority, input.title, body_section
    );
    if !input.area.is_empty() {
        content = set_frontmatter_field(&content, "area", &input.area)?;
    }
    content = set_frontmatter_labels(&content, &labels)?;
    if let Some(m) = &input.milestone {
        content = set_frontmatter_field(&content, "milestone", m)?;
    }
    if let Some(a) = &input.assignee {
        content = set_frontmatter_field(&content, "assignee", a)?;
    }
    content = set_frontmatter_field(&content, CREATED_AT, &now_rfc3339())?;

    std::io::Write::write_all(
        &mut std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .with_context(|| format!("failed to create {}", path.display()))?,
        content.as_bytes(),
    )?;
    readme::write_readme(&ctx.issues_dir, &ctx.config)?;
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

fn validate_priority(priority: &str) -> Result<()> {
    match priority {
        "high" | "medium" | "low" => Ok(()),
        _ => anyhow::bail!(
            "invalid priority '{}': must be high, medium, or low",
            priority
        ),
    }
}
