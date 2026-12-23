//
//  Zoba
//  upgrade.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Turns what older versions of Pen wrote into what the newest one writes, so
//! the rest only has to know one way.

use serde_json::{Value as Json, json};
use zoba_file::JsonMap;

/// The newest names for a node's type and keys. The type is empty for changes
/// to a part, whose type isn't known yet.
pub(crate) fn upgrade(kind: String, mut keys: JsonMap) -> (String, JsonMap) {
    let kind = match kind.as_str() {
        "icon_font" => "icon".to_owned(),
        // Notes for agents used to be of three kinds.
        "prompt" | "context" => "note".to_owned(),
        "rect" => "rectangle".to_owned(),
        _ => kind,
    };
    for (old, new) in [
        ("iconFontFamily", "library"),
        ("iconFontName", "icon"),
        ("effects", "effect"),
    ] {
        if let Some(value) = keys.shift_remove(old) {
            keys.entry(new).or_insert(value);
        }
    }
    stroke(&mut keys);
    if kind == "line" {
        line(&mut keys);
        return ("path".to_owned(), keys);
    }
    (kind, keys)
}

/// A stroke used to be one object that held its thickness and paint.
fn stroke(keys: &mut JsonMap) {
    let is_old = |stroke: &JsonMap| {
        !stroke.contains_key("type")
            && ["thickness", "align", "fill", "cap", "join", "dashPattern"]
                .iter()
                .any(|key| stroke.contains_key(*key))
    };
    match keys.get("stroke") {
        Some(Json::Object(stroke)) if is_old(stroke) => {}
        _ => return,
    }
    let Some(Json::Object(mut stroke)) = keys.shift_remove("stroke") else {
        return;
    };
    for (old, new) in [
        ("fill", "stroke"),
        ("thickness", "strokeWidth"),
        ("align", "strokeAlignment"),
        ("cap", "strokeLinecap"),
        ("join", "strokeLinejoin"),
        ("dashPattern", "strokeDash"),
    ] {
        if let Some(value) = stroke.shift_remove(old) {
            keys.insert(new.to_owned(), value);
        }
    }
    let align = match keys.get("strokeAlignment").and_then(Json::as_str) {
        Some("inside") => "inner",
        Some("outside") => "outer",
        _ => return,
    };
    keys.insert("strokeAlignment".to_owned(), json!(align));
}

/// A line went from one corner of its box to the other. Now it is a path.
fn line(keys: &mut JsonMap) {
    keys.insert("geometry".to_owned(), json!("M0 0L1 1"));
    keys.insert("viewBox".to_owned(), json!([0, 0, 1, 1]));
}

#[cfg(test)]
#[path = "upgrade_tests.rs"]
mod tests;
