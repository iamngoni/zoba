//
//  Zoba
//  ready.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What snippets take from Zoba's library: looks, and shaders and scripts that
//! are ready to use.
//!
//! `zoba:paper` where an asset's ID goes brings that shader into the design.
//! From then on it belongs to the design, like one somebody wrote for it.

use serde_json::{Value as Json, json};
use zoba_doc::{Draft, did_you_mean};
use zoba_file::{Color, JsonMap, Key, Path, Value, alias};
use zoba_library::{Look, Ready, Sort};

use super::host::{Given, Hands, nothing_left};
use crate::args::Answer;

/// What stands in front of the name of something ready-made.
const MARK: &str = "zoba:";

/// The ready-made shader or script a text such as `zoba:paper` names. `None`
/// for any other text.
pub(crate) fn ready(text: &str) -> Option<Answer<&'static Ready>> {
    let name = text.trim().strip_prefix(MARK)?;
    Some(Ready::named(name).ok_or_else(|| {
        let hint = Ready::meant(name);
        let end = if hint.ends_with('?') { "" } else { "." };
        format!(
            "there is no `{MARK}{name}`{hint}{end} The guides `shaders` and `scripts` list all \
             there are"
        )
    }))
}

/// A look by its name, or what else there is.
pub(crate) fn look(name: &str) -> Answer<&'static Look> {
    Look::named(name).ok_or_else(|| {
        let names: Vec<&str> = Look::all().iter().map(|look| look.name).collect();
        let hint = did_you_mean(name, names.iter().copied());
        let end = if hint.is_empty() { "." } else { "" };
        format!(
            "there is no look `{name}`{hint}{end} There are {}",
            names.join(", ")
        )
    })
}

/// A colour as people write it.
pub(crate) fn color(text: &str) -> Answer<Color> {
    let color = text.trim().parse();
    color.map_err(|_| format!("`accent` takes a colour such as \"#7A1535\", not \"{text}\""))
}

/// How a name is used, by the key it stands under.
#[derive(Clone, Copy, PartialEq)]
enum As {
    /// The ID itself.
    Asset,
    /// All of a paint.
    Paint,
    /// All of an effect.
    Effect,
    /// Words, which are left alone.
    Words,
}

impl As {
    fn under(key: &str) -> Self {
        match alias(key).unwrap_or(key) {
            "asset" => Self::Asset,
            "fill" | "paint" | "stroke" => Self::Paint,
            "effects" => Self::Effect,
            _ => Self::Words,
        }
    }

    fn json(self, id: &str) -> Json {
        match self {
            Self::Asset | Self::Words => json!(id),
            Self::Paint => json!({"paint": "shader", "asset": id}),
            Self::Effect => json!({"effect": "shader", "asset": id}),
        }
    }
}

/// Puts the IDs of ready-made shaders and scripts in the place of their names.
/// `keep` gets each one that is used.
fn put_in(json: &mut Json, used: As, keep: &mut dyn FnMut(&Ready) -> String) -> Answer<()> {
    match json {
        Json::String(text) if used != As::Words => {
            let Some(ready) = ready(text) else {
                return Ok(());
            };
            let ready = ready?;
            if ready.sort == Sort::Script && used != As::Asset {
                return Err(format!(
                    "`{MARK}{name}` draws layers, so it is a layer: {{type: \"script\", asset: \
                     \"{MARK}{name}\", w: 400, h: 240}}",
                    name = ready.name
                ));
            }
            *json = used.json(&keep(ready));
            Ok(())
        }
        Json::Array(all) => all.iter_mut().try_for_each(|one| put_in(one, used, keep)),
        Json::Object(map) => {
            refuse_mixed(map)?;
            map.iter_mut().try_for_each(|(key, value)| {
                // What is in an object is said by its own keys.
                let used = if value.is_string() || value.is_array() {
                    As::under(key)
                } else {
                    As::Words
                };
                put_in(value, used, keep)
            })
        }
        _ => Ok(()),
    }
}

