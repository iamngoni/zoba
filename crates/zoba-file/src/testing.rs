//
//  Zoba
//  testing.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Random designs for property tests.
//!
//! Every value is made through the same readers a file goes through, so a
//! generated design is always one a file could hold.

#![expect(
    clippy::expect_used,
    clippy::missing_panics_doc,
    reason = "a generator that breaks should fail its test"
)]

use proptest::{collection::vec, prelude::*, sample::select};
use serde_json::{Value as Json, json};

use crate::{Asset, Comment, File, Id, Key, Kind, Layer, Page, PageLines, Real, Reply, Var};

/// The seed every property test in Zoba starts from, so a failure repeats.
pub const SEED: [u8; 32] = *b"zoba property tests, 2026-12-23.";

/// Settings that repeat exactly, run after run.
#[must_use]
pub fn config(cases: u32) -> ProptestConfig {
    ProptestConfig {
        cases,
        rng_seed: proptest::test_runner::RngSeed::Fixed(u64::from_le_bytes([
            SEED[0], SEED[1], SEED[2], SEED[3], SEED[4], SEED[5], SEED[6], SEED[7],
        ])),
        failure_persistence: None,
        ..ProptestConfig::default()
    }
}

/// An ID.
pub fn id() -> impl Strategy<Value = Id> {
    "[a-z0-9]{8}".prop_map(|text| text.parse().expect("8 letters and digits"))
}

fn number() -> impl Strategy<Value = Json> {
    prop_oneof![
        6 => (-2_000_000i32..2_000_000).prop_map(|n| Real::clamped(f64::from(n) / 1000.0).to_json()),
        3 => (0i64..2000).prop_map(|n| json!(n)),
        1 => name().prop_map(|name| json!(format!("${name}"))),
    ]
}

fn fraction() -> impl Strategy<Value = Json> {
    (0u32..=100_000).prop_map(|n| json!(f64::from(n) / 100_000.0))
}

fn name() -> impl Strategy<Value = String> {
    "[a-z][a-z0-9-]{0,10}"
}

fn color() -> impl Strategy<Value = Json> {
    prop_oneof![
        4 => any::<[u8; 3]>().prop_map(|[r, g, b]| json!(format!("#{r:02X}{g:02X}{b:02X}"))),
        2 => any::<[u8; 4]>().prop_map(|[r, g, b, a]| json!(format!("#{r:02X}{g:02X}{b:02X}{a:02X}"))),
        1 => name().prop_map(|name| json!(format!("${name}"))),
    ]
}

fn stops() -> impl Strategy<Value = Json> {
    vec((color(), fraction()), 1..5).prop_map(|stops| {
        stops
            .into_iter()
            .map(|(color, at)| json!([color, at]))
            .collect()
    })
}

fn word(words: &'static [&'static str]) -> impl Strategy<Value = Json> {
    select(words).prop_map(|word| json!(word))
}

const BLENDS: &[&str] = &["normal", "multiply", "screen", "soft-light", "luminosity"];

fn inputs() -> impl Strategy<Value = Json> {
    let input = prop_oneof![
        number(),
        any::<bool>().prop_map(|on| json!(on)),
        color(),
        Just(json!([1, 2.5]))
    ];
    vec((name(), input), 0..4)
        .prop_map(|inputs| inputs.into_iter().collect::<serde_json::Map<_, _>>().into())
}

