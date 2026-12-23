#![deny(missing_docs)]

//! Renga — File-Based Issue Management.
//!
//! Renga is a command-line tool. As a library it exposes only [`run`], which
//! the `renga` binary calls. Everything else is internal and may change in
//! any release; tools that read issues should use `renga list --json` and
//! `renga show --json` instead.

/// CLI argument definitions.
mod cli;
/// Command handler modules.
mod commands;
/// Issues and the rules about them, with no side effects.
mod domain;
/// Where issues live on disk, and reading and writing them.
mod store;

use anyhow::Result;
use clap::{CommandFactory, Parser};

/// Parse CLI arguments and dispatch to the appropriate command handler.
pub fn run() -> Result<()> {
    let cli = cli::Cli::parse();
    let project_root = store::project::find_project_root();
    let config = store::config::Config::load(&project_root)?;
    let issues_dir = store::project::issues_dir(&project_root, &config);

    let ctx = store::Context {
        project_root,
        issues_dir,
        config,
    };

    match cli.command {
        cli::Command::Info => commands::info::run(&ctx),
        cli::Command::Init => commands::init::run(&ctx),
        cli::Command::Migrate => commands::migrate::run(&ctx),
        cli::Command::Create(args) => commands::create::run(args, &ctx),
        cli::Command::Done(args) => commands::done::run(args, &ctx),
        cli::Command::Pending(args) => commands::pending::run(args, &ctx),
        cli::Command::InProgress(args) => commands::in_progress::run(args, &ctx),
        cli::Command::Reopen(args) => commands::reopen::run(args, &ctx),
        cli::Command::List(args) => commands::list::run(args, &ctx),
        cli::Command::Show(args) => commands::show::run(args, &ctx),
        cli::Command::Edit(args) => commands::edit::run(args, &ctx),
        cli::Command::Update(args) => commands::update::run(args, &ctx),
        cli::Command::Validate(args) => commands::validate::run(args, &ctx),
        cli::Command::Help { command } => {
            let mut cmd = cli::Cli::command();
            match command.as_deref() {
                None => cmd.print_help()?,
                Some(name) => {
                    let sub = cmd
                        .get_subcommands()
                        .find(|s| s.get_name() == name)
                        .cloned();
                    match sub {
                        Some(mut s) => s.print_help()?,
                        None => {
                            eprintln!("error: unknown command: {name}");
                            std::process::exit(1);
                        }
                    }
                }
            }
            println!();
            Ok(())
        }
        cli::Command::Completions { shell } => commands::completions::run(shell),
        cli::Command::Complete { args } => commands::completions::complete(&args, &ctx),
    }
}
