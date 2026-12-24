//
//  Zoba
//  start.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Starts Zoba.

use std::{
    env,
    fs::{self, File},
    io,
    os::unix::process::CommandExt as _,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
};

use zoba_engine::Places;

/// Gives Zoba another home folder.
pub(crate) const HOME: &str = "ZOBA_HOME";

/// How many minutes a Zoba without a window stays when nobody needs it.
const IDLE: &str = "10";

/// The app that a program belongs to, or one that is installed.
fn app(program: &Path, homes: &[PathBuf]) -> Option<PathBuf> {
    let own = program.ancestors();
    let mut own = own.filter(|path| path.extension().is_some_and(|ending| ending == "app"));
    let installed = homes.iter().map(|home| home.join("Applications/Zoba.app"));
    own.next()
        .map(Path::to_owned)
        .or_else(|| installed.into_iter().find(|app| app.is_dir()))
}

fn find_app() -> io::Result<Option<PathBuf>> {
    let program = fs::canonicalize(env::current_exe()?)?;
    let homes: Vec<_> = env::home_dir().into_iter().chain(["/".into()]).collect();
    Ok(app(&program, &homes))
}

/// Starts Zoba for an agent, out of the way: the window stays hidden, and
/// whatever the user is busy with stays in front. Without the app, one that
/// has no window does the work.
pub(crate) fn behind(places: &Places) -> io::Result<()> {
    // The app knows nothing of another home.
    let app = find_app()?.filter(|_| env::var_os(HOME).is_none());
    let Some(app) = app else {
        return serve(places);
    };
    let mut open = Command::new("/usr/bin/open");
    open.args(["-g", "-j"]).arg(app);
    finish(&mut open)
}

/// Starts a Zoba without a window, which goes on when this program is gone.
fn serve(places: &Places) -> io::Result<()> {
    fs::create_dir_all(&places.data)?;
    let log = File::create(places.data.join("serve.log"))?;
    let mut child = Command::new(env::current_exe()?)
        .args(["serve", "--idle", IDLE])
        .stdin(Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log)
        // What stops an agent and everything it started doesn't stop this.
        .process_group(0)
        .spawn()?;
    // Somebody has to take note when it ends.
    thread::Builder::new().spawn(move || child.wait())?;
    Ok(())
}

/// Opens designs in the window, in front of everything.
pub(crate) fn open(files: &[PathBuf]) -> io::Result<()> {
    let app = find_app()?.ok_or_else(|| {
        io::Error::other("Zoba.app isn't installed. Put it in the Applications folder")
    })?;
    let mut open = Command::new("/usr/bin/open");
    open.arg("-a").arg(app).args(files);
    finish(&mut open)
}

fn finish(command: &mut Command) -> io::Result<()> {
    let done = command.stdin(Stdio::null()).output()?;
    if done.status.success() {
        return Ok(());
    }
    let why = String::from_utf8_lossy(&done.stderr);
    Err(io::Error::other(why.trim().to_owned()))
}

#[cfg(test)]
#[path = "start_tests.rs"]
mod tests;
