//
//  Zoba
//  icons_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for icons.

#![allow(
    clippy::unwrap_used,
    clippy::needless_pass_by_value,
    reason = "tests may be blunt"
)]

use proptest::prelude::*;
use serde_json::{Value as Json, json};

use super::*;
use crate::{
    Artist, FontSource, Look, Shot, Stock, Supply,
    testing::{Photo, develop, photo, stage},
};

const PACKS: [Pack; 3] = [Pack::Lucide, Pack::Feather, Pack::Phosphor];

/// Three glyphs of Material Symbols Rounded, with all of its axes.
struct Symbols;

impl FontSource for Symbols {
    fn family(&self, name: &str) -> Supply {
        match name {
            "Material Symbols Rounded" => {
                let font: &[u8] = include_bytes!("../assets/test/symbols.ttf");
                Supply::Files(vec![font.into()])
            }
            "Material Symbols Sharp" => Supply::Coming,
            _ => Supply::Unknown,
        }
    }
}

fn icon_of(pack: Pack, name: &str, weight: f32) -> Icon {
    Icon {
        pack,
        name: name.into(),
        weight,
    }
}

fn sketch(pack: Pack, name: &str, weight: f32) -> Arc<Drawing> {
    let fonts = Fonts::new(Symbols);
    match Icons::default().sketch(&icon_of(pack, name, weight), &fonts) {
        Sketch::Ready(drawing) => drawing,
        Sketch::Coming => panic!("{name} is coming"),
        Sketch::Unknown => panic!("{name} is unknown"),
    }
}

/// A black icon that fills a picture of 100 by 100.
fn big(more: Json) -> Photo {
    let mut layer = json!({"type": "icon", "w": 100, "h": 100});
    for (key, value) in more.as_object().unwrap() {
        layer[key] = value.clone();
    }
    photo(&[layer])
}

/// How many pixels are darker than half.
fn ink(photo: &Photo) -> usize {
    (0..100)
        .flat_map(|x| (0..100).map(move |y| (x, y)))
        .filter(|(x, y)| photo.dark(*x, *y) > 128)
        .count()
}

fn named(pack: Pack, name: &str) -> Option<&'static str> {
    icon(pack, name).map(|icon| icon.name)
}

#[test]
fn every_icon_in_every_pack_can_be_drawn() {
    for (pack, count) in PACKS.into_iter().zip([2212, 287, 1512]) {
        let shelf = shelf(pack);
        assert_eq!(shelf.entries.len(), count);
        let side = if pack == Pack::Phosphor { 256.0 } else { 24.0 };
        for entry in &shelf.entries {
            // Phosphor leaves the front out of icons that are only a back.
            for drawing in entry.drawings.iter().filter(|text| !text.is_empty()) {
                let path = read(drawing);
                let bounds = path.compute_tight_bounds();
                assert!(path.count_verbs() > 1, "{}", entry.name);
                let least = bounds.left.min(bounds.top);
                let most = bounds.right.max(bounds.bottom);
                // A few touch the edge and are a hair over it.
                let near = side * 0.02;
                assert!(
                    least > -near && most < side + near,
                    "{}: {bounds:?}",
                    entry.name
                );
            }
        }
    }
    assert_eq!(MATERIAL.entries.len(), 3949);
    assert!(MATERIAL.entries.iter().all(|entry| {
        entry.drawings.len() == 1 && u32::from_str_radix(entry.drawings[0], 16).is_ok()
    }));
}

#[test]
fn an_icon_goes_by_many_names() {
    for name in [
        "arrow-right",
        "ArrowRight",
        "arrow_right",
        "Arrow Right",
        "arrowRight",
        "LucideArrowRight",
        "arrow-right-icon",
        " arrow-right ",
    ] {
        assert_eq!(named(Pack::Lucide, name), Some("arrow-right"), "{name}");
    }
    assert_eq!(
        named(Pack::Lucide, "Grid3x3"),
        named(Pack::Lucide, "grid-3x3")
    );
    assert_eq!(named(Pack::Lucide, "Loader2"), Some("loader-circle"));
    assert_eq!(
        named(Pack::MaterialRounded, "PlayCircle"),
        Some("play_circle")
    );
    assert_eq!(
        named(Pack::MaterialSharp, "play-circle"),
        Some("play_circle")
    );
    assert_eq!(named(Pack::Lucide, "no-such-thing"), None);
    assert_eq!(named(Pack::Phosphor, ""), None);
}