/// A fill, as JSON.
pub fn paint() -> impl Strategy<Value = Json> {
    let point = || (fraction(), fraction()).prop_map(|(x, y)| json!([x, y]));
    let kind = prop_oneof![
        color().prop_map(|color| json!({"paint": "solid", "color": color})),
        (point(), point(), any::<bool>(), stops()).prop_map(|(from, to, stretch, stops)| json!({"paint": "linear", "from": from, "to": to, "stretch": stretch, "stops": stops})),
        (point(), point(), 0..360, any::<bool>(), stops()).prop_map(|(at, size, angle, stretch, stops)| json!({"paint": "radial", "at": at, "size": size, "angle": angle, "stretch": stretch, "stops": stops})),
        (point(), 0..360, stops()).prop_map(|(at, angle, stops)| json!({"paint": "angular", "at": at, "angle": angle, "stops": stops})),
        (point(), point(), 0..360, any::<bool>(), stops()).prop_map(|(at, size, angle, stretch, stops)| json!({"paint": "angular", "at": at, "size": size, "angle": angle, "stretch": stretch, "stops": stops})),
        vec(color(), 4).prop_map(|colors| json!({"paint": "mesh", "columns": 2, "rows": 2, "colors": colors})),
        word(&["cover", "contain", "stretch", "tile"]).prop_map(|fit| json!({"paint": "image", "asset": "hero-9f2c41", "fit": fit, "crop": [0, 0.25, 1, 0.75]})),
        inputs().prop_map(|inputs| json!({"paint": "shader", "asset": "grain-71bc02", "inputs": inputs})),
    ];
    let whole = (kind, fraction(), word(BLENDS), any::<bool>()).prop_map(
        |(mut paint, opacity, blend, hidden)| {
            paint["opacity"] = opacity;
            paint["blend"] = blend;
            paint["hidden"] = json!(hidden);
            paint
        },
    );
    prop_oneof![2 => color(), 1 => whole]
}

fn effect() -> impl Strategy<Value = Json> {
    prop_oneof![
        (number(), number(), number(), color(), any::<bool>())
            .prop_map(|(x, y, blur, color, inner)| json!({"effect": "shadow", "x": x, "y": y, "blur": blur, "color": color, "inner": inner})),
        number().prop_map(|radius| json!({"effect": "blur", "radius": radius})),
        number().prop_map(|radius| json!({"effect": "backdrop-blur", "radius": radius})),
        (number(), color()).prop_map(|(blur, tint)| json!({"effect": "glass", "refraction": 40, "depth": 12, "blur": blur, "tint": tint})),
        inputs().prop_map(|inputs| json!({"effect": "shader", "asset": "ripple-00ff12", "inputs": inputs})),
    ]
}

fn stroke() -> impl Strategy<Value = Json> {
    (paint(), number(), word(&["inside", "center", "outside"]), vec(1u8..20, 0..3))
        .prop_map(|(paint, width, align, dash)| json!({"paint": paint, "width": width, "align": align, "dash": dash}))
}

fn size() -> impl Strategy<Value = Json> {
    prop_oneof![1 => Just(json!("hug")), 2 => Just(json!("fill")), 4 => number()]
}

