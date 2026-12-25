//
//  Zoba
//  resolve_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use serde_json::{Value as Json, json};
use zoba_file::{Asset, Blend, Combine, Device, FillRule, Fit, Flip, IdMaker, StrokeAlign};

use super::*;
use crate::{
    At, Draft, Rect,
    testing::{PAGE, blank, design, id, map, path},
};

fn draft() -> Draft {
    let mut draft = Draft::with_ids(&blank(), IdMaker::seeded(5));
    draft
        .set_vars(&map(&json!({
            "ink": {"light": "#111111", "dark": "#EEEEEE"},
            "gap": 12,
            "half": 0.5,
            "on": true,
            "font": "Fraunces",
            "greeting": "Good morning",
            "bell": "bell",
        })))
        .expect("variables");
    draft
}

/// Puts one layer on the page and resolves it.
fn node(json: &Json) -> (Node, Vec<TroubleKind>) {
    let mut draft = draft();
    let id = draft
        .insert_json(&path(PAGE), At::End, json)
        .unwrap_or_else(|error| panic!("{json}: {error}"));
    let mut resolver = Resolver::new(draft.doc());
    let node = resolver.resolve(id).expect("something to show");
    let troubles = resolver
        .troubles
        .into_iter()
        .map(|trouble| trouble.kind)
        .collect();
    (node, troubles)
}

fn plain(json: &Json) -> Node {
    let (node, troubles) = node(json);
    assert_eq!(troubles, [], "{json}");
    node
}

#[test]
fn fills_in_where_and_how_big() {
    let got = plain(
        &json!({"type": "frame", "name": "Box", "x": 5, "y": "$gap", "w": "fill", "h": 40, "min-w": 10, "max-w": 90, "min-h": 1, "max-h": 50, "rotate": 370, "flip": "x", "place": "free", "pin": "bottom-right", "span": [2, 3], "opacity": "$half", "blend": "multiply", "mask": true, "clip": "$on", "locked": true, "radius": [1, 2, 3, "$gap"]}),
    );
    assert_eq!(
        (&*got.name, got.x, got.y, got.w, got.h),
        ("Box", 5.0, 12.0, Sizing::Fill, Sizing::Is(40.0))
    );
    assert_eq!(
        (got.w_limits, got.h_limits, got.rotate, got.flip),
        ((10.0, 90.0), (1.0, 50.0), 10.0, Some(Flip::X))
    );
    assert_eq!(
        (got.free, got.span, got.opacity, got.blend),
        (true, (2, 3), 0.5, Blend::Multiply)
    );
    assert!(got.mask && got.clip && got.locked);
    assert_eq!(got.radius, [1.0, 2.0, 3.0, 12.0]);
    assert_eq!(got.rect, Rect::default(), "layout hasn't run yet");
}

#[test]
fn fills_in_a_layout() {
    let got = plain(&json!({"type": "frame", "layout": "row", "gap": "$gap", "padding": [1, 2, 3, 4], "justify": "between", "align": "center", "wrap": true})).layout;
    assert_eq!(
        (got.mode, got.row_gap, got.column_gap, got.has_gap, got.wrap),
        (LayoutMode::Row, 12.0, 12.0, true, true)
    );
    assert_eq!(
        got.padding,
        Sides {
            top: 1.0,
            right: 2.0,
            bottom: 3.0,
            left: 4.0
        }
    );
    assert_eq!(
        (got.justify, got.align),
        (zoba_file::Justify::Between, zoba_file::Align::Center)
    );
    let grid =
        plain(&json!({"type": "frame", "layout": "grid", "columns": ["1fr", 40, "hug", "$gap"]}))
            .layout;
    assert_eq!(
        grid.columns,
        Columns(vec![
            Column::Share(1.0),
            Column::Is(40.0),
            Column::Hug,
            Column::Is(12.0)
        ])
    );
    assert_eq!(
        plain(&json!({"type": "frame", "layout": "grid", "columns": 3}))
            .layout
            .columns,
        Columns(vec![Column::Share(1.0); 3])
    );
}

