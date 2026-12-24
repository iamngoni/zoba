//
//  Zoba
//  scripts_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use std::sync::Arc;

use proptest::{prelude::*, test_runner::RngSeed};
use zoba_doc::{
    FillKind,
    testing::{PAGE, blank, id, map, path},
};
use zoba_layout::{place, testing::Plain};

use super::*;

const SCRIPT: &str = "5cr1pt00";

/// A design with one script layer, 100 by 40, and whatever `more` adds.
struct Bench {
    scripts: Scripts,
    draft: Draft,
    layer: Json,
}

/// What a script layer came to.
struct Shown {
    node: Node,
    used: Used,
    notes: Vec<ScriptNote>,
}

impl Bench {
    fn new(source: &str) -> Self {
        let mut draft = Draft::with_ids(&blank(), IdMaker::seeded(9));
        draft
            .set_vars(&map(&json!({
                "accent": {"light": "#2E49EE", "dark": "#9FB0FF"},
                "gap": 12,
                "words": "Good morning",
                "on": true,
            })))
            .expect("variables");
        let asset = draft.add_asset(Asset::text("bars.js", "text/javascript", source));
        Self {
            scripts: Scripts::default(),
            draft,
            layer: json!({"id": SCRIPT, "type": "script", "asset": asset.as_str(), "w": 100, "h": 40}),
        }
    }

    fn with(mut self, key: &str, value: Json) -> Self {
        self.layer[key] = value;
        self
    }

    fn insert(&mut self, layer: &Json) {
        self.draft
            .insert_json(&path(PAGE), At::End, layer)
            .expect("a layer");
    }

    fn show(&mut self) -> Shown {
        let mut draft = Draft::with_ids(self.draft.doc(), IdMaker::seeded(10));
        draft
            .insert_json(&path(PAGE), At::End, &self.layer)
            .expect("a script layer");
        self.show_in(draft.doc(), SCRIPT)
    }

    fn show_in(&self, doc: &Document, top: &str) -> Shown {
        let mut resolver = Resolver::new(doc);
        let mut node = resolver.resolve(id(top)).expect("a layer");
        let mut ruler = Plain::default();
        let mut scripted = Scripted::new(&mut ruler, &self.scripts);
        place(&mut node, &mut scripted);
        Shown {
            used: std::mem::take(&mut scripted.used),
            notes: std::mem::take(&mut scripted.notes),
            node,
        }
    }
}

impl Shown {
    fn odd(&self) -> Vec<&str> {
        let odd = self.notes.iter().filter_map(|note| match &note.kind {
            ScriptNoteKind::Odd(what) => Some(what.as_str()),
            _ => None,
        });
        odd.collect()
    }

    fn broken(&self) -> &ScriptError {
        let mut errors = self.notes.iter().filter_map(|note| match &note.kind {
            ScriptNoteKind::Broken(error) => Some(error),
            _ => None,
        });
        errors.next().expect("a mistake")
    }

    fn boxes(&self) -> Vec<[f64; 4]> {
        let children = self.node.children.iter();
        children
            .map(|child| [child.rect.x, child.rect.y, child.rect.w, child.rect.h])
            .collect()
    }

    fn color(&self, at: usize) -> String {
        match &self.node.children[at].fills[0].kind {
            FillKind::Solid(color) => color.to_string(),
            other => panic!("a colour, not {other:?}"),
        }
    }
}

/// What a script gives that only works something out.
fn answer(source: &str) -> Json {
    let body = format!("return {{type: 'text', name: JSON.stringify({source}), text: 'x'}}");
    let shown = Bench::new(&body).show();
    assert_eq!(shown.notes, [], "{source}");
    serde_json::from_str(&shown.node.children[0].name).expect("JSON")
}

