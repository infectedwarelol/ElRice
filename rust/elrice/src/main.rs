mod install;
mod json;
mod paths;
mod revert;
mod runner;
mod session;

use std::ffi::OsString;
use std::process::ExitCode;

use clap::{Parser, Subcommand};

use crate::paths::Paths;
use crate::runner::Runner;

#[derive(Parser)]
#[command(name = "elrice", version, about = "Install, revert and start the ElRice GNOME session")]
struct Cli {
    #[arg(long, global = true, help = "Print every command and file change instead of running it")]
    dry_run: bool,
    #[command(subcommand)]
    action: Action,
}

#[derive(Subcommand)]
enum Action {
    #[command(about = "Install packages, extensions, settings and the session entry")]
    Install,
    #[command(about = "Remove everything install added, except packages")]
    Revert,
    #[command(about = "Prepare the isolated config folder and exec gnome-session")]
    SessionStart {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        session_arguments: Vec<OsString>,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let runner = Runner::new(cli.dry_run);
    let result = Paths::from_environment().and_then(|paths| match cli.action {
        Action::Install => install::run(&runner, &paths),
        Action::Revert => revert::run(&runner, &paths),
        Action::SessionStart { session_arguments } => session::run(&runner, &paths, &session_arguments),
    });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("elrice: {error:#}");
            ExitCode::FAILURE
        }
    }
}
