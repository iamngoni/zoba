//
//  Zoba
//  update.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! `zoba update`.

use std::{
    io::{IsTerminal as _, Write, stderr, stdout},
    ops::ControlFlow,
    process::ExitCode,
    thread,
    time::{Duration, Instant},
};

use zoba_engine::{Clock, Engine, EngineError, Places};
use zoba_mcp::{Asked, Door};
use zoba_update::{CantUpdate, News, Progress, Stuck, Updates, Version};

/// Where people get Zoba.
const DOWNLOAD: &str = "https://zoba.dev/download";

/// How long a Zoba without a window gets to save everything and go.
const TO_GO: Duration = Duration::from_secs(20);

/// Looks for a newer Zoba, and has it take the place of this one, unless
/// somebody only wants to know.
pub(crate) fn update(places: &Places, only_looks: bool) -> Result<ExitCode, String> {
    let updates = Updates::here(&places.data);
    bring(&updates, places, only_looks, &mut stdout())
}

/// The same for any Zoba, which says what it does.
fn bring(
    updates: &Updates,
    places: &Places,
    only_looks: bool,
    out: &mut dyn Write,
) -> Result<ExitCode, String> {
    let mut say = |line: String| writeln!(out, "{line}").map_err(|why| why.to_string());
    updates.tidy();
    let newer = updates
        .look()
        .map_err(|why| format!("it can't tell whether there is a newer one: {why}"))?;
    let own = Version::OWN;
    let Some(newer) = newer else {
        say(format!("Zoba {own} is the newest"))?;
        return Ok(ExitCode::SUCCESS);
    };
    let version = newer.version();
    say(format!("Zoba {version} is out, and this is {own}"))?;
    for line in what_is_new(newer.news()) {
        say(line)?;
    }
    if let Some(why) = newer.stuck() {
        say(format!(
            "It can't take the place of this one by itself: {why}"
        ))?;
        say(format!("Get it from {DOWNLOAD}"))?;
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
    let ready = ready.map_err(|why| match why {
        CantUpdate::Unfit(why) => Stuck::Unfit(version, why).to_string(),
        why => why.to_string(),
    })?;
    let alone = alone(places)?;
    ready
        .put()
        .map_err(|why| format!("it can't take the place of this one: {why}"))?;
    drop(alone);
    updates.tidy();
    say(format!("Zoba is {version} now"))?;
    Ok(ExitCode::SUCCESS)
}

/// What is new since this Zoba, a line for each thing.
fn what_is_new(news: &[News]) -> Vec<String> {
    let mut lines = Vec::new();
    for own in news.iter().filter(|own| own.version > Version::OWN) {
        lines.push(format!("\nNew in {}: {}", own.version, own.about));
        for item in own.parts().iter().flat_map(|(_, items)| *items) {
            lines.push(format!("- {}. {}", item.title, item.words));
        }
    }
    if !lines.is_empty() {
        lines.push(String::new());
    }
    lines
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