#[test]
fn draws_layers_at_the_size_its_layer_has() {
    let source = "/** @input count: number = 4 */
        const w = zoba.width / zoba.input.count;
        return Array.from({length: zoba.input.count}, (_, at) => ({
            type: 'rect', name: `Bar ${at + 1}`, x: at * w, w: w - 5, h: zoba.height * (at + 1) / zoba.input.count,
        }));";
    let shown = Bench::new(source).show();
    assert_eq!(shown.notes, []);
    assert_eq!(
        shown.boxes(),
        [
            [0.0, 0.0, 20.0, 10.0],
            [25.0, 0.0, 20.0, 20.0],
            [50.0, 0.0, 20.0, 30.0],
            [75.0, 0.0, 20.0, 40.0]
        ]
    );
    assert_eq!(&*shown.node.children[1].name, "Bar 2");
    let inside = &shown.node.children[1].path;
    assert!(inside.starts_with(&path(SCRIPT)) && inside.steps().len() == 2);

    let mut two = Bench::new(source).with("inputs", json!({"count": 2}));
    assert_eq!(two.show().boxes().len(), 2);
    let mut wide = Bench::new(source);
    let row = json!({"id": "r0w00000", "type": "row", "w": 300, "h": 80, "children": [wide.layer.clone()]});
    wide.insert(&row);
    let doc = wide.draft.doc().clone();
    let mut draft = Draft::new(&doc);
    draft
        .update(&path(SCRIPT), &map(&json!({"w": "fill", "h": "fill"})))
        .expect("a change");
    let shown = wide.show_in(draft.doc(), "r0w00000");
    let script = &shown.node.children[0];
    assert_eq!((script.rect.w, script.rect.h), (300.0, 80.0));
    assert_eq!(script.children[3].rect, Rect::new(225.0, 0.0, 70.0, 80.0));
}

#[test]
fn follows_variables_and_the_theme() {
    let source = "/**
         * @input color: color = $accent
         * @input label: string
         */
        const {theme, input} = zoba;
        return [
            {type: 'rect', w: '$gap', h: 5, fill: '$accent'},
            {type: 'rect', w: 5, h: 5, fill: input.color},
            {type: 'text', text: {var: 'words'}, name: `${theme.mode} ${input.label} ${zoba.value('$gap')} ${zoba.value('on')} ${zoba.value('nope')}`},
        ];";
    let mut bench = Bench::new(source).with("inputs", json!({"label": "$words"}));
    let light = bench.show();
    assert_eq!(light.notes, []);
    assert_eq!(light.node.children[0].rect.w, 12.0);
    assert_eq!(
        (light.color(0), light.color(1)),
        ("#2E49EE".into(), "#2E49EE".into())
    );
    assert_eq!(
        &*light.node.children[2].name,
        "light Good morning 12 true undefined"
    );
    let vars: Vec<_> = light.used.vars.iter().map(|name| &**name).collect();
    assert_eq!(vars, ["accent", "gap", "nope", "on", "words"]);

    let dark = bench.with("theme", json!("dark")).show();
    assert_eq!(
        (dark.color(0), dark.color(1)),
        ("#9FB0FF".into(), "#9FB0FF".into())
    );
    assert!(dark.node.children[2].name.starts_with("dark "));
}

#[test]
fn uses_components_of_the_design() {
    let mut bench = Bench::new(
        "return ['Rent', 'Food'].map((label, at) => ({type: 'use', of: 'Bill row', y: at * 20, w: zoba.width, set: {label}}));",
    );
    bench.insert(&json!({"id": "r0w00001", "type": "row", "name": "Bill row", "component": true, "w": 60, "h": 18, "children": [
        {"id": "1abe1000", "type": "text", "text": "Label", "name": "label"},
    ], "props": {"label": "label"}}));
    let shown = bench.show();
    assert_eq!(shown.notes, []);
    let words = |at: usize| match &shown.node.children[at].children[0].shape {
        Shape::Text(words) => words.text(),
        other => panic!("text, not {other:?}"),
    };
    assert_eq!((words(0), words(1)), ("Rent".to_owned(), "Food".to_owned()));
    assert_eq!(
        shown.boxes(),
        [[0.0, 0.0, 100.0, 18.0], [0.0, 20.0, 100.0, 18.0]]
    );
    assert!(shown.used.components.contains(&id("r0w00001")));
}

