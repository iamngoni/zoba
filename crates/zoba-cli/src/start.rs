//
//  Zoba
//  start.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Starts Zoba. Each system has its own way to open an app.

#[cfg_attr(target_os = "macos", path = "start/mac.rs")]
#[cfg_attr(target_os = "linux", path = "start/linux.rs")]
#[cfg_attr(windows, path = "start/windows.rs")]
mod system;

use std::{
    fs::{self, File},
    io,
    path::Path,
    process::{Command, Stdio},
    thread,
};

use zoba_engine::Places;

pub(crate) use self::system::Start;

/// How many minutes a Zoba without a window stays when nobody needs it.
const IDLE: &str = "10";

/// Starts a Zoba without a window, which goes on when this program is
/// gone.
fn serve(program: &Path, places: &Places) -> io::Result<()> {
    fs::create_dir_all(&places.data)?;
    let log = File::create(places.data.join("serve.log"))?;
    let mut serve = Command::new(program);
    serve
        .args(["serve", "--idle", IDLE])
        .stdin(Stdio::null())
        .stdout(log.try_clone()?)
        .stderr(log);
    // What stops an agent and everything it started doesn't stop this.
    system::apart(&mut serve);
    let mut child = serve.spawn()?;
    // Somebody has to take note when it ends.
    thread::Builder::new().spawn(move || child.wait())?;
    Ok(())
}