#[test]
fn fills_in_paint() {
    let got = plain(&json!({"type": "rect", "fill": [
        "$ink",
        {"paint": "linear", "from": [0, 0], "to": [1, 1], "stops": ["#000000", ["$ink", 1]], "opacity": "$half"},
        {"paint": "radial", "at": [0.5, 0], "size": [1, 2], "angle": 5, "stops": ["#000000", "#FFFFFF"]},
        {"paint": "angular", "at": [0.5, 0.5], "angle": 90, "stops": ["#000000", "#FFFFFF"], "blend": "screen"},
        {"paint": "mesh", "columns": 2, "rows": 2, "colors": ["#000000", "#111111", "#222222", "$ink"]},
        {"paint": "solid", "color": "#FF0000", "hidden": true},
    ]}));
    let ink: Color = "#111111".parse().expect("a colour");
    assert_eq!(got.fills.len(), 5, "a hidden fill isn't drawn");
    assert_eq!(got.fills[0], Fill::from(ink));
    assert!(
        matches!(&got.fills[1], Fill { kind: FillKind::Linear { from: [0.0, 0.0], to: [1.0, 1.0], stretch: false, stops }, opacity, .. } if stops[1] == GradientStop { color: ink, at: 1.0 } && (*opacity - 0.5).abs() < 1e-6)
    );
    assert!(matches!(
        &got.fills[2].kind,
        FillKind::Radial {
            at: [0.5, 0.0],
            size: [1.0, 2.0],
            angle: 5.0,
            ..
        }
    ));
    assert!(matches!(
        &got.fills[3],
        Fill {
            kind: FillKind::Angular { angle: 90.0, .. },
            blend: Blend::Screen,
            ..
        }
    ));
    assert!(
        matches!(&got.fills[4].kind, FillKind::Mesh { columns: 2, rows: 2, colors, .. } if colors[3] == ink)
    );
}

#[test]
fn fills_in_borders_and_effects() {
    let got = plain(&json!({"type": "rect", "stroke": [
        {"paint": "$ink", "width": "$gap", "align": "outside", "dash": [4, 2]},
        {"paint": "#000000", "width": 0},
        {"paint": {"paint": "solid", "color": "#000000", "hidden": true}, "width": 2},
    ], "effects": [
        {"effect": "shadow", "x": 1, "y": "$gap", "blur": 3, "spread": 4, "color": "#00000033", "inner": true},
        {"effect": "blur", "radius": "$gap"},
        {"effect": "backdrop-blur", "radius": 8},
        {"effect": "glass", "refraction": 10, "depth": 20, "blur": 2, "tint": "#FFFFFF22"},
        {"effect": "blur", "radius": 4, "hidden": "$on"},
    ]}));
    assert_eq!(
        got.borders.len(),
        1,
        "one without a width or a paint isn't drawn"
    );
    assert_eq!(
        (
            got.borders[0].width,
            got.borders[0].align,
            got.borders[0].dash.as_slice()
        ),
        (Sides::all(12.0), StrokeAlign::Outside, &[4.0, 2.0][..])
    );
    assert_eq!(got.effects.len(), 4);
    assert!(matches!(
        got.effects[0],
        Fx::Shadow {
            x: 1.0,
            y: 12.0,
            blur: 3.0,
            spread: 4.0,
            inner: true,
            ..
        }
    ));
    assert!(matches!(
        got.effects[1..],
        [
            Fx::Blur(12.0),
            Fx::BackdropBlur(8.0),
            Fx::Glass {
                refraction: 10.0,
                depth: 20.0,
                blur: 2.0,
                ..
            }
        ]
    ));
}