/// A value that fits a key, as JSON.
pub fn value_for(key: Key) -> BoxedStrategy<Json> {
    let toggle = || prop_oneof![4 => any::<bool>().prop_map(|on| json!(on)), 1 => name().prop_map(|name| json!(format!("${name}")))];
    match key {
        Key::Name | Key::About | Key::Link | Key::Url => "[ -~àéîõüßñ…’€]{0,20}".prop_map(|text| json!(text)).boxed(),
        Key::Text => prop_oneof![4 => "[ -~\nàé…€😀]{0,30}".prop_map(|text| json!(text)), 1 => name().prop_map(|name| json!({"var": name}))].boxed(),
        Key::Runs => vec(("[ -~]{1,10}", 100..900i32, color()), 1..4)
            .prop_map(|runs| runs.into_iter().map(|(text, weight, fill)| json!({"text": text, "weight": weight, "fill": fill})).collect())
            .boxed(),
        Key::Component | Key::Hidden | Key::Locked | Key::Clip | Key::Mask | Key::Wrap | Key::Slot | Key::Stay | Key::Italic | Key::Underline | Key::Strike => toggle().boxed(),
        Key::X | Key::Y | Key::MinW | Key::MaxW | Key::MinH | Key::MaxH | Key::Rotate | Key::FontSize | Key::Weight | Key::LineHeight | Key::Tracking | Key::Raise | Key::Lines | Key::Sides | Key::Zoom => number().boxed(),
        Key::W | Key::H => size().boxed(),
        Key::Opacity | Key::Hole => fraction().boxed(),
        Key::Flip => word(&["x", "y", "xy", "none"]).boxed(),
        Key::Place => word(&["free", "flow"]).boxed(),
        Key::Pin => (select(&["left", "right", "center"][..]), select(&["top", "bottom", "middle"][..])).prop_map(|(x, y)| json!([x, y])).boxed(),
        Key::Of => prop_oneof![id().prop_map(|id| json!(id.as_str())), id().prop_map(|id| json!(format!("kit:{id}")))].boxed(),
        Key::Variant | Key::Theme => vec((name(), name()), 0..3).prop_map(|all| all.into_iter().map(|(axis, value)| (axis, json!(value))).collect::<serde_json::Map<_, _>>().into()).boxed(),
        Key::Set => vec((name(), color()), 0..3).prop_map(|all| all.into_iter().collect::<serde_json::Map<_, _>>().into()).boxed(),
        Key::Override => vec((id(), color(), number()), 0..3)
            .prop_map(|all| all.into_iter().map(|(id, fill, gap)| (id.to_string(), json!({"gap": gap, "fill": fill, "opacity": 1}))).collect::<serde_json::Map<_, _>>().into())
            .boxed(),
        Key::Replaces => (id(), id()).prop_map(|(a, b)| json!(format!("{a}/{b}"))).boxed(),
        Key::Font | Key::Icon => prop_oneof!["[A-Z][a-z]{2,8}( [A-Z][a-z]{2,6})?".prop_map(|name| json!(name)), name().prop_map(|name| json!(format!("${name}")))].boxed(),
        Key::Pack => word(&["lucide", "phosphor", "material-sharp"]).boxed(),
        Key::TextAlign => word(&["left", "center", "right", "justify"]).boxed(),
        Key::VAlign => word(&["top", "middle", "bottom"]).boxed(),
        Key::Case => word(&["upper", "lower", "title"]).boxed(),
        Key::Features => vec(select(&["tnum", "ss01=2", "liga=0", "zero"][..]), 0..3).prop_map(|tags| json!(tags)).boxed(),
        Key::Axes => (100..1000i32).prop_map(|weight| json!({"opsz": 32, "wdth": weight})).boxed(),
        Key::Data => "M[0-9]{1,3} [0-9]{1,3}L[0-9]{1,3} [0-9]{1,3}Z".prop_map(|data| json!(data)).boxed(),
        Key::Box => (1..99i32, 1..99i32).prop_map(|(w, h)| json!([0, 0, w, h])).boxed(),
        Key::Rule => word(&["nonzero", "evenodd"]).boxed(),
        Key::Arc => (0..360i32, -360..360i32).prop_map(|(start, sweep)| json!([start, sweep])).boxed(),
        Key::Combine => word(&["union", "subtract", "intersect", "exclude"]).boxed(),
        Key::Asset => Just(json!("rope-12ab34")).boxed(),
        Key::Inputs => inputs().boxed(),
        Key::Device => word(&["desktop", "tablet", "phone"]).boxed(),
        Key::Scroll => (0..99i32, 0..99i32).prop_map(|(x, y)| json!([x, y])).boxed(),
        Key::Layout => word(&["free", "row", "column", "grid"]).boxed(),
        Key::Span => (1..5i32, 1..5i32).prop_map(|(columns, rows)| json!([columns, rows])).boxed(),
        Key::Columns => prop_oneof![(1..9i32).prop_map(|count| json!(count)), Just(json!(["1fr", 200, "2.5fr", "hug"]))].boxed(),
        Key::Gap => prop_oneof![number(), (number(), number()).prop_map(|(row, column)| json!([row, column]))].boxed(),
        Key::Padding | Key::Radius => prop_oneof![number(), (number(), number(), number(), number()).prop_map(|(a, b, c, d)| json!([a, b, c, d]))].boxed(),
        Key::Justify => word(&["start", "center", "end", "between", "around", "evenly"]).boxed(),
        Key::Align => word(&["start", "center", "end", "stretch", "baseline"]).boxed(),
        Key::Fill => prop_oneof![3 => paint(), 1 => vec(paint(), 0..3).prop_map(|paints| json!(paints))].boxed(),
        Key::Stroke => prop_oneof![3 => stroke(), 1 => vec(stroke(), 0..3).prop_map(|strokes| json!(strokes))].boxed(),
        Key::Effects => vec(effect(), 0..3).prop_map(|effects| json!(effects)).boxed(),
        Key::Blend => word(BLENDS).boxed(),
        Key::Variants => Just(json!({"tone": ["primary", "danger"], "size": ["md", "lg"]})).boxed(),
        Key::Props => id().prop_map(|id| json!({"label": {"layer": id.as_str(), "key": "text"}})).boxed(),
        Key::Go => prop_oneof![
            4 => (id(), any::<bool>(), word(&["none", "fade", "push", "up"]))
                .prop_map(|(to, is_over, motion)| json!({"to": to.as_str(), "as": if is_over { "over" } else { "screen" }, "move": motion})),
            1 => word(&["back", "next"]),
            1 => (name(), name()).prop_map(|(axis, value)| json!({"show": {axis: value}})),
        ]
        .boxed(),
        Key::Pen => Just(json!({"metadata": {"type": "x", "b": 1, "a": 2}})).boxed(),
    }
}

