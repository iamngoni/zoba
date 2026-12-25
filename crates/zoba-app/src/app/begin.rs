//
//  Zoba
//  begin.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! From the click on its icon to the window.

use std::{
    env,
    ffi::OsString,
    path::{Path as FilePath, PathBuf},
    process::ExitCode,
    thread,
    time::{Duration, Instant},
};

use futures::channel::mpsc::UnboundedSender;
use gpui_kit::App;
use zoba_draw::learn_numbers;
use zoba_engine::{Clock, Engine, EngineError, Places, real};
use zoba_mcp::{
    Desk, Door,
    connect::{path_of_shell, usual_shell},
};
use zoba_view::Studio;

use super::{News, news, open, start, system, watch_fonts};
use crate::{
    assets::Shelf,
    connect::Ways,
    keys, look, settings,
    ui::swatch::Swatches,
    updates,
    window::{Drawn, files::paths_of},
};

/// Starts Zoba for an agent: whatever the user is busy with stays in front.
const BEHIND: &str = "--behind";
/// Gives Zoba another home folder, for trying things out without touching
/// anything of the user's.
const HOME: &str = "ZOBA_HOME";
/// How long a Zoba without a window gets to save everything and go.
const TO_GO: Duration = Duration::from_secs(10);
/// How long the user's shell gets to say where programs are.
const TO_SAY: Duration = Duration::from_secs(10);

/// What Zoba was started with.
#[derive(Debug, Default, PartialEq, Eq)]
struct Given {
    is_behind: bool,
    files: Vec<PathBuf>,
}

impl Given {
    fn read(args: impl Iterator<Item = OsString>) -> Self {
        let mut own = Self::default();
        for arg in args {
            if arg == BEHIND {
                own.is_behind = true;
            } else if !arg.as_encoded_bytes().starts_with(b"-") {
                own.files.push(arg.into());
            }
        }
        own
    }
}

/// Runs Zoba until somebody leaves it.
pub fn run() -> ExitCode {
    learn_numbers();
    let given = Given::read(env::args_os().skip(1));
    let other = env::var_os(HOME).map(|home| Places::in_home(FilePath::new(&home)));
    let Some(places) = other.or_else(Places::of_user) else {
        sorry("This user has no home folder.", given.is_behind);
        return ExitCode::FAILURE;
    };
    if system::HANDS_OVER && !given.is_behind && hand_over(&places, &given.files) {
        return ExitCode::SUCCESS;
    }
    #[cfg(target_os = "linux")]
    let screen = match system::screen() {
        Ok(screen) => screen,
        Err(why) => {
            // Nor is there anything to show a box on.
            eprintln!("Zoba can't open its window: {why}.");
            return ExitCode::FAILURE;
        }
    };
    let studio = match Studio::open(places.fonts()) {
        Ok(studio) => studio,
        Err(error) => {
            sorry(&format!("It can't draw: {error}."), given.is_behind);
            return ExitCode::FAILURE;
        }
    };
    let (tell, told) = news();
    let shelf = Shelf::new(studio.stock().fonts.clone());
    let app = gpui_kit::application().with_assets(shelf);
    #[cfg(target_os = "linux")]
    let app = app.with_windowing(screen);
    let own = tell.clone();
    app.on_open_urls(move |urls| drop(own.unbounded_send(News::Open(paths_of(&urls)))));
    let own = tell.clone();
    app.on_reopen(move |_| drop(own.unbounded_send(News::Show)));
    app.run(move |cx| {
        let is_behind = given.is_behind;
        match desk(&places, studio) {
            Ok((desk, door)) => {
                let own = tell.clone();
                door.open_with(move |files| {
                    let news = if files.is_empty() {
                        News::Show
                    } else {
                        News::Open(files)
                    };
                    drop(own.unbounded_send(news));
                });
                prepare(&desk, cx);
                drop(watch_fonts(&desk, tell.clone()));
                find_ways(tell.clone());
                #[cfg(target_os = "linux")]
                crate::sampler::ask();
                start(&desk, Some(door), Drawn::Live, (tell, told), cx);
                updates::start(&desk, cx);
                if !is_behind {
                    cx.activate(true);
                }
                open(!is_behind, given.files, cx);
                if !is_behind {
                    updates::greet(cx);
                }
            }
            Err(why) => {
                sorry(&why, is_behind);
                cx.quit();
            }
        }
    });
    ExitCode::SUCCESS
}

