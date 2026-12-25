//
//  Zoba
//  update.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! `zoba update`.

use std::{
    io::{IsTerminal as _, Write as _, stderr},
    ops::ControlFlow,
    process::ExitCode,
    thread,
    time::{Duration, Instant},
};

use zoba_engine::{Clock, Engine, EngineError, Places};
use zoba_mcp::{Asked, Door};
use zoba_update::{Progress, Updates, Version};

/// Where people get Zoba.
const DOWNLOAD: &str = "https://zoba.dev/download";

/// How long a Zoba without a window gets to save everything and go.
const TO_GO: Duration = Duration::from_secs(20);

/// Looks for a newer Zoba, and has it take the place of this one, unless
/// somebody only wants to know.
pub(crate) fn update(places: &Places, only_looks: bool) -> Result<ExitCode, String> {
    let updates = Updates::here(&places.data);
    updates.tidy();
    let newer = updates
        .look()
        .map_err(|why| format!("it can't tell whether there is a newer one: {why}"))?;
    let own = Version::OWN;
    let Some(newer) = newer else {
        println!("Zoba {own} is the newest");
        return Ok(ExitCode::SUCCESS);
    };
    let version = newer.version();
    println!("Zoba {version} is out, and this is {own}");
    println!("What is new: {}", newer.notes());
    if let Some(why) = newer.stuck() {
        println!("It can't take the place of this one by itself: {why}");
        println!("Get it from {DOWNLOAD}");
        return Ok(if only_looks {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        });
    }
    if only_looks {
        return Ok(ExitCode::SUCCESS);
    }
    // Nobody should wait for it to arrive and then hear that it can't come.
    drop(alone(places)?);
    let mut line = Line::new();
    let ready = updates.prepare(&newer, &mut |now| line.tell(now));
    line.end();
    let ready = ready.map_err(|why| why.to_string())?;
    let alone = alone(places)?;
    ready
        .put()
        .map_err(|why| format!("it can't take the place of this one: {why}"))?;
    drop(alone);
    updates.tidy();
    println!("Zoba is {version} now");
    Ok(ExitCode::SUCCESS)
}

/// Makes sure that no Zoba is at work, for as long as this is held. One that has
/// no window makes room, and agents start another when they need one.
fn alone(places: &Places) -> Result<Engine, String> {
    if matches!(Door::ask_to_stop(places), Ok(Some(Asked::Stays))) {
        return Err(
            "Zoba is open. Update it there, with \"Check for updates\" in its menu, or quit it \
             and run this again"
                .to_owned(),
        );
    }
    let until = Instant::now() + TO_GO;
    loop {
        match Engine::start(places.clone(), Clock::default()) {
            Err(EngineError::Running) if Instant::now() < until => {
                thread::sleep(Duration::from_millis(50));
            }
            done => return done.map_err(|error| error.to_string()),
        }
    }
}

/// Says how far a file has come, on one line that changes. Where nobody sits, it
/// says nothing.
struct Line {
    is_seen: bool,
    said: Option<String>,
}

impl Line {
    fn new() -> Self {
        Self {
            is_seen: stderr().is_terminal(),
            said: None,
        }
    }

    fn tell(&mut self, now: Progress) -> ControlFlow<()> {
        let words = Some(far(now));
        if self.is_seen && self.said != words {
            eprint!("\r{}   ", words.as_deref().unwrap_or_default());
            let _ = stderr().flush();
            self.said = words;
        }
        ControlFlow::Continue(())
    }

    fn end(&self) {
        if self.said.is_some() {
            eprintln!();
        }
    }
}

/// How far a file has come, in words.
fn far(now: Progress) -> String {
    let megabytes = |bytes: u64| bytes.div_ceil(1_000_000);
    match (now.percent(), now.all) {
        (Some(share), Some(all)) => format!("Fetching it: {share}% of {} MB", megabytes(all)),
        _ => format!("Fetching it: {} MB", megabytes(now.here)),
    }
}

#[cfg(test)]
#[path = "update_tests.rs"]
mod tests;