#[test]
fn names_from_before_still_work() {
    for (old, new) in [
        ("home", "house"),
        ("trash-2", "trash"),
        ("alert-triangle", "triangle-exclamation-point"),
        ("more-horizontal", "ellipsis"),
        ("filter", "funnel"),
        ("edit", "square-pen"),
    ] {
        assert_eq!(named(Pack::Lucide, old), Some(new), "{old}");
    }
}

#[test]
fn logos_lucide_left_out_come_from_feather() {
    let github = icon(Pack::Lucide, "github").unwrap();
    assert_eq!((github.pack, github.name), (Pack::Feather, "github"));
    assert_eq!(icon(Pack::Feather, "sparkles").unwrap().pack, Pack::Lucide);
}

#[test]
fn phosphor_has_a_drawing_for_each_weight() {
    let area = |name: &str, weight: f32| {
        let drawing = sketch(Pack::Phosphor, name, weight);
        ink(&photographed(&drawing))
    };
    let weights = [100.0, 300.0, 400.0, 700.0].map(|weight| area("heart", weight));
    assert!(
        weights.is_sorted() && weights[0] < weights[3],
        "{weights:?}"
    );
    assert_eq!(area("heart-thin", 700.0), weights[0]);
    assert_eq!(area("heart-light", 700.0), weights[1]);
    assert_eq!(area("heart-regular", 700.0), weights[2]);
    assert_eq!(area("heart-bold", 100.0), weights[3]);
    assert!(area("heart-fill", 400.0) > weights[3] * 2);
    assert!(sketch(Pack::Phosphor, "heart", 400.0).back.is_none());
    assert!(
        sketch(Pack::Phosphor, "heart-duotone", 400.0)
            .back
            .is_some()
    );
}

fn photographed(drawing: &Drawing) -> Photo {
    let mut surface = skia_safe::surfaces::raster_n32_premul((100, 100)).unwrap();
    let canvas = surface.canvas();
    canvas.clear(skia_safe::Color::WHITE);
    canvas.draw_path(&drawing.outline(100.0, 100.0).path(), &Paint::default());
    develop(&surface.image_snapshot())
}

#[test]
fn heavier_lines_are_thicker() {
    let thick = [100, 200, 400, 700, 900].map(|weight| {
        let photo = big(json!({"icon": "minus", "weight": weight}));
        let dark: u32 = (0..100).map(|y| u32::from(photo.dark(50, y))).sum();
        f64::from(dark) / 255.0 / 100.0 * 24.0
    });
    let near = |(got, wanted): (&f64, f64)| (got - wanted).abs() < 0.06;
    let wanted = [1.0, 1.25, 2.0, 3.0, 3.0];
    assert!(thick.iter().zip(wanted).all(near), "{thick:?}");
}

#[test]
fn an_icon_keeps_its_shape_in_any_box() {
    let photo = photo(&[json!({"type": "icon", "icon": "square", "w": 100, "h": 40, "y": 30})]);
    let line: Vec<_> = (0..100).filter(|x| photo.dark(*x, 50) > 128).collect();
    assert!(line[0] >= 33 && line[line.len() - 1] <= 66, "{line:?}");
}

#[test]
fn a_fill_covers_the_whole_box_of_an_icon() {
    let photo = big(json!({"icon": "square",
        "fill": "linear-gradient(90deg, #FF0000 50%, #0000FF 50%)"}));
    assert!(photo.is((12, 50), "#FF0000") && photo.is((87, 50), "#0000FF"));
    let photo = big(json!({"icon": "square", "fill": "none"}));
    assert_eq!(ink(&photo), 0);
}

#[test]
fn the_back_of_a_two_tone_icon_is_faint() {
    let photo = big(json!({"pack": "phosphor", "icon": "square-duotone"}));
    assert!(
        (45..60).contains(&photo.dark(50, 50)),
        "{}",
        photo.dark(50, 50)
    );
    assert_eq!(photo.dark(17, 50), 255);
}

#[test]
fn an_unknown_icon_is_a_dashed_square() {
    let photo = big(json!({"icon": "no-such-thing"}));
    let red = |x: usize, y: usize| photo.is((x, y), "#D96C5F");
    let line = (0..100).filter(|x| red(*x, 12)).count();
    assert!((30..75).contains(&line), "{line}");
    assert!(!red(50, 50));
}