#[test]
fn fills_in_shapes() {
    let shape = |json: Json| plain(&json).shape;
    assert_eq!(shape(json!({"type": "rect"})), Shape::Rect);
    assert_eq!(
        shape(json!({"type": "ellipse"})),
        Shape::Ellipse {
            start: 0.0,
            sweep: 360.0,
            hole: 0.0
        }
    );
    assert_eq!(
        shape(json!({"type": "ellipse", "arc": [90, 45], "hole": "$half"})),
        Shape::Ellipse {
            start: 90.0,
            sweep: 45.0,
            hole: 0.5
        }
    );
    assert_eq!(
        shape(json!({"type": "polygon"})),
        Shape::Polygon { sides: 3 }
    );
    assert_eq!(
        shape(json!({"type": "polygon", "sides": 6})),
        Shape::Polygon { sides: 6 }
    );
    assert_eq!(
        shape(
            json!({"type": "path", "data": "M0 0h10v10z", "box": [0, 0, 24, 24], "rule": "evenodd"})
        ),
        Shape::Path {
            data: "M0 0h10v10z".into(),
            view: Some([0.0, 0.0, 24.0, 24.0]),
            rule: FillRule::Evenodd
        }
    );
    assert_eq!(
        shape(json!({"type": "path"})),
        Shape::Path {
            data: "".into(),
            view: None,
            rule: FillRule::Nonzero
        }
    );
    assert_eq!(
        shape(json!({"type": "group", "combine": "subtract"})),
        Shape::Group {
            combine: Some(Combine::Subtract)
        }
    );
    assert_eq!(
        shape(json!({"type": "note", "text": {"var": "greeting"}})),
        Shape::Note {
            text: "Good morning".into()
        }
    );
    assert_eq!(
        shape(json!({"type": "note"})),
        Shape::Note { text: "".into() }
    );
    assert_eq!(
        shape(
            json!({"type": "web", "url": "https://example.com", "device": "phone", "zoom": 2, "scroll": [0, 90]})
        ),
        Shape::Web {
            url: "https://example.com".into(),
            device: Device::Phone,
            zoom: 2.0,
            scroll: [0.0, 90.0],
            is_dark: false,
        }
    );
    assert_eq!(
        shape(json!({"type": "web"})),
        Shape::Web {
            url: "".into(),
            device: Device::Desktop,
            zoom: 1.0,
            scroll: [0.0; 2],
            is_dark: false,
        }
    );
}

#[test]
fn fills_in_icons() {
    let got =
        plain(&json!({"type": "icon", "icon": "$bell", "pack": "material-rounded", "weight": 200}));
    assert_eq!(
        got.shape,
        Shape::Icon(Icon {
            pack: Pack::MaterialRounded,
            name: "bell".into(),
            weight: 200.0
        })
    );
    assert_eq!(
        got.fills[..],
        [Fill::from(Color::BLACK)],
        "one without a fill still shows"
    );
    let hidden = plain(
        &json!({"type": "icon", "fill": {"paint": "solid", "color": "#000000", "hidden": true}}),
    );
    assert_eq!(
        hidden.shape,
        Shape::Icon(Icon {
            pack: Pack::Lucide,
            name: "".into(),
            weight: 400.0
        })
    );
    assert!(hidden.fills.is_empty(), "a hidden fill stays hidden");
}

