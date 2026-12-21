//! The commands layer: one module per subcommand, and the helpers that
//! several handlers share.

/// `renga completions` and `renga __complete` handlers.
pub mod completions;
/// `renga create` handler.
pub mod create;
/// `renga done` handler.
pub mod done;
/// `renga edit` handler.
pub mod edit;
/// `renga in-progress` handler.
pub mod in_progress;
/// `renga info` handler.
pub mod info;
/// `renga init` handler.
pub mod init;
/// `renga list` handler.
pub mod list;
/// `renga migrate` handler.
pub mod migrate;
/// `renga pending` handler.
pub mod pending;
/// `renga reopen` handler.
pub mod reopen;
/// `renga show` handler.
pub mod show;
/// `renga update` handler.
pub mod update;
/// `renga validate` handler.
pub mod validate;

use std::path::{Path, PathBuf};

use anyhow::Result;

use crate::{
    domain::{frontmatter::set_status_and_times, issue::Status},
    store::{readme, Context},
};

/// Print each warning on stderr after a `warning: ` prefix.
///
/// The store and the domain return warnings as values; only the commands
/// layer prints them (see the Layers section of ARCHITECTURE.md).
pub(crate) fn print_warnings(warnings: impl IntoIterator<Item = String>) {
    for warning in warnings {
        eprintln!("warning: {warning}");
    }
}

/// Regenerate `issues/README.md`, and warn about issue files that could not
/// be read. Handlers call this rather than the store's `write_readme`, which
/// returns the warnings without printing them.
pub(crate) fn write_readme(ctx: &Context) -> Result<()> {
    print_warnings(readme::write_readme(&ctx.issues_dir, &ctx.config)?);
    Ok(())
}

/// The directory an issue with `area` and `status` belongs in, warning when
/// the area cannot serve as a directory name. Handlers call this rather than
/// [`Context::canonical_dir`], which returns the warnings without printing
/// them.
pub(crate) fn canonical_dir(ctx: &Context, area: &str, status: &str) -> PathBuf {
    let (dir, warnings) = ctx.canonical_dir(area, status);
    print_warnings(warnings);
    dir
}

/// Set `status` for a status transition (`done`, `pending`, `in-progress`,
/// `reopen`), and record when it happened (see [`set_status_and_times`]).
///
/// These commands must keep working on an issue whose frontmatter cannot be
/// edited as YAML (issue #232): the file is still moved to its new status
/// directory. In that case the content is returned unchanged with a warning,
/// since rewriting invalid YAML line by line would only leave it invalid.
pub(crate) fn set_status_for_transition(
    content: &str,
    path: &Path,
    status: Status,
    now: &str,
) -> String {
    match set_status_and_times(content, status, now) {
        Ok(updated) => updated,
        Err(e) => {
            print_warnings([format!(
                "{}: {e:#}; moving the file without updating its frontmatter",
                path.display()
            )]);
            content.to_string()
        }
    }
}

/// The current time as RFC 3339 with the local UTC offset, to the second
/// (e.g. `2026-12-18T14:03:00+09:00`).
///
/// The offset comes from the system time zone; when it cannot be found, the
/// time is written in UTC (`+00:00`).
pub(crate) fn now_rfc3339() -> String {
    jiff::ZonedDateTime::now()
        .strftime("%Y-%m-%dT%H:%M:%S%:z")
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn now_rfc3339_has_seconds_and_an_offset() {
        let now = now_rfc3339();
        let ts: jiff::Timestamp = now.parse().unwrap();
        assert_eq!(ts.subsec_nanosecond(), 0);
        assert_eq!(now.len(), "2026-12-18T09:00:00+09:00".len(), "{now}");
    }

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
