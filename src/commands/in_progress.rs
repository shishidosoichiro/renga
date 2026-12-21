//! `renga in-progress` command handler.

use anyhow::Result;

use crate::{cli::InProgressArgs, domain::issue::Status, store::Context};

use super::transition;

/// Run the in-progress command.
pub fn run(args: InProgressArgs, ctx: &Context) -> Result<()> {
    transition::run_each(&args.ids, ctx, |id| {
        transition::move_active(id, ctx, Status::InProgress)
    })
}