#[test]
fn fills_in_text() {
    let got = plain(
        &json!({"type": "text", "fill": "$ink", "font": "$font", "size": "$gap", "weight": 700, "italic": true, "line-height": 1.5, "tracking": -0.2, "raise": 3, "underline": true, "strike": "$on", "link": "https://example.com", "features": ["tnum"], "axes": {"opsz": 20}, "case": "upper", "text-align": "center", "v-align": "bottom", "lines": 2, "text": [
            "one ",
            {"text": "two", "fill": "#FF0000", "weight": 400, "case": "title", "italic": false},
        ]}),
    );
    let Shape::Text(words) = got.shape else {
        panic!("a text")
    };
    assert_eq!(words.text(), "ONE Two");
    assert_eq!(
        (words.align, words.v_align, words.lines),
        (TextAlign::Center, VAlign::Bottom, Some(2))
    );
    let style = &words.runs[0].style;
    assert_eq!(
        (
            &*style.font,
            style.size,
            style.weight,
            style.italic,
            style.line_height,
            style.tracking,
            style.raise
        ),
        ("Fraunces", 12.0, 700.0, true, Some(1.5), -0.2, 3.0)
    );
    assert!(
        style.underline
            && style.strike
            && style.link.is_some()
            && style.features.len() == 1
            && style.axes.len() == 1
    );
    assert_eq!(
        style.fills[..],
        [Fill::from("#111111".parse::<Color>().expect("a colour"))]
    );
    let second = &words.runs[1].style;
    assert_eq!(
        (second.weight, second.italic, second.fills[0].clone()),
        (
            400.0,
            false,
            Fill::from("#FF0000".parse::<Color>().expect("a colour"))
        )
    );

    let words = |json: Json| match plain(&json).shape {
        Shape::Text(words) => words,
        other => panic!("{other:?}"),
    };
    let bare = words(json!({"type": "text"}));
    assert_eq!(
        (
            bare.runs.len(),
            bare.text(),
            bare.runs[0].style.fills[0].clone()
        ),
        (1, String::new(), Fill::from(Color::BLACK))
    );
    assert_eq!(
        words(
            json!({"type": "text", "text": {"var": "greeting"}, "case": "lower", "line-height": 0})
        )
        .text(),
        "good morning"
    );
    assert_eq!(
        words(json!({"type": "text", "text": {"var": "gap"}})).text(),
        "12"
    );
    assert_eq!(
        words(json!({"type": "text", "text": "it's o’clock at-once", "case": "title"})).text(),
        "It's O’clock At-Once"
    );
    assert_eq!(
        words(json!({"type": "text", "text": "$450.00"})).text(),
        "$450.00",
        "a price is only words"
    );
}

#[test]
fn fills_in_scripts_and_pictures() {
    let mut draft = draft();
    let script = draft.add_asset(Asset::text("dots.js", "text/javascript", "// dots"));
    let layer = draft
        .insert_json(&path(PAGE), At::End, &json!({"type": "script", "asset": script.as_str(), "inputs": {"color": "$ink", "count": "$gap", "words": "$greeting", "on": "$on", "size": 4}, "effects": [{"effect": "shader", "asset": script.as_str()}]}))
        .expect("a script");
    let picture = draft
        .insert_json(&path(PAGE), At::End, &json!({"type": "rect", "fill": [{"paint": "image", "asset": script.as_str(), "fit": "contain", "crop": [0, 0, 0.5, 1]}, {"paint": "shader", "asset": script.as_str(), "inputs": {"a": 1}}]}))
        .expect("a rect");
    let mut resolver = Resolver::new(draft.doc());
    let got = resolver.resolve(layer).expect("a script");
    let pictures = resolver.resolve(picture).expect("a rect").fills;
    assert_eq!(resolver.troubles, []);
    let Shape::Script {
        asset,
        inputs,
        seed,
        scope,
    } = got.shape
    else {
        panic!("a script")
    };
    assert_eq!((&*scope.doc, scope.depth), (draft.doc(), 0));
    assert_eq!(
        (asset.map(|asset| asset.id.clone()), seed),
        (Some(script.clone()), layer)
    );
    let input = |name: &str| inputs.get(name).cloned();
    assert_eq!(
        (input("color"), input("words"), input("on")),
        (
            Some(Input::Text("#111111".into())),
            Some(Input::Text("Good morning".into())),
            Some(Input::Toggle(true))
        )
    );
    assert_eq!(input("count"), Real::new(12.0).map(Input::Number));
    assert!(matches!(
        &pictures[0].kind,
        FillKind::Image {
            fit: Fit::Contain,
            crop: [0.0, 0.0, 0.5, 1.0],
            ..
        }
    ));
    assert!(matches!(&pictures[1].kind, FillKind::Shader { inputs, .. } if inputs.len() == 1));
    assert!(matches!(&got.effects[..], [Fx::Shader { .. }]));
    assert_eq!(resolver.used.assets.len(), 1);
    assert_eq!(resolver.used.vars.len(), 4);
}

