//
//  Zoba
//  connect.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! `zoba connect`.

use std::{
    env, io,
    path::{Path, PathBuf},
    process::ExitCode,
};

use zoba_mcp::connect::{Known, by_hand, find};

/// Tells agents about Zoba, or all that are installed when none is named.
pub(crate) fn connect(names: &[String]) -> io::Result<ExitCode> {
    let path = env::var_os("PATH").unwrap_or_default();
    let folders: Vec<_> = env::split_paths(&path).collect();
    let (mut kinds, mut unknown) = (Vec::new(), Vec::new());
    for name in names {
        match Known::named(name) {
            Some(kind) => kinds.push(*kind),
            None => unknown.push(name.as_str()),
        }
    }
    if names.is_empty() {
        let here = Known::ALL.into_iter().filter(|own| own.is_in(&folders));
        kinds = here.collect();
    }
    let own = own_path(&folders)?;
    let mut code = ExitCode::SUCCESS;
    for kind in kinds {
        let (is_done, line) = match kind.add(&own, &path) {
            Ok(None) => (true, format!("{}: connected", kind.title)),
            Ok(Some(why)) => (false, format!("{}: {why}", kind.title)),
            Err(error) => (false, format!("{}: {error}", kind.title)),
        };
        if !is_done {
            code = ExitCode::FAILURE;
        }
        println!("{line}");
    }
    if !unknown.is_empty() {
        code = ExitCode::FAILURE;
        println!(
            "There is no way yet to connect {} by itself.",
            unknown.join(" or ")
        );
    }
    println!("\n{}", others(&own));
    Ok(code)
}

fn others(own: &Path) -> String {
    format!(
        "Any other agent that speaks MCP can use Zoba. Most take this in their settings:\n{}",
        by_hand(own)
    )
}

/// The path to this program that stays right when Zoba is updated: a link to
/// it that is found by its name, if there is one.
fn own_path(folders: &[PathBuf]) -> io::Result<PathBuf> {
    // What came out of an `AppImage` is somewhere else the next time.
    #[cfg(target_os = "linux")]
    if let Some(image) = zoba_linux::own_image() {
        return Ok(image);
    }
    let own = env::current_exe()?;
    let is_same = |path: &PathBuf| {
        path.canonicalize()
            .is_ok_and(|there| own.canonicalize().is_ok_and(|own| own == there))
    };
    Ok(find("zoba", folders).filter(is_same).unwrap_or(own))
}

#[cfg(test)]
#[path = "connect_tests.rs"]
mod tests;