#[test]
fn variables_of_every_kind_reach_the_scripts_of_pen() {
    let source = "/** @schema 2.28 */
        return [{type: 'rectangle', width: '$gap', height: 5, fill: '$accent', enabled: '$on', name: '$words'}];";
    let shown = Bench::new(source).show();
    assert_eq!(shown.notes, []);
    assert_eq!(
        (shown.boxes()[0][2], shown.color(0)),
        (12.0, "#2E49EE".into())
    );
    let vars: Vec<_> = shown.used.vars.iter().map(|name| &**name).collect();
    // Whether something is shown is a variable of its own in Zoba.
    assert_eq!(vars, ["accent", "gap", "on", "on/off", "words"]);
}

#[test]
fn runs_the_scripts_of_pen() {
    let mut bench = Bench::new(
        "/** @schema 2.28
          * @input color: color = #14160E */
        const {width, height, input} = pencil;
        return [
            {type: 'path', width, height, viewBox: [0, 0, width, height], geometry: `M0 0L${width} ${height}`, stroke: input.color, strokeWidth: 2, strokeDash: undefined},
            {type: 'rectangle', x: 10, y: 10, width: 20, height: 10, rotation: 90, fill: '$accent', opacity: '$gap'},
            {type: 'ref', ref: 'card1', x: 5, y: 0},
            {type: 'text', content: '$accent', fill: '#000000'},
        ];",
    )
    .with("theme", json!("dark"))
    .with("inputs", json!({"color": "$accent"}));
    bench.insert(
        &json!({"id": "card1pen", "type": "rect", "component": true, "name": "Card", "w": 7, "h": 8}),
    );
    let shown = bench.show();
    assert_eq!(shown.notes, []);
    let node = &shown.node;
    assert_eq!(
        node.children[2].rect,
        Rect::new(5.0, 0.0, 7.0, 8.0),
        "a component goes by the ID it has in Pen"
    );
    assert_eq!(node.children.len(), 4);
    assert_eq!(node.children[0].borders.len(), 1);
    assert_eq!(shown.color(1), "#9FB0FF");
    assert_eq!(node.children[1].opacity, 0.12);
    // Pen turns it about its corner, against the clock.
    let turned = node.children[1].bounds();
    let is_near = |one: f64, other: f64| (one - other).abs() < 1e-9;
    assert!(is_near(turned.x, 10.0) && is_near(turned.y, -10.0));
    assert!(is_near(turned.w, 10.0) && is_near(turned.h, 20.0));
    assert_eq!(
        node.children[3].shape,
        match &node.children[3].shape {
            Shape::Text(words) if words.text() == "$accent" => Shape::Text(words.clone()),
            other => panic!("Pen's text is only words, not {other:?}"),
        }
    );
    assert!(shown.used.vars.contains("accent"));
}

#[test]
fn shows_what_is_wrong_in_place() {
    let sign = |shown: &Shown| match &shown.node.children[..] {
        [node] => match &node.shape {
            Shape::Missing(why) => (why.to_string(), node.rect),
            other => panic!("a sign, not {other:?}"),
        },
        other => panic!("one sign, not {other:?}"),
    };
    let shown = Bench::new("const a = 1;\nreturn [nope]").show();
    assert_eq!(
        sign(&shown),
        (
            "ReferenceError: nope is not defined (line 2)".to_owned(),
            Rect::new(0.0, 0.0, 100.0, 40.0)
        )
    );
    assert_eq!(shown.broken().line, Some(2));

    let header = Bench::new("/**\n * @input a: nmber\n */ return []").show();
    assert_eq!(
        (header.broken().kind, header.broken().line),
        (ScriptErrorKind::Header, Some(2))
    );
    let words = Bench::new("return ['M0 0L10 10']").show();
    assert_eq!(
        words.broken().message,
        "It has to return a list of layers, but \"M0 0L10 10\" is in there"
    );
    assert_eq!(words.broken().kind, ScriptErrorKind::Layers);

    let mut lost = Bench::new("return []").with("asset", json!("gone-123456"));
    let shown = lost.show();
    assert_eq!(sign(&shown).0, "Its script isn't in the file");
    assert_eq!(shown.notes, [], "resolving says so already");

    let mut picture = Bench::new("return []");
    let asset = picture
        .draft
        .add_asset(Asset::picture("a.png", "image/png", (1, 1), vec![1, 2]));
    let shown = picture.with("asset", json!(asset.as_str())).show();
    assert_eq!(
        (sign(&shown).0, shown.broken().kind),
        (format!("`{asset}` isn't a script"), ScriptErrorKind::Header)
    );
}