#[test]
fn notes_what_it_cannot_find() {
    let mut draft = draft();
    draft
        .insert_json(
            &path(PAGE),
            At::End,
            &json!({"id": "g0ne0001", "type": "frame", "name": "Gone", "component": true}),
        )
        .expect("a component");
    let top = draft.insert_json(&path(PAGE), At::End, &json!({"type": "frame", "x": "$nope", "opacity": "$nope", "hidden": "$nope", "fill": ["$nope", "$gap", {"paint": "image", "asset": "cat-123456"}, {"paint": "shader", "asset": "cat-123456"}], "effects": [{"effect": "shader", "asset": "cat-123456"}], "children": [
        {"type": "text", "text": {"var": "nope"}, "font": "$nope"},
        {"type": "icon", "icon": "$nope"},
        {"type": "script", "asset": "cat-123456", "inputs": {"a": "$nope"}},
        {"type": "script"},
        {"type": "use", "of": "Gone"},
    ]})).expect("a frame");
    let mut doc = draft.finish().0;
    doc.cut(id("g0ne0001"));
    let mut resolver = Resolver::new(&doc);
    let got = resolver.resolve(top).expect("a frame");
    let troubles: Vec<TroubleKind> = resolver
        .troubles
        .iter()
        .map(|trouble| trouble.kind.clone())
        .collect();
    assert!(
        resolver.used.components.contains(&id("g0ne0001")),
        "it may come back"
    );
    assert_eq!(
        (got.x, got.opacity),
        (0.0, 1.0),
        "what can't be found leaves the layer showing"
    );
    assert_eq!(got.fills[0], Fill::from(Color::BLACK));
    assert_eq!(
        got.fills[2].kind,
        FillKind::Missing("cat-123456".parse().expect("an ID"))
    );
    assert_eq!(got.effects.len(), 0);
    assert!(matches!(&got.children[4].shape, Shape::Missing(why) if why.contains("component")));
    let count = |wanted: fn(&TroubleKind) -> bool| {
        troubles.iter().filter(|trouble| wanted(trouble)).count()
    };
    assert_eq!(
        count(|trouble| matches!(trouble, TroubleKind::Variable { .. })),
        9
    );
    assert_eq!(count(|trouble| matches!(trouble, TroubleKind::Asset(_))), 4);
    assert_eq!(
        count(|trouble| matches!(trouble, TroubleKind::Use(UseProblem::NoComponent(_)))),
        1
    );
}

#[test]
fn hidden_layers_are_left_out() {
    let mut draft = draft();
    let top = draft
        .insert_json(&path(PAGE), At::End, &json!({"type": "frame", "children": [{"type": "rect", "hidden": true}, {"type": "rect", "hidden": "$on"}, {"type": "rect", "name": "Seen"}]}))
        .expect("a frame");
    let got = Resolver::new(draft.doc()).resolve(top).expect("a frame");
    assert_eq!(
        got.children
            .iter()
            .map(|child| child.name.to_string())
            .collect::<Vec<_>>(),
        ["Seen"]
    );
    draft
        .update(&top.into(), &map(&json!({"hidden": true})))
        .expect("a change");
    assert!(Resolver::new(draft.doc()).resolve(top).is_none());
    assert!(Resolver::new(draft.doc()).resolve(id("n0where1")).is_none());
}

#[test]
fn scripts_know_the_theme_around_them() {
    let mut draft = draft();
    let script = draft.add_asset(Asset::text("dots.js", "text/javascript", "// dots"));
    let screen = draft
        .insert_json(
            &path(PAGE),
            At::End,
            &json!({"type": "frame", "theme": "dark", "children": [
                {"type": "script", "asset": script.as_str()},
                {"type": "script", "asset": script.as_str(), "theme": "light"},
            ]}),
        )
        .expect("a screen");
    let node = Resolver::for_script(draft.doc(), 3)
        .resolve(screen)
        .expect("a screen");
    let scope = |at: usize| match &node.children[at].shape {
        Shape::Script { scope, .. } => Arc::clone(scope),
        other => panic!("a script, not {other:?}"),
    };
    let mode = |at: usize| scope(at).theme.0.get("mode").map(ToString::to_string);
    assert_eq!(mode(0).as_deref(), Some("dark"));
    assert_eq!(mode(1).as_deref(), Some("light"));
    assert_ne!(scope(0), scope(1));
    assert_eq!(scope(0), scope(0));
    assert_eq!(scope(0).depth, 3);
    assert!(
        Arc::ptr_eq(&scope(0).doc, &scope(1).doc),
        "they share one copy of the design"
    );
}

