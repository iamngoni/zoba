//
//  Zoba
//  settings.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What somebody has chosen, and what the window looked like when it was
//! closed. Both are kept in one small file next to the history.

use std::{
    fs, io,
    path::{Path, PathBuf},
    time::Duration,
};

use gpui_kit::{App, Global, Task};
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value as Json;
use zoba_panel::export::Choice;

use crate::look::Wanted;

/// Which program makes new pictures.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Painter {
    /// Codex, with the user's own account.
    #[default]
    Codex,
    /// Antigravity.
    Antigravity,
}

impl Painter {
    /// All of them.
    pub const ALL: [Self; 2] = [Self::Codex, Self::Antigravity];

    /// What it is called.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Codex => "Codex",
            Self::Antigravity => "Antigravity",
        }
    }
}

/// Everything that is kept.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Whether the window is light or dark.
    #[serde(deserialize_with = "or_usual")]
    pub look: Wanted,
    /// Which program makes new pictures.
    #[serde(deserialize_with = "or_usual")]
    pub painter: Painter,
    /// Where the window was: x, y, width and height.
    #[serde(deserialize_with = "or_usual")]
    pub window: Option<[f32; 4]>,
    /// The designs that were open, in the order of their tabs.
    #[serde(deserialize_with = "or_usual")]
    pub open: Vec<PathBuf>,
    /// The one that was in front.
    #[serde(deserialize_with = "or_usual")]
    pub front: usize,
    /// What was done last with the palette, the latest first.
    #[serde(deserialize_with = "or_usual")]
    pub done: Vec<String>,
    /// What somebody exported last, and how.
    #[serde(deserialize_with = "or_usual")]
    pub export: Choice,
    /// The folder that went to.
    #[serde(deserialize_with = "or_usual")]
    pub exports: Option<PathBuf>,
}

/// Something that can't be understood is as if it wasn't there, and doesn't
/// spoil the rest.
fn or_usual<'de, D, T>(from: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Default + serde::de::DeserializeOwned,
{
    let json = Json::deserialize(from)?;
    Ok(serde_json::from_value(json).unwrap_or_default())
}

impl Settings {
    /// What a file says, or what is usual where it says nothing.
    #[must_use]
    pub fn read(path: &Path) -> Self {
        let text = fs::read_to_string(path).unwrap_or_default();
        serde_json::from_str(&text).unwrap_or_default()
    }

    /// Writes the file. Whatever happens, it has either what it had or all of
    /// this in it.
    ///
    /// # Errors
    ///
    /// Says why it can't be written.
    pub fn write(&self, path: &Path) -> io::Result<()> {
        let text = serde_json::to_string_pretty(self)?;
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        let new = path.with_extension("new");
        fs::write(&new, text + "\n")?;
        fs::rename(new, path)
    }
}

/// How long it takes until a change is written. A window that is resized
/// changes them all the time.
const SOON: Duration = Duration::from_millis(400);

/// The settings, and where they are kept.
struct Kept {
    now: Settings,
    path: PathBuf,
    /// Writes them soon.
    writing: Option<Task<()>>,
}

impl Global for Kept {}

/// Reads the settings that are kept in a file, and keeps them there.
pub fn open(path: PathBuf, cx: &mut App) {
    let now = Settings::read(&path);
    cx.set_global(Kept {
        now,
        path,
        writing: None,
    });
}

/// The settings as they are now.
#[must_use]
pub fn of(cx: &App) -> Settings {
    cx.try_global::<Kept>()
        .map_or_default(|kept| kept.now.clone())
}

/// Changes them. Without a place to keep them, nothing happens.
pub fn change(cx: &mut App, change: impl FnOnce(&mut Settings)) {
    if !cx.has_global::<Kept>() {
        return;
    }
    let kept = cx.global_mut::<Kept>();
    let mut next = kept.now.clone();
    change(&mut next);
    if next == kept.now {
        return;
    }
    kept.now = next;
    let soon = cx.spawn(async move |cx| {
        cx.background_executor().timer(SOON).await;
        cx.update(flush);
    });
    cx.global_mut::<Kept>().writing = Some(soon);
}

/// Writes now what hasn't been written yet.
pub fn flush(cx: &mut App) {
    if !cx.has_global::<Kept>() {
        return;
    }
    let kept = cx.global_mut::<Kept>();
    if kept.writing.take().is_some() {
        // The next change writes them again, should this go wrong.
        drop(kept.now.write(&kept.path));
    }
}

#[cfg(test)]
#[path = "settings_tests.rs"]
mod tests;
