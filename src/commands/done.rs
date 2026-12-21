//! `renga done` command handler.

use anyhow::Result;

use crate::{cli::DoneArgs, domain::issue::Status, store::Context};

use super::transition;

/// Run the done command.
pub fn run(args: DoneArgs, ctx: &Context) -> Result<()> {
    transition::run_each(&args.ids, ctx, |id| {
        transition::move_active(id, ctx, Status::Done)
    })
}