#[test]
fn web_pages_know_whether_dark_ones_are_preferred() {
    let mut draft = draft();
    let web = |more: Json| {
        let mut own = json!({"type": "web", "url": "https://example.com"});
        own.as_object_mut().expect("a layer").extend(map(&more));
        own
    };
    let screen = json!({"type": "frame", "theme": "dark", "children": [
        web(json!({})), web(json!({"theme": "light"}))]});
    let mut is_dark = |own: &Json, at: Option<usize>| {
        let top = draft.insert_json(&path(PAGE), At::End, own).expect("one");
        let node = Resolver::new(draft.doc()).resolve(top).expect("a node");
        let node = at.map_or(&node, |at| &node.children[at]).clone();
        matches!(node.shape, Shape::Web { is_dark: true, .. })
    };
    assert!(!is_dark(&web(json!({})), None));
    assert!(is_dark(&web(json!({"theme": "dark"})), None));
    assert!(is_dark(&screen, Some(0)) && !is_dark(&screen, Some(1)));
}

#[test]
fn themes_reach_everything_inside() {
    let mut draft = draft();
    let top = draft
        .insert_json(&path(PAGE), At::End, &json!({"type": "frame", "theme": "dark", "fill": "$ink", "children": [
            {"type": "rect", "fill": "$ink"},
            {"type": "frame", "theme": "light", "children": [{"id": "1nner001", "type": "rect", "fill": "$ink"}]},
        ]}))
        .expect("a frame");
    let mut resolver = Resolver::new(draft.doc());
    let got = resolver.resolve(top).expect("a frame");
    let color = |node: &Node| match node.fills[0].kind {
        FillKind::Solid(color) => color.to_string(),
        _ => String::new(),
    };
    assert_eq!(
        (
            color(&got),
            color(&got.children[0]),
            color(&got.children[1].children[0])
        ),
        ("#EEEEEE".into(), "#EEEEEE".into(), "#111111".into())
    );
    let alone = resolver.resolve(id("1nner001")).expect("a rect");
    assert_eq!(
        color(&alone),
        "#111111",
        "on its own it still follows the themes around it"
    );
    assert_eq!(
        resolver
            .used
            .vars
            .iter()
            .map(std::string::ToString::to_string)
            .collect::<Vec<_>>(),
        ["ink"]
    );
    assert!(resolver.table().value("ink", &Theme::default()).is_some());
}

#[test]
fn notes_which_components_it_used() {
    let doc = design(&[
        json!({"id": "butt0n01", "type": "frame", "name": "Button", "variants": {"tone": ["a", "b"]}, "children": [{"id": "var1ant1", "type": "frame", "name": "A", "component": true, "variant": {"tone": "a"}}]}),
        json!({"id": "use00001", "type": "use", "of": "Button"}),
    ]);
    let mut resolver = Resolver::new(&doc);
    let got = resolver.resolve(id("use00001")).expect("a use");
    assert_eq!(
        (&*got.name, got.of.map(|of| of.to_string()).as_deref()),
        ("Button", Some("butt0n01")),
        "a use goes by its set, not by the variant"
    );
    assert_eq!(
        resolver
            .used
            .components
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>(),
        ["butt0n01", "var1ant1"]
    );
    assert!(!resolver.used.libraries);

    let mut mine = blank();
    mine.link(std::sync::Arc::new(
        [("kit".into(), std::sync::Arc::new(doc))].into(),
    ));
    let mut draft = Draft::new(&mine);
    draft.add_library("kit", "kit.zob").expect("a library");
    let user = draft
        .insert_json(
            &path(PAGE),
            At::End,
            &json!({"type": "use", "of": "Button"}),
        )
        .expect("a use");
    let mut resolver = Resolver::new(draft.doc());
    resolver.resolve(user).expect("a use");
    assert!(resolver.used.libraries && resolver.used.components.is_empty());
}