#[test]
fn an_icon_can_have_a_border_a_shadow_and_a_mask() {
    let plain = ink(&big(json!({"icon": "minus"})));
    let edged = ink(&big(json!({"icon": "minus",
        "stroke": {"paint": "#000000", "width": 4, "align": "outside"}})));
    assert!(edged > plain + 200, "{plain} {edged}");
    let photo = photo(&[json!({"type": "frame", "w": 100, "h": 100, "children": [
        {"type": "icon", "icon": "minus", "w": 100, "h": 100, "mask": true},
        {"type": "rect", "w": 50, "h": 100, "fill": "#000000"},
    ]})]);
    assert!(photo.dark(40, 50) > 250 && photo.dark(60, 50) == 0 && photo.dark(40, 60) == 0);
}

#[test]
fn material_symbols_come_from_their_font() {
    let area =
        |name: &str, weight| ink(&photographed(&sketch(Pack::MaterialRounded, name, weight)));
    let (thin, thick) = (area("favorite", 100.0), area("favorite", 700.0));
    assert!(thin > 100 && thick > thin * 2, "{thin} {thick}");
    let filled = area("favorite-fill", 400.0);
    assert!(filled > thick && filled == area("favorite_filled", 400.0));
    let drawing = sketch(Pack::MaterialRounded, "favorite", 400.0);
    let bounds = drawing.front.compute_tight_bounds();
    assert!(bounds.top > 100.0 && bounds.bottom < 900.0, "{bounds:?}");
}

#[test]
fn nothing_is_drawn_while_a_font_is_on_its_way() {
    let stock = Stock {
        fonts: Fonts::new(Symbols),
        ..Stock::default()
    };
    let draw = |pack: &str| {
        let nodes = stage(&[json!({"type": "icon", "pack": pack, "icon": "favorite",
            "w": 100, "h": 100})]);
        let shot = Shot {
            background: Some(zoba_file::Color::WHITE),
            ..Shot::of(&nodes[0])
        };
        let picture = Artist::new(&stock).picture(&[&nodes[0]], &shot, &Look::default());
        ink(&develop(&picture.unwrap()))
    };
    assert!(draw("material-rounded") > 500);
    assert_eq!(draw("material-sharp"), 0, "it is coming");
    assert_eq!(stock.fonts.coming().len(), 1);
    let nowhere = &icon_of(Pack::MaterialOutlined, "favorite", 400.0);
    let sketch = Icons::default().sketch(nowhere, &stock.fonts);
    assert!(matches!(sketch, Sketch::Unknown));
}

#[test]
fn drawings_are_made_once() {
    let (mut icons, fonts) = (Icons::default(), Fonts::default());
    let mut get = |name: &str| match icons.sketch(&icon_of(Pack::Lucide, name, 400.0), &fonts) {
        Sketch::Ready(drawing) => Some(drawing),
        _ => None,
    };
    assert!(Arc::ptr_eq(&get("heart").unwrap(), &get("heart").unwrap()));
    assert!(get("no-such-thing").is_none() && get("no-such-thing").is_none());
    for weight in 0..=u16::try_from(KEPT).unwrap() {
        icons.sketch(&icon_of(Pack::Lucide, "minus", f32::from(weight)), &fonts);
    }
    assert!(icons.drawn.len() < 10);
}

#[test]
fn icons_are_found_by_what_they_mean() {
    let first = |words: &str, pack| {
        let found = find_icons(words, Some(pack), 12);
        found.iter().map(|icon| icon.name).collect::<Vec<_>>()
    };
    assert_eq!(first("arrow right", Pack::Lucide)[0], "arrow-right");
    assert_eq!(first("home", Pack::Lucide)[0], "house");
    assert!(first("money", Pack::Lucide).contains(&"banknote"));
    assert_eq!(first("Trash!", Pack::Phosphor)[0], "trash");
    assert_eq!(first("play circle", Pack::MaterialSharp)[0], "play_circle");
    assert!(first("qwertyuiop", Pack::Lucide).is_empty());
}