#[test]
fn what_is_not_there_is_left_out() {
    let shown = Bench::new(
        "const name = '', count = 0;
         return [name && {type: 'text', text: name}, count && {type: 'rect'}, null, undefined,
            false, [[{type: 'rect', w: 5, h: 5}], []]]",
    )
    .show();
    assert_eq!((shown.node.children.len(), &shown.notes[..]), (1, &[][..]));
    // Any other number is a mistake.
    let one = Bench::new("return [1]").show();
    assert_eq!(
        one.broken().message,
        "It has to return a list of layers, but 1 is in there"
    );
}

#[test]
fn says_what_may_not_be_meant() {
    let shown = Bench::new(
        "return [
            {type: 'rect', w: 0 / 0, h: 5},
            {type: 'rect', w: 5, h: 5, wobble: 3},
            {type: 'rect', w: 5, h: 5, opacity: 'very'},
            {type: 'rect', w: 5, h: 5, fill: '$nope'},
            {type: 'use', of: 'Nobody'},
        ];",
    )
    .with("inputs", json!({"size": 3}))
    .show();
    let odd = shown.odd();
    assert_eq!(odd.len(), 6, "{odd:#?}");
    assert_eq!(
        odd[0],
        "It has no `size`: its first comment doesn't list any inputs"
    );
    assert_eq!(odd[1], "In what it returns, [0].w is NaN");
    assert!(odd[2].contains("wobble"), "{}", odd[2]);
    assert!(odd[3].starts_with("Layer 3 can't be drawn: "), "{}", odd[3]);
    assert!(odd[4].starts_with("Layer 5 can't be drawn: "), "{}", odd[4]);
    assert_eq!(
        odd[5],
        "In what it draws, there is no variable `$nope` that `fill` can follow"
    );
    assert_eq!(shown.node.children.len(), 3, "the rest is still drawn");

    let mut flat = Bench::new("return []");
    flat.layer["h"] = json!(0);
    assert_eq!(flat.show().odd(), ["It has no width or height to draw in"]);
}

#[test]
fn passes_on_what_a_script_writes() {
    let mut bench = Bench::new("console.log('width', zoba.width); return []");
    for _ in 0..2 {
        let shown = bench.show();
        let wrote = ScriptNoteKind::Wrote("width 100".to_owned());
        let path = path(SCRIPT);
        assert_eq!(shown.notes, [ScriptNote { path, kind: wrote }]);
    }
}

#[test]
fn takes_lists_inside_lists() {
    let shown = Bench::new(
        "const dot = {type: 'ellipse', w: 4, h: 4}; return [[dot, [dot]], null, false && dot, [], dot]",
    )
    .show();
    assert_eq!((shown.node.children.len(), shown.notes.len()), (3, 0));
    let count = |source: &str| Bench::new(source).show().node.children.len();
    assert_eq!(count("return {type: 'rect'}"), 1);
    assert_eq!(count(""), 0);
    assert_eq!(count("return []"), 0);
}