#[test]
fn a_component_can_be_a_use_of_a_variant() {
    let doc = design(&[
        json!({"id": "butt0n01", "type": "frame", "name": "Button", "variants": {"tone": ["primary", "danger"]}, "props": {"label": "Label"}, "children": [
            {"id": "pr1mary1", "type": "frame", "name": "Primary", "component": true, "variant": {"tone": "primary"}, "fill": "#0000FF", "children": [{"type": "text", "name": "Label"}]},
            {"id": "danger01", "type": "frame", "name": "Danger", "component": true, "variant": {"tone": "danger"}, "fill": "#FF0000", "children": [{"type": "text", "name": "Label"}]},
        ]}),
        json!({"id": "delete01", "type": "use", "name": "Delete button", "component": true, "of": "Button", "variant": "danger"}),
        json!({"id": "use00001", "type": "use", "of": "Delete button", "set": {"label": "Delete"}}),
    ]);
    let mut resolver = Resolver::new(&doc);
    let got = resolver.resolve(id("use00001")).expect("a use");
    assert_eq!(resolver.troubles, []);
    assert_eq!(
        got.fills[..],
        [Fill::from("#FF0000".parse::<Color>().expect("a colour"))],
        "it shows the variant the component picked"
    );
    assert!(
        matches!(&got.children[0].shape, Shape::Text(words) if words.text() == "Delete"),
        "parts named by the inner component can be set too"
    );
    assert_eq!(&*got.name, "Delete button");
}

#[test]
fn a_layer_without_a_fill_has_the_usual_one() {
    let doc = design(&[
        json!({"type": "text", "text": "a"}),
        json!({"type": "text", "text": "a", "fill": "none"}),
        json!({"type": "icon", "icon": "x"}),
        json!({"type": "icon", "icon": "x", "fill": []}),
        json!({"type": "note", "text": "a"}),
        json!({"type": "note", "text": "a", "fill": "none"}),
        json!({"type": "rect"}),
    ]);
    let mut resolver = Resolver::new(&doc);
    let fills: Vec<_> = doc
        .children(&path(PAGE))
        .iter()
        .map(|top| {
            let node = resolver.resolve(*top).unwrap();
            match &node.shape {
                Shape::Text(words) => words.runs[0].style.fills.len(),
                _ => node.fills.len(),
            }
        })
        .collect();
    assert_eq!(fills, [1, 0, 1, 0, 1, 0, 0]);
    // The difference is still there after a trip through a file.
    let again = Document::from_file(doc.to_file(|_| true));
    assert_eq!(again, doc);
}

#[test]
fn a_paint_can_be_looked_at_by_itself() {
    let draft = draft();
    let mut resolver = Resolver::new(draft.doc());
    let paints = |json: Json| match Key::Fill.read(&json).unwrap() {
        Value::Paints(paints) => paints.0[0].clone(),
        other => panic!("{other:?}"),
    };
    let dark = Theme([("mode".into(), "dark".into())].into());
    let ink = paints(json!("$ink"));
    let color = |fill: Option<Fill>| match fill.unwrap().kind {
        FillKind::Solid(color) => color.to_string(),
        other => panic!("{other:?}"),
    };
    assert_eq!(color(resolver.paint(&ink, &Theme::default())), "#111111");
    assert_eq!(color(resolver.paint(&ink, &dark)), "#EEEEEE");
    // One that is left out is shown all the same.
    let hidden = paints(json!({"paint": "solid", "color": "#FF0000", "hidden": true}));
    assert_eq!(color(resolver.paint(&hidden, &dark)), "#FF0000");
    // What is wrong with it is for others to say.
    let missing = paints(json!("$nobody"));
    assert_eq!(color(resolver.paint(&missing, &dark)), "#000000");
    assert_eq!(resolver.troubles, []);
}
