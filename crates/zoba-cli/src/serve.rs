//
//  Zoba
//  serve.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! A Zoba without a window.

use std::{io, thread, time::Duration};

use signal_hook::{
    consts::{SIGHUP, SIGINT, SIGTERM},
    iterator::Signals,
};
use thiserror::Error;
use zoba_engine::{Clock, Engine, EngineError, Places};
use zoba_mcp::{Desk, Door};
use zoba_view::Studio;

/// Why it can't work.
#[derive(Debug, Error)]
pub(crate) enum CantServe {
    #[error("it can't start: {0}")]
    Engine(EngineError),
    #[error("it can't draw: {0}")]
    Studio(String),
    #[error("agents can't come in: {0}")]
    Door(#[from] io::Error),
}

/// Looks after designs until it is told to stop, the window opens, or nobody
/// has needed it for some minutes.
pub(crate) fn serve(places: Places, idle: Option<u64>) -> Result<(), CantServe> {
    let fonts = places.fonts();
    let engine = match Engine::start(places, Clock::default()) {
        Ok(engine) => engine,
        Err(EngineError::Running) => {
            // Two agents may have started one at the same time.
            println!("Zoba is running already");
            return Ok(());
        }
        Err(error) => return Err(CantServe::Engine(error)),
    };
    let studio = Studio::open(fonts).map_err(|error| CantServe::Studio(error.to_string()))?;
    let desk = Desk::new(engine, studio);
    let door = Door::open(&desk, desk.engine().places())?;
    let mut signals = Signals::new([SIGHUP, SIGINT, SIGTERM])?;
    let stop = door.stopper();
    thread::Builder::new().spawn(move || {
        for _ in signals.forever() {
            stop();
        }
    })?;
    println!("Agents can come in through {}", door.path().display());
    door.wait(idle.map(|minutes| Duration::from_secs(minutes * 60)));
    drop(door);
    for (path, trouble) in desk.engine().shut_down() {
        eprintln!("{}: {trouble}", path.display());
    }
    println!("Stopped");
    Ok(())
}