#[test]
fn draws_the_same_thing_every_time() {
    let source = "return [{type: 'rect', w: Math.random() * 90, h: 5, name: `${Date.now()} ${new Date().getUTCFullYear()} ${new Date(0).getTime()} ${zoba.noise(0.3, 4.7)}`}]";
    let first = Bench::new(source).show();
    let again = Bench::new(source).show();
    assert_eq!(first.node, again.node);
    assert!(
        first.node.children[0]
            .name
            .starts_with("1767268800000 2026 0 "),
        "{}",
        first.node.children[0].name
    );
    let other = Bench::new(source).with("id", json!("0ther000"));
    let mut draft = Draft::new(other.draft.doc());
    draft
        .insert_json(&path(PAGE), At::End, &other.layer)
        .expect("a script layer");
    let other = other.show_in(draft.doc(), "0ther000");
    assert_ne!(
        first.node.children[0].rect.w, other.node.children[0].rect.w,
        "every layer has its own luck"
    );
}

#[test]
fn runs_a_script_once_for_the_same_inputs() {
    let known = |bench: &Bench| lock(&bench.scripts.0.drawings).kept.len();
    let mut bench = Bench::new("return [{type: 'rect', w: 5, h: 5, fill: '$accent'}]");
    let light = bench.show();
    bench.show();
    assert_eq!(known(&bench), 1);
    bench
        .draft
        .set_vars(&map(&json!({"accent": "#FF0000"})))
        .expect("a colour");
    let red = bench.show();
    assert_eq!(
        (light.color(0), red.color(0)),
        ("#2E49EE".into(), "#FF0000".into())
    );
    assert_eq!(known(&bench), 1, "a colour is looked up without running it");
    bench.layer["w"] = json!(200);
    bench.show();
    assert_eq!(known(&bench), 2);

    let mut looks = Bench::new("return [{type: 'rect', w: zoba.value('gap'), h: 5}]");
    assert_eq!(looks.show().node.children[0].rect.w, 12.0);
    looks
        .draft
        .set_vars(&map(&json!({"gap": 30})))
        .expect("a number");
    assert_eq!(looks.show().node.children[0].rect.w, 30.0);
    assert_eq!(known(&looks), 0, "what it saw may change");
}

#[test]
fn draws_ahead_of_layout() {
    let mut bench = Bench::new(
        "if (zoba.width === 13) zoba.measure({type: 'rect'});
        return [{type: 'rect', w: zoba.width / 2, h: 5, fill: zoba.mix('red', 'blue')}]",
    );
    let sized = |w: Json| {
        let mut layer = bench.layer.clone();
        layer.as_object_mut().expect("a layer").shift_remove("id");
        layer["w"] = w;
        layer
    };
    // Twice the same size, but each layer has its own luck.
    let widths = [json!(10), json!(20), json!(20), json!("fill"), json!(13)];
    let mut children: Vec<Json> = widths.into_iter().map(sized).collect();
    children.push(json!({"type": "script", "asset": "gone-123456", "w": 5, "h": 5}));
    children.push(json!({"type": "rect", "w": 5, "h": 5}));
    bench
        .insert(&json!({"id": "r0w00000", "type": "row", "w": 200, "h": 50, "children": children}));

    let doc = bench.draft.doc();
    let known = |bench: &Bench| lock(&bench.scripts.0.drawings).kept.len();
    let slow = bench.show_in(doc, "r0w00000");
    assert_eq!(known(&bench), 4, "all but the one that looks around");

    bench.scripts = Scripts::default();
    let doc = bench.draft.doc();
    let node = Resolver::new(doc).resolve(id("r0w00000")).expect("a row");
    bench.scripts.draw_ahead(std::slice::from_ref(&node));
    assert_eq!(known(&bench), 3, "only what has a size");
    bench.scripts.draw_ahead(&[node]);
    let quick = bench.show_in(doc, "r0w00000");
    assert_eq!((slow.node, slow.notes), (quick.node, quick.notes));
}