/// Hands files to the Zoba that is running, if there is one with a window.
fn hand_over(places: &Places, files: &[PathBuf]) -> bool {
    // It isn't in the folder these were typed in.
    let whole = |file: &PathBuf| std::path::absolute(file).unwrap_or_else(|_| file.clone());
    system::make_way();
    Door::hand_over(places, files.iter().map(whole).collect()).unwrap_or(false)
}

/// Everything a window needs before it opens.
pub(crate) fn prepare(desk: &Desk, cx: &mut App) {
    gpui_kit::init(cx);
    crate::ui::init(cx);
    keys::init(cx);
    let places = desk.engine().places();
    settings::open(places.data.join("settings.json"), cx);
    look::wear(settings::of(cx).look, cx.window_appearance(), cx);
    cx.set_global(Swatches::new(desk.studio().stock()));
}

/// Takes over the designs, and lets agents in.
fn desk(places: &Places, studio: Studio) -> Result<(Desk, Door), String> {
    let engine = engine(places).map_err(|error| match error {
        EngineError::Running => "It is running already.".to_owned(),
        error => format!("{error}."),
    })?;
    let desk = Desk::new(engine, studio);
    let door =
        Door::open(&desk, places).map_err(|error| format!("Agents can't come in: {error}."))?;
    Ok((desk, door))
}

/// A Zoba without a window makes room for this one, and its agents come here.
fn engine(places: &Places) -> Result<Engine, EngineError> {
    let until = Instant::now() + TO_GO;
    // Without anybody there, nobody has to go.
    drop(Door::ask_to_stop(places));
    loop {
        match Engine::start(places.clone(), Clock::default()) {
            Err(EngineError::Running) if Instant::now() < until => {
                thread::sleep(Duration::from_millis(50));
            }
            done => return done,
        }
    }
}

/// Finds out how agents are told about Zoba, which takes a moment because
/// only the user's shell knows where they are.
fn find_ways(tell: UnboundedSender<News>) {
    // Without this, the start screen says nothing about agents.
    drop(thread::Builder::new().spawn(move || {
        let (Some(command), Some(home)) = (command(), env::home_dir()) else {
            return;
        };
        let shell = env::var_os("SHELL").unwrap_or_else(usual_shell);
        let path = path_of_shell(&shell, TO_SAY).unwrap_or_else(|| usual_path(&home));
        drop(tell.unbounded_send(News::Ways(Ways {
            command,
            path,
            home,
        })));
    }));
}

/// Where programs usually are.
fn usual_path(home: &FilePath) -> OsString {
    let usual = system::usual_folders(home);
    let now = env::var_os("PATH").unwrap_or_default();
    let all = usual.into_iter().chain(env::split_paths(&now));
    env::join_paths(all).unwrap_or(now)
}

/// The `zoba` command that came with this app.
fn command() -> Option<PathBuf> {
    // An `AppImage` is both, and what came out of it is somewhere else the next
    // time.
    #[cfg(target_os = "linux")]
    if let Some(image) = zoba_linux::own_image() {
        return Some(image);
    }
    let own = real(&env::current_exe().ok()?).ok()?;
    command_beside(&own)
}

fn command_beside(own: &FilePath) -> Option<PathBuf> {
    let places = system::commands_beside(own.parent()?);
    // On a Mac `Zoba` and `zoba` are the same file.
    let is_other = |path: &PathBuf| path.is_file() && real(path).ok().as_deref() != Some(own);
    places.into_iter().find(is_other)
}

/// Says why Zoba can't start. When it was started for an agent, that hears
/// it, and nobody is disturbed.
fn sorry(why: &str, is_behind: bool) {
    eprintln!("Zoba can't start. {why}");
    if !is_behind {
        system::alert("Zoba can't start", why);
    }
}

#[cfg(test)]
#[path = "begin_tests.rs"]
mod tests;
