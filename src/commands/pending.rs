//! `renga pending` command handler.

use anyhow::Result;

use crate::{cli::PendingArgs, domain::issue::Status, store::Context};

use super::transition;

/// Run the pending command.
pub fn run(args: PendingArgs, ctx: &Context) -> Result<()> {
    transition::run_each(&args.ids, ctx, |id| {
        transition::move_active(id, ctx, Status::Pending)
    })
}