#[test]
fn forgets_when_it_has_seen_a_lot() {
    let scripts = Scripts::default();
    let drawing = |size: usize| {
        Arc::new(Drawing {
            layers: Ok(Vec::new()),
            is_pen: false,
            log: Vec::new(),
            odd: None,
            size,
        })
    };
    let key = |name: &str| (Arc::from(name), String::new());
    scripts.remember(key("a"), drawing(ROOM / 2));
    scripts.remember(key("b"), drawing(ROOM / 2));
    assert!(scripts.remembered(&key("a")).is_some());
    scripts.remember(key("c"), drawing(1));
    assert!(scripts.remembered(&key("a")).is_none());
    assert!(scripts.remembered(&key("c")).is_some());
}

#[test]
fn scripts_can_draw_scripts() {
    let mut bench = Bench::new("return [{type: 'rect', w: 3, h: 3, fill: zoba.input.color}]");
    let inner = bench.layer["asset"].clone();
    let outer = format!(
        "return [{{type: 'script', asset: {inner}, w: 9, h: 9, inputs: {{color: '#00FF00'}}}}]"
    );
    let outer = bench
        .draft
        .add_asset(Asset::text("outer.js", "text/javascript", &outer));
    bench.layer["asset"] = json!(outer.as_str());
    let shown = bench.show();
    let square = &shown.node.children[0].children[0];
    assert_eq!((square.rect.w, square.path.steps().len()), (3.0, 3));
    assert!(
        shown
            .used
            .assets
            .contains(&inner.as_str().expect("an ID").parse().expect("an ID"))
    );

    // It can't know its own ID, but an input can tell it.
    let endless = Bench::new(
        "/** @input me: string */ return [{type: 'script', asset: zoba.input.me, w: 9, h: 9, inputs: zoba.input}]",
    );
    let me = endless.layer["asset"].clone();
    let shown = endless.with("inputs", json!({"me": me})).show();
    assert_eq!(shown.broken().kind, ScriptErrorKind::Depth);
    assert_eq!(shown.node.count(), DEEPEST + 2);
}

#[test]
fn measures_layers_for_a_script() {
    let size = |layer: &str| answer(&format!("zoba.measure({layer})"));
    let text = size("{type: 'text', text: 'Hello', size: 20}");
    assert_eq!(text, json!({"w": 50, "h": 25}));
    let row = "{type: 'row', gap: 5, padding: 10, children: [{type: 'rect', w: 20, h: 8}, {type: 'rect', w: 20, h: 30}]}";
    assert_eq!(size(row), json!({"w": 65, "h": 50}));
    assert_eq!(
        size("[{type: 'rect', w: 5, h: 5}, {type: 'rect', x: 20, w: 5, h: 9}]"),
        json!({"w": 25, "h": 9})
    );
    assert_eq!(size("[]"), json!({"w": 0, "h": 0}));
    let shown = Bench::new("zoba.measure('wide')").show();
    assert!(shown.broken().message.contains("a list of layers"));
}

#[test]
fn a_script_from_a_library_uses_the_names_there() {
    let mut kit = Draft::with_ids(
        &Document::new("Kit", id("k1t00000"), id("k1tpage0")),
        IdMaker::seeded(4),
    );
    kit.set_vars(&map(&json!({"accent": "#0000FF"})))
        .expect("a colour");
    let asset = kit.add_asset(Asset::text(
        "dot.js",
        "text/javascript",
        "return [{type: 'rect', w: 5, h: 5, fill: '$accent'}, {type: 'rect', w: 5, h: 5, fill: zoba.input.color}]",
    ));
    kit.insert_json(
        &path("k1tpage0"),
        At::End,
        &json!({"id": "c0mp0000", "type": "frame", "name": "Dot", "component": true, "w": 20, "h": 20, "children": [
            {"id": "5cr1pt11", "type": "script", "name": "dot", "asset": asset.as_str(), "w": 20, "h": 20},
        ]}),
    )
    .expect("a component");
    let bench = Bench::new("");
    let mut doc = bench.draft.doc().clone();
    let linked = [("kit".into(), Arc::new(kit.finish().0))];
    doc.link(Arc::new(linked.into_iter().collect()));
    let mut draft = Draft::new(&doc);
    draft.add_library("kit", "kit.zob").expect("a library");
    draft
        .insert_json(
            &path(PAGE),
            At::End,
            &json!({"id": "u5e00000", "type": "use", "of": "kit:Dot", "override": {"5cr1pt11": {"inputs": {"color": "$accent"}}}}),
        )
        .expect("a use");
    let shown = bench.show_in(draft.doc(), "u5e00000");
    let script = &shown.node.children[0];
    let color = |at: usize| match &script.children[at].fills[0].kind {
        FillKind::Solid(color) => color.to_string(),
        other => panic!("a colour, not {other:?}"),
    };
    assert_eq!(color(0), "#0000FF", "the library's own");
    assert_eq!(color(1), "#2E49EE", "what the use says is the design's");
}

