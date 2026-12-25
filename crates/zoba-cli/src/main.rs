//
//  Zoba
//  main.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The `zoba` command.
//!
//! Agents start `zoba mcp`. The other commands are for people and scripts,
//! and use the same tools as agents do, through the Zoba that is running. When
//! none is, one is started.

mod ask;
mod command;
mod connect;
mod merge;
mod serve;
mod start;
mod update;

use std::{env, path::Path, process::ExitCode};

use clap::Parser as _;
use zoba_engine::Places;
use zoba_mcp::{Relay, project, serve_agent};

use crate::{
    command::{Cli, Command},
    start::Start,
};

/// Gives Zoba another home folder, for trying things out without touching
/// anything of the user's.
const HOME: &str = "ZOBA_HOME";

fn main() -> ExitCode {
    // It may have been started to become the browser that reads web pages.
    zoba_web::stand_in();
    match run(Cli::parse().command) {
        Ok(code) => code,
        Err(why) => {
            eprintln!("zoba: {why}");
            ExitCode::FAILURE
        }
    }
}

fn run(command: Command) -> Result<ExitCode, String> {
    let said = |error: std::io::Error| error.to_string();
    match command {
        Command::Mcp => {
            let own = env::var_os("CLAUDE_PROJECT_DIR").map(Into::into);
            let home = env::home_dir().unwrap_or_default();
            let folder = project(own, env::current_dir().ok(), &home);
            serve_agent(relay(folder.as_deref())?).map_err(said)?;
        }
        Command::Serve { idle } => {
            serve::serve(places()?, idle).map_err(|error| error.to_string())?;
        }
        Command::Open { files } => Start::here()
            .and_then(|start| start.open(&files))
            .map_err(said)?,
        Command::Connect { agents } => return connect::connect(&agents).map_err(said),
        Command::Update { check } => return update::update(&places()?, check),
        Command::Merge { base, ours, theirs } => return merge::merge(&base, &ours, &theirs),
        other => return ask::ask(&relay(None)?, other),
    }
    Ok(ExitCode::SUCCESS)
}

/// The way to the Zoba that is running, or to one that is started then.
fn relay(folder: Option<&Path>) -> Result<Relay, String> {
    let places = places()?;
    let own = places.clone();
    let start = move || {
        let start = Start::here()?;
        let is_elsewhere = env::var_os(HOME).is_some();
        let start = if is_elsewhere {
            start.without_app()
        } else {
            start
        };
        start.behind(&own)
    };
    Ok(Relay::new(&places, folder.map(Path::to_owned), start))
}

/// Where Zoba keeps its things.
fn places() -> Result<Places, String> {
    let other = env::var_os(HOME);
    let own = other.map(|home| Places::in_home(Path::new(&home)));
    own.or_else(Places::of_user)
        .ok_or_else(|| "this user has no home folder".to_owned())
}