#[test]
fn all_icons_can_be_listed() {
    let all = find_icons("", Some(Pack::Feather), 1000);
    assert_eq!(all.len(), 287);
    assert!(all.is_sorted_by_key(|icon| icon.name));
    let mixed = find_icons("heart", None, 200);
    assert_eq!(
        mixed[0],
        IconName {
            pack: Pack::Lucide,
            name: "heart"
        }
    );
    assert!(mixed.iter().any(|icon| icon.pack == Pack::Phosphor));
    assert!(mixed.iter().any(|icon| icon.pack == Pack::MaterialRounded));
}

proptest! {
    // Each case looks through 8,000 icons.
    #![proptest_config(zoba_file::testing::config(24))]

    /// Whatever way of writing names people use, the same icon comes back.
    #[test]
    fn code_names_lead_to_the_same_icon(at in any::<prop::sample::Index>(), pack in 0_usize..3) {
        let entries = &shelf(PACKS[pack]).entries;
        let name = entries[at.index(entries.len())].name;
        // Only the dashes tell it from `letters`.
        prop_assume!(name != "letter-s");
        let pascal: String = name
            .split('-')
            .map(|part| part[..1].to_uppercase() + &part[1..])
            .collect();
        prop_assert_eq!(named(PACKS[pack], &pascal), Some(name), "{}", pascal);
        prop_assert_eq!(named(PACKS[pack], &name.replace('-', "_")), Some(name));
    }

    #[test]
    fn any_words_can_be_looked_for(words in ".{0,20}") {
        prop_assert!(find_icons(&words, None, 5).len() <= 5);
        let _ = icon(Pack::Phosphor, &words);
    }
}

#[test]
fn no_two_icons_share_a_name() {
    for pack in PACKS.into_iter().chain([Pack::MaterialRounded]) {
        for entry in &shelf(pack).entries {
            assert_eq!(named(pack, entry.name), Some(entry.name));
        }
    }
}

#[test]
fn icons_can_be_svg_files() {
    let fonts = Fonts::new(Symbols);
    let svg = |pack: Pack, name: &str| icon_svg(pack, name, 400.0, &fonts);
    let options = resvg::usvg::Options::default();
    for (pack, name, side) in [
        (Pack::Lucide, "house", 24.0),
        (Pack::Feather, "github", 24.0),
        (Pack::Phosphor, "heart-duotone", 256.0),
        (Pack::MaterialRounded, "favorite", 960.0),
    ] {
        let svg = svg(pack, name).unwrap();
        let tree = resvg::usvg::Tree::from_str(&svg, &options).unwrap();
        assert!((tree.size().width() - side).abs() < 0.01, "{name}");
        let drawn = tree.root().bounding_box();
        assert!(
            drawn.width() > side / 2.0 && drawn.width() <= side,
            "{name}"
        );
    }
    // The faint half is faint here too.
    assert!(
        svg(Pack::Phosphor, "heart-duotone")
            .unwrap()
            .contains("0.2")
    );
    assert_eq!(svg(Pack::Lucide, "no such icon"), None);
    // Its font is on its way.
    assert_eq!(svg(Pack::MaterialSharp, "favorite"), None);
}

#[test]
fn an_icon_is_written_the_way_its_collection_wrote_it() {
    let fonts = Fonts::new(Symbols);
    let paths = |pack, name, weight| icon_paths(pack, name, weight, &fonts).unwrap();
    let left = paths(Pack::Lucide, "chevron-left", 400.0);
    let own = IconPaths {
        side: 24.0,
        paths: vec!["m15 18-6-6 6-6".into()],
        faint: Vec::new(),
        line: Some(2.0),
        is_filled: false,
    };
    assert_eq!(left, own);
    let says = |icon: &IconPaths| {
        let all = icon.attributes("red").into_iter();
        all.map(|(name, value)| format!("{name}={value}"))
            .collect::<Vec<_>>()
            .join(" ")
    };
    assert_eq!(
        says(&left),
        "viewBox=0 0 24 24 fill=none stroke=red stroke-width=2 stroke-linecap=round \
         stroke-linejoin=round"
    );
    assert_eq!(left.elements(), ["<path d=\"m15 18-6-6 6-6\"/>"]);
    assert!(says(&paths(Pack::Lucide, "chevron-left", 200.0)).contains("stroke-width=1.25"));
    let full = paths(Pack::Feather, "heart-fill", 400.0);
    assert!(says(&full).contains(" fill=red stroke=red "));
    // Those that are filled have no lines, and the back is faint and first.
    let two = paths(Pack::Phosphor, "heart-duotone", 400.0);
    assert_eq!(says(&two), "viewBox=0 0 256 256 fill=red");
    let elements = two.elements();
    let is_faint = |element: &String| element.starts_with("<path opacity=\"0.2\" d=");
    let faint: Vec<bool> = elements.iter().map(is_faint).collect();
    assert_eq!(faint, [true, false]);
    assert_eq!(paths(Pack::Phosphor, "heart", 700.0).faint, [""; 0]);
    let symbol = paths(Pack::MaterialRounded, "favorite", 400.0);
    assert_eq!(says(&symbol), "viewBox=0 0 960 960 fill=red");
    assert_eq!(
        icon_paths(Pack::Lucide, "no such icon", 400.0, &fonts),
        None
    );
}