/// Refuses a shader as a layer and a script as a colour, with what to do.
fn refuse_mixed(map: &JsonMap) -> Answer<()> {
    let word = |key: &str| map.get(key).and_then(Json::as_str);
    let Some(Ok(ready)) = word("asset").and_then(ready) else {
        return Ok(());
    };
    let (name, is_script) = (ready.name, ready.sort == Sort::Script);
    if word("type") == Some("script") && !is_script {
        return Err(format!(
            "`{MARK}{name}` is a shader, so it is a fill: {{type: \"rect\", w: 400, h: 240, fill: \
             {{paint: \"shader\", asset: \"{MARK}{name}\"}}}}"
        ));
    }
    let is_painted = word("paint") == Some("shader") || word("effect") == Some("shader");
    if is_painted && is_script {
        return Err(format!(
            "`{MARK}{name}` draws layers, so it is a layer: {{type: \"script\", asset: \
             \"{MARK}{name}\", w: 400, h: 240}}"
        ));
    }
    Ok(())
}

/// Brings what a layer names from the library into the design.
fn stock(draft: &mut Draft, json: &mut Json) -> Answer<()> {
    put_in(json, As::Words, &mut |ready| {
        draft.add_asset(ready.asset()).as_str().to_owned()
    })
}

impl Hands<'_> {
    /// The next layer a function was called with, with all it needs from the
    /// library and stand-ins for the pictures it wants. `is_new` is whether it
    /// is a whole layer, and not what changes about one.
    pub(super) fn stocked(&mut self, given: &mut Given, is_new: bool) -> Answer<JsonMap> {
        let mut layer = given.map()?;
        self.stand_in(&mut layer, is_new)?;
        let mut json = Json::Object(layer);
        stock(&mut self.draft, &mut json)?;
        match json {
            Json::Object(map) => Ok(map),
            _ => Ok(JsonMap::new()),
        }
    }

    /// Leaves what a script layer is given as it is, except for what an update
    /// names. `null` goes back to what the script says itself.
    pub(super) fn keep_inputs(&self, path: &Path, keys: &mut JsonMap) {
        if !keys.contains_key("inputs") {
            return;
        }
        let Ok(part) = self.draft.part(path) else {
            return;
        };
        let now = |key: Key| part.layer.get(key).map(Value::to_json);
        // Another script takes other things.
        let is_same = keys
            .get("asset")
            .is_none_or(|new| now(Key::Asset).as_ref() == Some(new));
        let Some(Json::Object(new)) = keys.get_mut("inputs") else {
            return;
        };
        let old = match now(Key::Inputs) {
            Some(Json::Object(old)) if is_same => old,
            _ => JsonMap::new(),
        };
        let kept = old.into_iter().filter(|(name, _)| !new.contains_key(name));
        let kept: Vec<_> = kept.collect();
        new.extend(kept);
        new.retain(|_, value| !value.is_null());
    }

    /// Gives the design a look.
    pub(super) fn use_style(&mut self, mut given: Given) -> Answer<Json> {
        let name = given.text("the look's name, such as \"ledger\",")?;
        let look = look(&name)?;
        let mut options = given.options()?;
        let accent = options.text(&["accent", "color", "colour"])?;
        let accent = accent.map(|text| color(&text)).transpose()?;
        let replaces = options.flag(&["replace", "overwrite"])?.unwrap_or(false);
        nothing_left(&options, "useStyle", "accent and replace")?;
        let names = look
            .dress(&mut self.draft, accent, replaces)
            .map_err(|error| {
                format!(
                    "{}. Keep them and use those, or set them all anew with useStyle(\"{}\", \
                     {{replace: true}})",
                    error.what, look.name
                )
            })?;
        Ok(json!(names))
    }
}

#[cfg(test)]
#[path = "ready_tests.rs"]
mod tests;
