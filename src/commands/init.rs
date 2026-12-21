//! `renga init` handler.

use anyhow::Result;

use crate::store::Context;

/// Run `renga init`: create the issues directory structure in the current project.
pub fn run(ctx: &Context) -> Result<()> {
    if ctx.has_status_dirs() {
        println!("{} already initialized", ctx.issues_dir.display());
        return Ok(());
    }
    ctx.create_status_dirs()?;
    println!("Initialized {}", ctx.issues_dir.display());
    Ok(())
}