#[test]
fn an_icon_is_known_by_its_paths_again() {
    let fonts = Fonts::default();
    let mut known = 0;
    for pack in [Pack::Lucide, Pack::Feather, Pack::Phosphor] {
        for own in find_icons("", Some(pack), usize::MAX) {
            let drawn = icon_paths(pack, own.name, 400.0, &fonts).unwrap();
            let Some((found, name, weight)) = icon_drawn_as(&drawn.paths) else {
                panic!("nobody knows {} in {pack:?}", own.name);
            };
            // Lucide has some that Feather drew as well, and some names stand
            // for the same drawing.
            let again = icon_paths(found.pack, &name, weight, &fonts).unwrap();
            assert_eq!(again.paths, drawn.paths, "{} in {pack:?}", own.name);
            known += usize::from(found == own);
        }
    }
    assert!(known > 3_300, "{known}");
    let bold = icon_paths(Pack::Phosphor, "house", 700.0, &fonts).unwrap();
    let (icon, name, weight) = icon_drawn_as(&bold.paths).unwrap();
    assert_eq!((icon.name, &*name, weight), ("house", "house", 700.0));
    let full = icon_paths(Pack::Phosphor, "house-fill", 400.0, &fonts).unwrap();
    assert_eq!(icon_drawn_as(&full.paths).unwrap().1, "house-fill");
    assert!(icon_drawn_as(&["M0 0h24v24H0z"]).is_none());
    assert!(icon_drawn_as::<&str>(&[]).is_none());
}

#[test]
fn the_thickness_of_lines_tells_their_weight() {
    for weight in [100.0, 200.0, 250.0, 300.0, 400.0, 600.0, 700.0] {
        assert!(
            (icon_weight(width(weight)) - weight).abs() < 0.01,
            "{weight}"
        );
    }
    assert_eq!(icon_weight(0.2), 100.0);
    assert_eq!(icon_weight(9.0), 700.0);
}

/// What another program makes of an icon.
fn read_back(svg: &str) -> Photo {
    let tree = resvg::usvg::Tree::from_str(svg, &resvg::usvg::Options::default()).unwrap();
    let mut pixels = resvg::tiny_skia::Pixmap::new(100, 100).unwrap();
    pixels.fill(resvg::tiny_skia::Color::WHITE);
    let scale = 100.0 / tree.size().width();
    let scale = resvg::tiny_skia::Transform::from_scale(scale, scale);
    resvg::render(&tree, scale, &mut pixels.as_mut());
    Photo::new(pixels.take(), 100)
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 96,
        rng_seed: proptest::test_runner::RngSeed::Fixed(24),
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    #[test]
    fn an_icon_looks_the_same_as_an_svg(
        at in any::<prop::sample::Index>(),
        pack in 0_usize..3,
        weight in prop::sample::select(vec![100.0_f32, 300.0, 400.0, 700.0]),
    ) {
        let pack = PACKS[pack];
        let all = find_icons("", Some(pack), usize::MAX);
        let name = all[at.index(all.len())].name;
        let read = read_back(&icon_svg(pack, name, weight, &Fonts::default()).unwrap());
        let own = big(json!({"pack": pack.word(), "icon": name, "weight": weight}));
        let places = (0..100).flat_map(|x| (0..100).map(move |y| (x, y)));
        // The other program only draws arcs nearly where they are, which shows
        // along the edges of thick lines.
        let apart = places.filter(|(x, y)| own.dark(*x, *y).abs_diff(read.dark(*x, *y)) > 128);
        let apart = apart.count();
        prop_assert!(apart < 150, "{apart} pixels of {name} in {pack:?} are off");
    }
}
