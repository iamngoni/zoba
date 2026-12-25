//
//  Zoba
//  write.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Writes layers the way designs have them.

use serde_json::{Value as Json, json};
use zoba_file::JsonMap;

use crate::{
    arrange::{Axis, Layer, Plan, Size, Way},
    piece::{Align, Justify, Track, Words, number},
};

/// Names of texts that say more than their words: those that the code of the
/// page gave them.
const NAMED: u8 = 80;

/// A layer with everything in it. One that is only there to be laid out is
/// `light`: it has no looks, which take time and change nothing.
pub(crate) fn json(own: &Layer, holder: Option<&Layer>, is_light: bool) -> Json {
    let mut keys = JsonMap::new();
    let mut set = |key: &str, value: Json| drop(keys.insert(key.to_owned(), value));
    let kind = if own.words.is_some() {
        "text"
    } else if own.plan.is_some() {
        "frame"
    } else {
        let own = own.keys.get("type").and_then(Json::as_str);
        own.filter(|_| !is_light).unwrap_or("rect")
    };
    set("type", json!(kind));
    if !is_light && !own.name.is_empty() && (own.words.is_none() || own.rank >= NAMED) {
        set("name", json!(own.name));
    }
    if let Some(holder) = holder {
        for (key, value) in place(own, holder) {
            set(key, value);
        }
    }
    for (axis, key) in [(Axis::Across, "w"), (Axis::Down, "h")] {
        match axis.given(own) {
            Size::Is => set(key, number(axis.size(&own.rect))),
            Size::Fill => set(key, json!("fill")),
            // As large as what is in it is what frames and texts are anyway.
            Size::Hug => {}
        }
    }
    if let Some(most) = own.most {
        set("maxW", number(most));
    }
    if let Some(least) = own.least {
        set("minH", number(least));
    }
    match own.span {
        (0 | 1, 0 | 1) => {}
        (across, 0 | 1) => set("span", json!(across)),
        (across, down) => set("span", json!([across.max(1), down])),
    }
    if let Some(plan) = &own.plan {
        layout(
            plan,
            own.kids.iter().filter(|kid| !kid.is_free).count(),
            &mut set,
        );
    }
    if let Some(words) = &own.words {
        letters(words, &mut set);
    }
    for (key, value) in &own.keys {
        if key != "type" && (!is_light || key == "rotate") {
            set(key, value.clone());
        }
    }
    if own.clips && own.plan.is_some() && !is_light {
        set("clip", json!(true));
    }
    if !own.about.is_empty() && !is_light {
        set("about", json!(own.about));
    }
    if !own.kids.is_empty() {
        let kids = own.kids.iter();
        let kids: Vec<Json> = kids.map(|kid| json(kid, Some(own), is_light)).collect();
        set("children", Json::Array(kids));
    }
    Json::Object(keys)
}

/// Where a layer is that no layout places.
fn place(own: &Layer, holder: &Layer) -> Vec<(&'static str, Json)> {
    let is_loose = holder
        .plan
        .as_ref()
        .is_none_or(|plan| plan.way == Way::Free);
    if !own.is_free && !is_loose {
        return Vec::new();
    }
    let (rect, around) = (&own.rect, &holder.rect);
    let is_right = own.ends.0 && own.w != Size::Fill;
    let is_low = own.ends.1 && own.h != Size::Fill;
    let x = if is_right {
        around.right() - rect.right()
    } else {
        rect.x - around.x
    };
    let y = if is_low {
        around.bottom() - rect.bottom()
    } else {
        rect.y - around.y
    };
    let mut keys = vec![("x", number(x)), ("y", number(y))];
    if !is_loose {
        keys.push(("place", json!("free")));
    }
    if is_right || is_low {
        let across = if is_right { "right" } else { "left" };
        let down = if is_low { "bottom" } else { "top" };
        keys.push(("pin", json!([across, down])));
    }
    keys
}

/// The layout of a frame.
fn layout(plan: &Plan, count: usize, set: &mut impl FnMut(&str, Json)) {
    let way = match &plan.way {
        Way::Free => return,
        Way::Row => "row",
        Way::Column => "column",
        Way::Grid(_) => "grid",
    };
    set("layout", json!(way));
    if let Way::Grid(columns) = &plan.way {
        let is_even = columns.iter().all(|own| *own == columns[0]);
        let columns = match columns.first() {
            Some(Track::Share(_)) if is_even => json!(columns.len()),
            _ => columns.iter().map(track).collect(),
        };
        set("columns", columns);
    }
    let (down, across) = plan.gap;
    let has_both = plan.wraps || matches!(plan.way, Way::Grid(_));
    if has_both && (down - across).abs() > 0.005 {
        set("gap", json!([number(down), number(across)]));
    } else if across.abs() > 0.005 && count > 1 {
        set("gap", number(across));
    }
    let [top, right, bottom, left] = plan.padding;
    let same = |a: f64, b: f64| (a - b).abs() < 0.005;
    if same(top, bottom) && same(left, right) {
        if same(top, left) {
            if !same(top, 0.0) {
                set("padding", number(top));
            }
        } else {
            set("padding", json!([number(top), number(left)]));
        }
    } else {
        set("padding", json!(plan.padding.map(number)));
    }
    let justify = match plan.justify {
        Justify::Start => "",
        Justify::Center => "center",
        Justify::End => "end",
        Justify::Between => "between",
        Justify::Around => "around",
        Justify::Evenly => "evenly",
    };
    let align = match plan.align {
        Align::Start => "",
        Align::Center => "center",
        Align::End => "end",
        Align::Stretch => "stretch",
        Align::Baseline => "baseline",
    };
    for (key, word) in [("justify", justify), ("align", align)] {
        if !word.is_empty() {
            set(key, json!(word));
        }
    }
    if plan.wraps {
        set("wrap", json!(true));
    }
}

fn track(own: &Track) -> Json {
    match own {
        Track::Share(share) => json!(format!("{}fr", number(*share))),
        Track::Is(size) => number(*size),
        Track::Hug => json!("hug"),
    }
}

/// The words of a text. What all of its parts have in common is said once.
fn letters(words: &Words, set: &mut impl FnMut(&str, Json)) {
    let align = match words.align {
        Align::Center => "center",
        Align::End => "right",
        Align::Stretch => "justify",
        Align::Start | Align::Baseline => "",
    };
    if !align.is_empty() {
        set("textAlign", json!(align));
    }
    if let Some(most) = words.most {
        set("lines", json!(most));
    }
    let Some((first, others)) = words.runs.split_first() else {
        return;
    };
    if others.is_empty() {
        for (key, value) in first {
            set(key, value.clone());
        }
        return;
    }
    let is_common = |key: &str, value: &Json| {
        key != "text" && key != "link" && others.iter().all(|run| run.get(key) == Some(value))
    };
    let common = first.iter().filter(|(key, value)| is_common(key, value));
    let common: Vec<(&String, &Json)> = common.collect();
    let runs = words.runs.iter().map(|run| {
        let own = run.iter();
        let own = own.filter(|(key, _)| !common.iter().any(|(same, _)| same == key));
        own.map(|(key, value)| (key.clone(), value.clone()))
            .collect::<JsonMap>()
    });
    set("runs", json!(runs.collect::<Vec<_>>()));
    for (key, value) in common {
        set(key, value.clone());
    }
}

#[cfg(test)]
#[path = "write_tests.rs"]
mod tests;