/// A layer of some kind, with a handful of the keys it can have.
pub fn layer() -> impl Strategy<Value = Layer> {
    (id(), select(Kind::ALL)).prop_flat_map(|(id, kind)| {
        let keys: Vec<Key> = Key::ALL
            .iter()
            .copied()
            .filter(|key| key.fits(&kind))
            .collect();
        let most = keys.len().min(9);
        proptest::sample::subsequence(keys, 0..=most)
            .prop_flat_map(|keys| {
                keys.into_iter()
                    .map(|key| value_for(key).prop_map(move |json| (key, json)))
                    .collect::<Vec<_>>()
            })
            .prop_map(move |values| {
                let mut layer = Layer::new(id, id, kind.clone());
                for (key, json) in values {
                    layer.set(key, key.read(&json).expect("a value that fits its key"));
                }
                layer
            })
    })
}

/// A whole design: pages of nested layers, variables, comments and assets.
pub fn file(most_layers: usize) -> impl Strategy<Value = File> {
    let layers = vec((layer(), any::<proptest::sample::Index>()), 0..=most_layers);
    let vars = vec((name(), color(), color()), 0..4);
    (id(), "[A-Za-z ]{1,12}", vec(id(), 1..4), layers, vars, vec("[a-z]{1,30}", 0..3)).prop_map(|(id, name, pages, layers, vars, scripts)| {
        let mut taken = std::collections::HashSet::new();
        let pages: Vec<Id> = pages.into_iter().filter(|id| taken.insert(*id)).collect();
        let mut file = File::new(id, &name, pages[0]);
        file.pages = pages.iter().map(|id| PageLines { page: Page::new(*id, "Screens"), layers: Vec::new(), comments: Vec::new() }).collect();
        // Each layer goes on a page or into an earlier layer that can hold it,
        // then the file is read back, which puts them in depth-first order.
        let mut holders: Vec<(Id, usize)> = pages.iter().enumerate().map(|(index, id)| (*id, index)).collect();
        for (mut layer, pick) in layers {
            if !taken.insert(layer.id) {
                continue;
            }
            let (parent, page) = holders[pick.index(holders.len())];
            layer.parent = parent.into();
            if layer.kind.holds_layers() {
                holders.push((layer.id, page));
            }
            if layer.id.as_str().starts_with('a') {
                let first = Reply { by: "You".into(), agent: false, at: "2026-12-23T14:30:00Z".into(), text: "Due?".into() };
                let comment_id = Id::from_hash(layer.id.as_str());
                if taken.insert(comment_id) {
                    file.pages[page].comments.push(Comment { id: comment_id, on: layer.id, x: 4.into(), y: Real::ZERO, first, replies: Vec::new(), resolved: true, extra: None });
                }
            }
            file.pages[page].layers.push(layer);
        }
        for (name, value, dark) in vars {
            let json = json!({"var": name, "type": "color", "value": value, "when": [{"mode": "dark", "value": dark}]});
            if let (Some(map), false) = (json.as_object(), file.vars.iter().any(|var: &Var| *var.name == *name)) {
                file.vars.push(Var::from_json(map).expect("a variable"));
            }
        }
        for script in scripts {
            let asset = Asset::text(&script, "text/javascript", &script);
            if !file.assets.iter().any(|known| known.id == asset.id) {
                file.assets.push(asset);
            }
        }
        crate::read(&crate::write(&file)).expect("a design").file
    })
}