#[test]
fn many_threads_can_draw_at_once() {
    let bench = Bench::new("return [{type: 'rect', w: zoba.width, h: 5}]");
    let doc = bench.draft.doc().clone();
    std::thread::scope(|scope| {
        for width in 1..=8 {
            let (bench, doc) = (&bench, &doc);
            scope.spawn(move || {
                let mut layer = bench.layer.clone();
                layer["w"] = json!(width);
                let mut draft = Draft::new(doc);
                draft
                    .insert_json(&path(PAGE), At::End, &layer)
                    .expect("a script layer");
                let shown = bench.show_in(draft.doc(), SCRIPT);
                assert_eq!(shown.node.children[0].rect.w, f64::from(width));
            });
        }
    });
    let idle = lock(&bench.scripts.0.idle).len();
    assert!((1..=8).contains(&idle), "{idle} sandboxes");
}

#[test]
fn mixes_colours() {
    let is = |source: &str, color: &str| assert_eq!(answer(source), json!(color), "{source}");
    is("zoba.mix('#FF0000', '#FF0000')", "#FF0000");
    is("zoba.mix('#000000', '#FFFFFF', 0)", "#000000");
    is("zoba.mix('#000000', '#FFFFFF', 1)", "#FFFFFF");
    is("zoba.mix('#000', '#fff')", "#636363");
    is("zoba.mix('red', 'rgb(0, 0, 255)')", "#8C53A2");
    is("zoba.mix('#FF000000', '#0000FF')", "#0000FF80");
    is("zoba.mix('#FF000000', '#0000FF00')", "#00000000");
    is("zoba.fade('#2E49EE', 0.5)", "#2E49EE80");
    is("zoba.fade('#2E49EE80', 0.5)", "#2E49EE40");
    is("zoba.inkOn('#FFFFFF')", "#000000");
    is("zoba.inkOn('#2E49EE')", "#FFFFFF");
    is("zoba.inkOn('#FFE08A', '#14160E', '#FAFAF7')", "#14160E");
    let shown = Bench::new("return zoba.fade('reddish', 1)").show();
    assert_eq!(
        shown.broken().to_string(),
        "`reddish` isn't a colour (line 1)"
    );
}

#[test]
fn draws_outlines() {
    let is = |source: &str, path: &str| assert_eq!(answer(source), json!(path), "{source}");
    is("zoba.line([[0, 0], {x: 10, y: 5.12345}])", "M0 0L10 5.123");
    is("zoba.line([[0, 0], [1, 0], [1, 1]], true)", "M0 0L1 0L1 1Z");
    is("zoba.line([])", "");
    is("zoba.curve([[0, 0], [10, 10]])", "M0 0L10 10");
    is(
        "zoba.curve([[0, 0], [3, 3], [6, 6]])",
        "M0 0C1 1 2 2 3 3C4 4 5 5 6 6",
    );
    is(
        "zoba.curve([[0, 0], [3, 9], [6, 0]])",
        "M0 0C1 3 2 9 3 9C4 9 5 3 6 0",
    );
    is("zoba.area([[0, 5], [10, 2]], 20)", "M0 5L10 2L10 20L0 20Z");
    is("zoba.area([], 20)", "");
    is(
        "zoba.arc(0, 0, 0, 10, 0, 90)",
        "M10 0A10 10 0 0 1 0 10L0 0Z",
    );
    is(
        "zoba.arc(0, 0, 5, 10, 0, 270)",
        "M10 0A10 10 0 1 1 0 -10L0 -5A5 5 0 1 0 5 0Z",
    );
}

