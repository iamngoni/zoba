//
//  Zoba
//  programs.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Finds programs the way a command line does.

use std::{
    collections::HashSet,
    env,
    ffi::{OsStr, OsString},
    os::windows::ffi::{OsStrExt as _, OsStringExt as _},
    path::PathBuf,
};

use windows::{
    Win32::System::{
        Environment::ExpandEnvironmentStringsW,
        Registry::{
            HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_NOEXPAND, RRF_RT_REG_EXPAND_SZ,
            RRF_RT_REG_SZ, RegGetValueW,
        },
    },
    core::{PCWSTR, w},
};

/// The endings of what can be started, the best one first. A script such as
/// `codex.ps1` can't be, and what has no ending is for other systems.
const ENDINGS: [&str; 4] = ["exe", "com", "cmd", "bat"];

/// Finds a program by its name in some folders.
#[must_use]
pub fn find(program: &str, folders: &[PathBuf]) -> Option<PathBuf> {
    let is_whole = ENDINGS.iter().any(|ending| {
        let own = program.rsplit_once('.');
        own.is_some_and(|(_, own)| own.eq_ignore_ascii_case(ending))
    });
    let names: Vec<_> = if is_whole {
        vec![program.to_owned()]
    } else {
        let names = ENDINGS.iter();
        names.map(|ending| format!("{program}.{ending}")).collect()
    };
    let paths = folders
        .iter()
        .flat_map(|folder| names.iter().map(|name| folder.join(name)));
    paths.into_iter().find(|path| path.is_file())
}

/// Where a command line that the user opens now finds programs. A program
/// only knows how that was when it was started, and what was installed since
/// is not in there.
#[must_use]
pub fn path_of_user() -> OsString {
    let all = [
        value(
            HKEY_LOCAL_MACHINE,
            w!(r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment"),
        ),
        value(HKEY_CURRENT_USER, w!("Environment")),
        env::var_os("PATH"),
    ];
    joined(all.into_iter().flatten())
}

/// All folders once, in the order they come.
fn joined(all: impl Iterator<Item = OsString>) -> OsString {
    let mut seen = HashSet::new();
    let mut path = OsString::new();
    for own in all {
        for folder in env::split_paths(&own) {
            let folder = folder.into_os_string();
            // One with this in it can't be written down.
            let is_odd = folder.is_empty() || folder.as_encoded_bytes().contains(&b'"');
            if is_odd || !seen.insert(folder.to_ascii_lowercase()) {
                continue;
            }
            if !path.is_empty() {
                path.push(";");
            }
            // Only this mark makes it one folder.
            if folder.as_encoded_bytes().contains(&b';') {
                path.push("\"");
                path.push(&folder);
                path.push("\"");
            } else {
                path.push(&folder);
            }
        }
    }
    path
}

/// The PATH that is written down there, with the names in it filled in.
fn value(root: HKEY, key: PCWSTR) -> Option<OsString> {
    let how = RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ | RRF_NOEXPAND;
    let mut long = 0;
    // SAFETY: the names end with a zero, and only the length is wanted.
    let asked =
        unsafe { RegGetValueW(root, key, w!("Path"), how, None, None, Some(&raw mut long)) };
    asked.ok().ok()?;
    // It may grow in the meantime. Then there is none this once.
    let mut text = vec![0_u16; usize::try_from(long).ok()?.div_ceil(2)];
    // SAFETY: there is room for as much as it says.
    let asked = unsafe {
        RegGetValueW(
            root,
            key,
            w!("Path"),
            how,
            None,
            Some(text.as_mut_ptr().cast()),
            Some(&raw mut long),
        )
    };
    asked.ok().ok()?;
    let end = text.iter().position(|own| *own == 0)?;
    filled(&OsString::from_wide(&text[..end]))
}

/// Fills in names such as `%USERPROFILE%`.
fn filled(text: &OsStr) -> Option<OsString> {
    let text: Vec<u16> = text.encode_wide().chain([0]).collect();
    // SAFETY: the text ends with a zero.
    let long = unsafe { ExpandEnvironmentStringsW(PCWSTR(text.as_ptr()), None) };
    let mut whole = vec![0; usize::try_from(long).ok()?];
    // SAFETY: the same, and there is as much room as it says.
    let long = unsafe { ExpandEnvironmentStringsW(PCWSTR(text.as_ptr()), Some(&mut whole)) };
    let long = usize::try_from(long).ok()?.checked_sub(1)?;
    Some(OsString::from_wide(whole.get(..long)?))
}

#[cfg(test)]
#[path = "programs_tests.rs"]
mod tests;