#[test]
fn helps_with_charts() {
    assert_eq!(
        answer("[0, 5, 10, 20].map(zoba.scale([0, 10], [100, 0]))"),
        json!([100, 50, 0, -100])
    );
    assert_eq!(answer("zoba.scale([5, 5], [1, 2])(9)"), json!(1));
    assert_eq!(
        answer("zoba.ticks(0, 100)"),
        json!([0, 20, 40, 60, 80, 100])
    );
    assert_eq!(answer("zoba.ticks(-0.3, 0.3, 3)"), json!([-0.2, 0, 0.2]));
    assert_eq!(answer("zoba.ticks(12, 87, 4)"), json!([20, 40, 60, 80]));
    assert_eq!(answer("zoba.ticks(5, 5)"), json!([5]));
    assert_eq!(answer("(1234.5).toLocaleString()"), json!("1,234.5"));
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 48, rng_seed: RngSeed::Fixed(24), ..ProptestConfig::default() })]

    /// A curve through a chart's points never leaves the space between two
    /// neighbours, so it can't show a value that isn't there.
    #[test]
    fn curves_stay_between_their_points(heights in prop::collection::vec(0..100_i32, 3..12)) {
        let points: Vec<_> = heights.iter().enumerate().map(|(at, y)| json!([at * 10, y])).collect();
        let path = answer(&format!("zoba.curve({})", json!(points)));
        let path = path.as_str().expect("a path").to_owned();
        let numbers: Vec<f64> = path
            .split(['M', 'C', ' '])
            .filter(|part| !part.is_empty())
            .map(|part| part.parse().expect("a number"))
            .collect();
        prop_assert_eq!(numbers.len(), 2 + (heights.len() - 1) * 6);
        for (at, pair) in heights.windows(2).enumerate() {
            let (low, high) = (f64::from(pair[0].min(pair[1])), f64::from(pair[0].max(pair[1])));
            let bends = &numbers[2 + at * 6..8 + at * 6];
            for y in [bends[1], bends[3], bends[5]] {
                prop_assert!(y >= low - 0.002 && y <= high + 0.002, "{path}");
            }
        }
    }

    /// The numbers beside a chart are round, in order and within it.
    #[test]
    fn ticks_are_round_and_in_order(least in -1e4..1e4_f64, size in 1e-3..1e5_f64, count in 1..12_u32) {
        let most = least + size;
        let ticks = answer(&format!("zoba.ticks({least}, {most}, {count})"));
        let ticks: Vec<f64> = ticks.as_array().expect("a list").iter().filter_map(Json::as_f64).collect();
        prop_assert!(ticks.len() <= count as usize + 1, "{ticks:?}");
        prop_assert!(ticks.windows(2).all(|pair| pair[0] < pair[1]), "{ticks:?}");
        let slack = size * 1e-6;
        prop_assert!(ticks.iter().all(|tick| *tick >= least - slack && *tick <= most + slack), "{ticks:?}");
    }

    /// Hills are smooth, stay between -1 and 1 and differ for each layer.
    #[test]
    fn noise_is_smooth(x in -50.0..50.0_f64, y in -50.0..50.0_f64) {
        let near = answer(&format!("[zoba.noise({x}, {y}), zoba.noise({x} + 0.001, {y}), zoba.noise({x}), zoba.noise({x}, {y}, 3.5)]"));
        let values: Vec<f64> = near.as_array().expect("a list").iter().filter_map(Json::as_f64).collect();
        prop_assert_eq!(values.len(), 4);
        prop_assert!(values.iter().all(|value| value.abs() <= 1.0), "{values:?}");
        prop_assert!((values[0] - values[1]).abs() < 0.01, "{values:?}");
    }
}
