//
//  Zoba
//  svg_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

#![allow(clippy::unwrap_used, reason = "tests may be blunt")]

use std::sync::LazyLock;

use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use proptest::{prelude::*, sample::select};
use resvg::tiny_skia::{Color as Paper, Pixmap};
use serde_json::json;
use skia_safe::Color as Ink;
use zoba_doc::testing::design_with;
use zoba_draw::{Format, Look, Stock};
use zoba_file::Color;
use zoba_view::{Behind, Studio, Subject, Views, Wish};

use super::*;
use crate::{pixels::Pixels, testing};

static STUDIO: LazyLock<Studio> = LazyLock::new(|| Studio::with(Stock::default()).unwrap());

/// An SVG of 100 by 100.
fn svg(inside: &str) -> String {
    format!("<svg viewBox=\"0 0 100 100\" width=\"100\" height=\"100\">{inside}</svg>")
}

fn made(inside: &str) -> Drawing {
    let svg = svg(inside);
    STUDIO
        .draw(|artist| layers_of(svg.as_bytes(), None, artist))
        .unwrap()
}

/// The only layer.
fn one(inside: &str) -> Json {
    let mut layers = made(inside).layers;
    assert_eq!(layers.len(), 1, "{layers:?}");
    layers.remove(0)
}

/// How many pixels of the layers aren't in the SVG's picture near the same
/// place, or the other way round.
fn off(inside: &str) -> usize {
    const SCALE: f32 = 2.0;
    let drawing = made(inside);
    let frame = json!({"id": "frame001", "type": "frame", "w": drawing.width, "h": drawing.height,
        "fill": "#FFFFFF", "clip": true, "children": drawing.layers});
    let doc = design_with(&drawing.assets, &[frame]);
    let wish = Wish {
        scale: Some(SCALE),
        most: 1000,
        behind: Behind::Color(Color::WHITE),
        ..Wish::default()
    };
    let look = Look {
        snap: false,
        ..Look::default()
    };
    let subject = Subject::Alone(vec!["frame001".parse().unwrap()]);
    let view = Views::new(&STUDIO).of(&doc);
    let taken = view.picture(&subject, &wish, &look).unwrap();
    let got = Pixels::of(&taken.image).unwrap();
    let mut wanted = Pixmap::new(200, 200).unwrap();
    wanted.fill(Paper::WHITE);
    let tree = read_svg(svg(inside).as_bytes()).unwrap();
    let to = Transform::from_scale(SCALE, SCALE);
    resvg::render(&tree, to, &mut wanted.as_mut());
    let wanted = Pixels {
        width: 200,
        height: 200,
        data: wanted.take(),
    };
    assert_eq!((got.width, got.height), (200, 200));
    let missing = |own: &Pixels, other: &Pixels| {
        let places = (0..200).flat_map(|y| (0..200).map(move |x| (x, y)));
        let is_missing = |(x, y): &(usize, usize)| {
            let color = own.at(*x, *y);
            let near = |at: usize| at.saturating_sub(1)..=(at + 1).min(199);
            !near(*y).any(|y| near(*x).any(|x| testing::apart(color, other.at(x, y)) <= 40))
        };
        places.filter(is_missing).count()
    };
    missing(&got, &wanted).max(missing(&wanted, &got))
}

/// Draws an SVG and its layers, and expects the same picture and no patches.
fn is_same(inside: &str) {
    let assets = made(inside).assets;
    let is_patch = |asset: &Asset| asset.id.to_string().starts_with("effect");
    assert!(!assets.iter().any(is_patch), "{inside}");
    let off = off(inside);
    // Zoba cuts every layer along a clip, and not all of them together. The
    // Mac draws letters a little bolder than shapes.
    let most = match inside {
        text if text.contains("<text") => 350,
        cut if cut.contains("clip-path") => 100,
        _ => 40,
    };
    assert!(off <= most, "{off} pixels of {inside}");
}

fn photo() -> String {
    let photo = testing::drawn((40, 20), Ink::from_rgb(200, 30, 30), |canvas| {
        let right = skia_safe::Rect::from_xywh(20.0, 0.0, 20.0, 20.0);
        canvas.draw_rect(right, &testing::paint(Ink::from_rgb(20, 60, 200)));
        let corner = skia_safe::Rect::from_xywh(0.0, 0.0, 10.0, 10.0);
        canvas.draw_rect(corner, &testing::paint(Ink::from_rgb(240, 220, 40)));
    });
    let file = BASE64.encode(photo.file(Format::Png).unwrap());
    format!("href=\"data:image/png;base64,{file}\"")
}

#[test]
fn shapes_become_what_they_are() {
    let black = json!("#000000");
    for (svg, layer) in [
        (
            "<rect x='10' y='20' width='30' height='40'/>",
            json!({"type": "rect", "x": 10.0, "y": 20.0, "w": 30.0, "h": 40.0, "fill": black}),
        ),
        (
            "<rect x='10' y='20' width='30' height='40' rx='6' fill='none' stroke='#0a0'/>",
            json!({"type": "rect", "x": 10.0, "y": 20.0, "w": 30.0, "h": 40.0, "radius": 6.0,
                "stroke": {"paint": "#00AA00", "width": 1.0, "align": "center"}}),
        ),
        (
            "<circle cx='50' cy='50' r='3' fill='red' fill-opacity='.5'/>",
            json!({"type": "ellipse", "x": 47.0, "y": 47.0, "w": 6.0, "h": 6.0,
                "fill": "#FF000080"}),
        ),
        (
            "<ellipse cx='50' cy='50' rx='30' ry='10' transform='rotate(30 50 50)'/>",
            json!({"type": "ellipse", "x": 20.0, "y": 40.0, "w": 60.0, "h": 20.0,
                "rotate": 30.0, "fill": black}),
        ),
        (
            "<path d='M10 10H40V40H10Z'/>",
            json!({"type": "rect", "x": 10.0, "y": 10.0, "w": 30.0, "h": 30.0, "fill": black}),
        ),
        (
            "<g transform='translate(5) scale(2)'><path d='m10 10 20 0-10 10z'/></g>",
            json!({"type": "path", "x": 25.0, "y": 20.0, "d": "M25 20L65 20L45 40Z",
                "fill": black}),
        ),
        (
            "<path fill-rule='evenodd' d='M10 10h30v30h-30zM20 20h10v10h-10z'/>",
            json!({"type": "path", "x": 10.0, "y": 10.0, "rule": "evenodd", "fill": black,
                "d": "M10 10L40 10L40 40L10 40ZM20 20L30 20L30 30L20 30Z"}),
        ),
        (
            "<polyline points='10,90 50,10.5 90,90' fill='none' stroke='currentColor' \
             stroke-width='4' stroke-linecap='round' stroke-linejoin='bevel' \
             stroke-dasharray='6 2'/>",
            json!({"type": "path", "x": 10.0, "y": 10.5, "d": "M10 90L50 10.5L90 90",
                "stroke": {"paint": "#000000", "width": 4.0, "align": "center", "cap": "round",
                    "join": "bevel", "dash": [6.0, 2.0]}}),
        ),
    ] {
        assert_eq!(one(svg), layer, "{svg}");
    }
}

#[test]
fn it_fits_into_a_room() {
    let text = "<svg viewBox='0 0 40 20'><rect x='10' width='20' height='20' stroke='red'/></svg>";
    let fitted = |room| {
        let made = STUDIO.draw(|artist| layers_of(text.as_bytes(), Some(room), artist));
        let made = made.unwrap();
        let layer = &made.layers[0];
        let place = ["x", "y", "w", "h"].map(|key| layer[key].as_f64().unwrap());
        let width = layer["stroke"]["width"].as_f64().unwrap();
        ((made.width, made.height), place, width)
    };
    let wide = ((80.0, 40.0), [20.0, 0.0, 40.0, 40.0], 2.0);
    assert_eq!(fitted((80.0, 90.0)), wide);
    assert_eq!(fitted((900.0, 40.0)), wide);
}

#[test]
fn groups_stay_when_they_mean_something() {
    let two = "<rect width='9' height='9'/><rect x='20' width='9' height='9'/>";
    // Without a meaning there is no group.
    assert_eq!(
        made(&format!("<g><g id='g12'>{two}</g></g>")).layers.len(),
        2
    );
    let cart = one(&format!("<g id='Shopping_x20_cart'>{two}</g>"));
    assert_eq!(cart["name"], "Shopping cart");
    assert_eq!(cart["children"].as_array().unwrap().len(), 2);
    let faded = one(&format!(
        "<g opacity='.25' style='mix-blend-mode:multiply'>{two}</g>"
    ));
    assert_eq!(faded["opacity"], 0.25);
    assert_eq!(faded["blend"], "multiply");
    // One layer takes all of that itself, unless it has it already.
    let only = one("<g id='Dot' opacity='.5'><circle r='5'/></g>");
    assert_eq!(
        (&only["type"], &only["name"], &only["opacity"]),
        (&json!("ellipse"), &json!("Dot"), &json!(0.5))
    );
    let both = one("<g id='Outer'><circle r='5' id='Inner'/></g>");
    assert_eq!(
        (&both["type"], &both["children"][0]["name"]),
        (&json!("group"), &json!("Inner"))
    );
    // Nothing to see.
    assert_eq!(
        made("<g id='Empty'><path d='M0 0h9v9z' visibility='hidden'/></g>")
            .layers
            .len(),
        0
    );
}

#[test]
fn names_are_what_somebody_wrote() {
    for (id, own) in [
        ("Shopping_x20_cart", Some("Shopping cart")),
        ("Nav_bar", Some("Nav bar")),
        ("arrow-left", Some("arrow-left")),
        ("A_x26_B_xyz", Some("A&B xyz")),
        ("Größe_2", Some("Größe 2")),
        ("_x", Some("x")),
        ("path1234", None),
        ("Vector 3", None),
        ("SVGID_1_", None),
        ("clip-path-2", None),
        ("g", None),
        ("12", None),
        ("", None),
    ] {
        assert_eq!(name(id).as_deref(), own, "{id}");
    }
    assert_eq!(name(&"long ".repeat(20)), None);
}

#[test]
fn a_mask_is_only_there_when_it_hides_something() {
    let frame = "<clipPath id='c'><rect width='100' height='100'/></clipPath>";
    // As Figma writes a frame that clips.
    let whole = one(&format!(
        "{frame}<g clip-path='url(#c)'><circle cx='50' cy='50' r='60'/></g>"
    ));
    assert_eq!(whole["type"], "ellipse");
    let small = "<clipPath id='c'><circle cx='50' cy='50' r='20'/></clipPath>";
    let cut = one(&format!(
        "{small}<rect width='100' height='100' clip-path='url(#c)'/>"
    ));
    assert_eq!(
        cut["children"][0],
        json!({"type": "ellipse", "x": 30.0, "y": 30.0, "w": 40.0, "h": 40.0,
            "name": "Mask", "mask": true})
    );
    // What is hidden everywhere isn't there.
    let gone = made("<clipPath id='c'/><rect width='9' height='9' clip-path='url(#c)'/>");
    assert_eq!(gone.layers.len(), 0);
}

#[test]
fn what_is_drawn_looks_the_same() {
    let blend = "<linearGradient id='l' x1='0' y1='0' x2='1' y2='1'>\
        <stop stop-color='#f40'/><stop offset='.5' stop-color='#fc0'/>\
        <stop offset='1' stop-color='#06c' stop-opacity='.2'/></linearGradient>\
        <radialGradient id='r' cx='.4' cy='.3' r='.6' gradientTransform='rotate(20) scale(1 .6)'>\
        <stop stop-color='#fff'/><stop offset='1' stop-color='#214'/></radialGradient>";
    let user = "<linearGradient id='u' gradientUnits='userSpaceOnUse' x1='10' y1='30' x2='60' \
        y2='70' gradientTransform='skewX(20)'><stop stop-color='#0a0'/>\
        <stop offset='1' stop-color='#a0a'/></linearGradient>";
    for inside in [
        // Shapes, also when they are turned, flipped, stretched and skewed.
        "<rect x='20' y='30' width='50' height='30' rx='8' transform='rotate(25 45 45)'/>",
        "<rect x='20' y='30' width='50' height='30' rx='9' ry='4' stroke='red'/>",
        "<g transform='scale(1 -1) translate(0 -100)'><path d='M10 10C40 0 60 90 90 20Q60 60 10 10z'/></g>",
        "<g transform='skewX(20) scale(.8)'><rect x='10' y='20' width='60' height='50' rx='10'/></g>",
        "<path d='M20 50a30 20 30 1 0 60 0 10 10 0 0 1-60 0z' fill='#246'/>",
        "<path d='M50 5 61 40 98 40 68 62 79 96 50 75 21 96 32 62 2 40 39 40z' fill='gold' stroke='#630' stroke-width='3'/>",
        "<symbol id='s' viewBox='0 0 10 10'><circle cx='5' cy='5' r='4'/></symbol>\
         <use href='#s' width='40' height='40'/><use href='#s' x='40' y='40' width='60' height='60' fill='red'/>",
        "<svg x='20' y='20' width='50' height='50' viewBox='0 0 10 10'><rect width='8' height='30' fill='teal'/></svg>",
        // Borders.
        "<circle cx='50' cy='50' r='30' fill='none' stroke='#c08' stroke-width='12' \
         stroke-dasharray='90 200' transform='rotate(-90 50 50)'/>",
        "<circle cx='50' cy='50' r='30' fill='none' stroke='#c08' stroke-width='6' stroke-dasharray='40 20'/>",
        "<rect x='20' y='20' width='60' height='40' fill='none' stroke='#06c' stroke-width='6' \
         stroke-dasharray='70 300' stroke-linecap='round'/>",
        "<path d='M10 50H90' stroke='#06c' stroke-width='8' stroke-dasharray='12 6' stroke-dashoffset='7'/>",
        "<g transform='scale(1 .4)'><circle cx='50' cy='120' r='40' fill='#eee' stroke='#222' stroke-width='14'/></g>",
        "<path d='M20 80L50 20L80 80' fill='none' stroke='#222' stroke-width='14' stroke-linejoin='round' stroke-linecap='square'/>",
        "<circle cx='50' cy='50' r='30' fill='#fd0' stroke='#222' stroke-width='14' paint-order='stroke'/>",
        // Colours.
        &format!("{blend}<rect x='10' y='20' width='80' height='40' fill='url(#l)'/>"),
        &format!(
            "{blend}<rect x='10' y='20' width='80' height='40' fill='url(#l)' transform='rotate(30 50 40)'/>"
        ),
        &format!("{blend}<ellipse cx='50' cy='50' rx='45' ry='30' fill='url(#r)'/>"),
        &format!(
            "{blend}<path d='M10 90Q50 0 90 90' fill='none' stroke='url(#l)' stroke-width='10'/>"
        ),
        &format!("{blend}<path d='M10 50H90' fill='none' stroke='url(#l)' stroke-width='10'/>"),
        &format!("{user}<path d='M10 50H90' fill='none' stroke='url(#u)' stroke-width='10'/>"),
        &format!(
            "{user}<g transform='rotate(10) scale(1.2 .8)'><circle cx='50' cy='50' r='35' fill='url(#u)'/></g>"
        ),
        &format!(
            "{user}<g transform='translate(100) scale(-1 1) rotate(15)'><rect x='20' y='10' width='60' height='40' fill='url(#u)'/></g>"
        ),
        "<rect width='60' height='60' fill='#fc0'/><rect x='30' y='30' width='60' height='60' fill='#0cf' style='mix-blend-mode:multiply'/>",
        "<g opacity='.5'><rect width='60' height='60' fill='red'/><rect x='30' y='30' width='60' height='60'/></g>",
    ] {
        is_same(inside);
    }
}

#[test]
fn masks_and_effects_look_the_same() {
    let under =
        "<rect width='100' height='100' fill='#e33'/><circle cx='70' cy='60' r='30' fill='#24c'/>";
    let shadow = "<feFlood flood-opacity='0' result='BackgroundImageFix'/>\
        <feColorMatrix in='SourceAlpha' type='matrix' values='0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 127 0' result='hardAlpha'/>\
        <feMorphology radius='3' operator='dilate' in='SourceAlpha' result='effect1_dropShadow'/>\
        <feOffset dx='4' dy='8'/><feGaussianBlur stdDeviation='4'/><feComposite in2='hardAlpha' operator='out'/>\
        <feColorMatrix type='matrix' values='0 0 0 0 0.6 0 0 0 0 0 0 0 0 0 0.2 0 0 0 0.5 0'/>\
        <feBlend mode='normal' in2='BackgroundImageFix' result='effect1_dropShadow'/>\
        <feBlend mode='normal' in='SourceGraphic' in2='effect1_dropShadow' result='shape'/>";
    let inner = "<feColorMatrix in='SourceAlpha' type='matrix' values='0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 127 0' result='hardAlpha'/>\
        <feOffset dy='6'/><feGaussianBlur stdDeviation='3'/><feComposite in2='hardAlpha' operator='arithmetic' k2='-1' k3='1'/>\
        <feColorMatrix type='matrix' values='0 0 0 0 1 0 0 0 0 1 0 0 0 0 1 0 0 0 0.8 0'/>\
        <feBlend mode='normal' in2='shape' result='effect2_innerShadow'/>";
    let card = "<rect x='25' y='25' width='50' height='40' rx='8' fill='#38f'/>";
    let filter = |steps: &str| {
        format!(
            "<filter id='f' x='-1' y='-1' width='3' height='3' color-interpolation-filters='sRGB'>{steps}</filter>"
        )
    };
    for inside in [
        // Clips.
        &format!(
            "<clipPath id='c'><circle cx='50' cy='50' r='40'/></clipPath><g clip-path='url(#c)'>{under}</g>"
        ),
        &format!(
            "<clipPath id='c' transform='rotate(20 50 50)'><rect x='20' y='20' width='50' height='30' rx='5'/>\
                  <circle cx='60' cy='70' r='20'/></clipPath><g clip-path='url(#c)'>{under}</g>"
        ),
        &format!(
            "<clipPath id='c' clipPathUnits='objectBoundingBox'><path d='M0 0H1V1H0zM.3 .3H.7V.7H.3z' clip-rule='evenodd'/></clipPath>\
                  <g clip-path='url(#c)' transform='translate(10 10) scale(.8)'>{under}</g>"
        ),
        // Masks, by light and by solidity.
        &format!(
            "<mask id='m' maskUnits='userSpaceOnUse' x='0' y='0' width='100' height='100'>\
                  <rect x='10' y='10' width='70' height='60' rx='12' fill='white' stroke='white' stroke-width='8'/></mask><g mask='url(#m)'>{under}</g>"
        ),
        &format!(
            "<linearGradient id='l'><stop stop-color='#fff'/><stop offset='1'/></linearGradient>\
                  <mask id='m'><rect width='100' height='100' fill='url(#l)'/></mask><g mask='url(#m)'>{under}</g>"
        ),
        &format!(
            "<mask id='m' style='mask-type:alpha'><circle cx='40' cy='40' r='30' fill='#d0d0d080'/>\
                  <circle cx='70' cy='70' r='20'/></mask><g mask='url(#m)'>{under}</g>"
        ),
        // Effects.
        &format!("<g style='filter:drop-shadow(3px 5px 4px #a0f8)'>{card}</g>"),
        &format!("<g style='filter:blur(5px)'>{card}</g>"),
        &format!("{}<g filter='url(#f)'>{card}</g>", filter(shadow)),
        &format!(
            "{}<g filter='url(#f)'>{card}</g>",
            filter(&format!("{shadow}{inner}"))
        ),
        &format!(
            "{}<g filter='url(#f)' transform='scale(.8)'>{card}</g>",
            filter(
                "<feGaussianBlur in='SourceAlpha' stdDeviation='4'/><feOffset dx='6' dy='6'/>\
             <feComponentTransfer><feFuncA type='linear' slope='.4'/></feComponentTransfer>\
             <feMerge><feMergeNode/><feMergeNode in='SourceGraphic'/></feMerge>"
            )
        ),
        &format!(
            "{}<g filter='url(#f)'>{card}<circle cx='50' cy='70' r='10' fill='#fa0'/></g>",
            filter(
                "<feGaussianBlur stdDeviation='6' result='b'/>\
             <feMerge><feMergeNode in='b'/><feMergeNode in='SourceGraphic'/></feMerge>"
            )
        ),
    ] {
        is_same(inside);
    }
}

#[test]
fn pictures_look_the_same() {
    let photo = photo();
    let image = |rest: &str| format!("<image {photo} {rest}/>");
    let pattern = |rest: &str, content: &str| {
        format!(
            "<pattern id='p' width='1' height='1' {rest}>{content}</pattern>\
                 <rect x='10' y='20' width='60' height='40' rx='10' fill='url(#p)'/>"
        )
    };
    for inside in [
        image("x='10' y='20' width='80' height='40'"),
        image("x='10' y='20' width='80' height='60' preserveAspectRatio='xMidYMid slice'"),
        image("x='10' y='20' width='60' height='30' transform='rotate(30 40 35)'"),
        image("x='-90' y='20' width='60' height='30' transform='scale(-1 1)'"),
        image("x='10' y='-80' width='60' height='30' transform='rotate(10) scale(1 -1)'"),
        // As Figma writes the picture of a shape.
        pattern(
            "patternContentUnits='objectBoundingBox'",
            &image("width='40' height='20' transform='matrix(.04 0 0 .06 -.3 -.1)'"),
        ),
        pattern(
            "patternUnits='objectBoundingBox' viewBox='0 0 40 20' preserveAspectRatio='none'",
            &image("width='40' height='20'"),
        ),
    ] {
        is_same(&inside);
    }
    let cut = one(&pattern(
        "patternContentUnits='objectBoundingBox'",
        &image("width='40' height='20' transform='matrix(.04 0 0 .06 -.3 -.1)'"),
    ));
    assert_eq!(cut["radius"], 10.0);
    assert_eq!(
        cut["fill"]["crop"],
        json!([0.1875, 0.08333, 0.8125, 0.91667])
    );
}

#[test]
fn what_no_layer_can_do_is_a_small_picture() {
    for inside in [
        "<filter id='f'><feTurbulence baseFrequency='.1'/></filter><rect x='20' y='20' width='50' height='50' filter='url(#f)'/>",
        "<pattern id='p' width='10' height='10' patternUnits='userSpaceOnUse'><circle cx='5' cy='5' r='3'/></pattern>\
         <g transform='rotate(10)'><rect x='20' y='20' width='50' height='50' fill='url(#p)'/></g>",
        "<linearGradient id='l' x2='.2' spreadMethod='reflect'><stop stop-color='red'/><stop offset='1'/></linearGradient>\
         <circle cx='50' cy='50' r='40' fill='url(#l)'/>",
        "<radialGradient id='r' fx='.2'><stop stop-color='#fff'/><stop offset='1'/></radialGradient>\
         <g transform='translate(10 20)'><g transform='scale(1.5)'><circle cx='25' cy='25' r='20' fill='url(#r)'/></g></g>",
        "<mask id='m'><rect width='100' height='100' fill='#fff'/><circle cx='50' cy='50' r='20'/></mask>\
         <rect x='10' y='10' width='80' height='80' fill='#07c' mask='url(#m)'/>",
        "<clipPath id='a'><rect width='50' height='100'/></clipPath><clipPath id='b' clip-path='url(#a)'><circle cx='50' cy='50' r='40'/></clipPath>\
         <rect width='100' height='100' fill='#07c' clip-path='url(#b)'/>",
    ] {
        assert_eq!(made(inside).assets.len(), 1, "{inside}");
        let off = off(inside);
        assert!(off <= 30, "{off} pixels of {inside}");
    }
    // What such a mask hides is still a shape.
    let hidden = one(
        "<mask id='m'><rect width='100' height='100' fill='#fff'/><circle cx='50' cy='50' r='20'/></mask>\
         <rect x='10' y='10' width='80' height='80' fill='#07c' mask='url(#m)'/>",
    );
    assert_eq!(hidden["children"][1]["fill"], "#0077CC");
    // A blend stays when what is blended is a picture.
    let blend = one("<filter id='f'><feTurbulence baseFrequency='.1'/></filter>\
         <g style='mix-blend-mode:screen' filter='url(#f)'><rect width='50' height='50'/></g>");
    assert_eq!(blend["blend"], "screen");
    // Out of sight there is nothing.
    assert_eq!(
        made(
            "<filter id='f'><feTurbulence/></filter>\
         <rect x='200' width='50' height='50' filter='url(#f)'/>"
        )
        .layers
        .len(),
        0
    );
}

#[test]
fn text_stays_text() {
    let start = "<g font-family='Inter' font-size='10'>";
    let words = |inside: &str| one(&format!("{start}{inside}</g>"));
    let title =
        words("<text x='10' y='30' font-weight='600' fill='#246' id='Title'>Bills  due</text>");
    assert_eq!(
        (
            &title["text"],
            &title["font"],
            &title["size"],
            &title["weight"],
            &title["fill"]
        ),
        (
            &json!("Bills due"),
            &json!("Inter"),
            &json!(10.0),
            &json!(600.0),
            &json!("#224466")
        )
    );
    assert_eq!(
        (&title["type"], &title["name"], &title["x"]),
        (&json!("text"), &json!("Title"), &json!(10.0))
    );
    let middle = words("<text x='50' y='30' text-anchor='middle'>Middle</text>");
    let (x, w) = (middle["x"].as_f64().unwrap(), 34.0);
    assert!((x + w / 2.0 - 50.0).abs() < 1.5, "{x}");
    assert_eq!(middle["textAlign"], "center");
    // Some words that look different.
    let mixed =
        words("<text x='10' y='30'>Pay <tspan font-style='italic' fill='red'>now</tspan>!</text>");
    let runs = mixed["runs"].as_array().unwrap();
    let texts: Vec<_> = runs
        .iter()
        .map(|run| run["text"].as_str().unwrap())
        .collect();
    assert_eq!(texts, ["Pay ", "now", "!"]);
    assert_eq!(
        (&runs[1]["italic"], &runs[1]["fill"]),
        (&json!(true), &json!("#FF0000"))
    );
    // Lines below each other are one text, and others are not.
    let lines = words(
        "<text x='10' y='30'>One<tspan x='10' dy='14'>Two</tspan><tspan x='10' dy='14'>Three</tspan></text>",
    );
    assert_eq!(
        (&lines["text"], &lines["lineHeight"]),
        (&json!("One\nTwo\nThree"), &json!(1.4))
    );
    let apart = made(&format!(
        "{start}<text x='10' y='30'>One<tspan x='60'>Two</tspan></text></g>"
    ));
    assert_eq!(apart.layers.len(), 2);
    // Letters that each have a place of their own.
    let single = words("<text x='10 17.6 23.7' y='30'>One</text>");
    assert_eq!(single["text"], "One");
    let first =
        words("<text x='10' y='30' font-family='No such font, Courier New, serif'>One</text>");
    assert_eq!(first["font"], "Courier New");
    let none = words("<text x='10' y='30' font-family='No such font'>One</text>");
    assert_eq!(none["font"], "No such font");
    let own = words("<text x='10' y='30' font-family='-apple-system, Roboto'>One</text>");
    assert_eq!(own["font"], "-apple-system");
}

#[test]
fn text_looks_the_same() {
    let blend = "<linearGradient id='l'><stop stop-color='#f40'/><stop offset='1' stop-color='#06c'/></linearGradient>";
    for inside in [
        "<text x='5' y='40'>Bills due</text>",
        "<text x='95' y='40' text-anchor='end' font-weight='700'>Bills due</text>",
        "<text x='50' y='50' text-anchor='middle' dominant-baseline='central'>Middle</text>",
        "<text x='5' y='30' letter-spacing='2' text-decoration='underline'>Wide</text>",
        "<text x='5' y='30'>One<tspan x='5' dy='1.2em'>Two gg</tspan><tspan x='5' dy='1.2em'>Three</tspan></text>",
        "<text x='50' y='30' text-anchor='middle'>One<tspan x='50' dy='26' font-weight='800'>Second</tspan></text>",
        "<g transform='rotate(-90 50 50)'><text x='20' y='55'>Upright</text></g>",
        "<g transform='translate(10 10) scale(1.5)'><text x='0' y='30' font-size='12'>Scaled</text></g>",
        &format!("{blend}<text x='5' y='50' fill='url(#l)' font-weight='800'>Colours</text>"),
        "<text x='5' y='40' fill-opacity='.5'>A <tspan fill='#c00' font-weight='800'>red</tspan> one</text>",
        // These are only shapes.
        "<text x='5' y='50' fill='#fd0' stroke='#222' font-weight='800'>Edges</text>",
        "<text x='5' y='50' rotate='10 -10'>Wobbly</text>",
        "<text x='5' y='50' dx='0 3 6 9'>Loose</text>",
        "<g transform='skewX(-20)'><text x='30' y='50'>Skewed</text></g>",
        "<text x='5' y='50'>x<tspan baseline-shift='super' font-size='10'>2</tspan></text>",
        "<path id='way' d='M10 60Q50 10 90 60'/><text font-size='12'><textPath href='#way'>Around the bend</textPath></text>",
    ] {
        is_same(&format!(
            "<g font-family='Inter' font-size='20' font-optical-sizing='none'>{inside}</g>"
        ));
    }
}

#[test]
fn it_says_what_is_wrong() {
    let why = |svg: &str| {
        let made = STUDIO.draw(|artist| layers_of(svg.as_bytes(), None, artist));
        made.unwrap_err().to_string()
    };
    assert!(why("<svg><g></svg>").starts_with("the SVG can't be read: "));
    assert!(why("Rent").starts_with("the SVG can't be read: "));
}

fn color() -> impl Strategy<Value = String> {
    (any::<[u8; 3]>(), 40u8..=255)
        .prop_map(|([r, g, b], a)| format!("rgba({r},{g},{b},{:.2})", f32::from(a) / 255.0))
}

fn paint() -> impl Strategy<Value = (String, String)> {
    let stops = (color(), color(), color(), 0.1..0.9f64);
    let blend = (
        stops,
        any::<[u8; 4]>(),
        5..80i32,
        any::<bool>(),
        0..10_000u32,
    )
        .prop_map(|((a, b, c, at), places, turn, is_round, id)| {
            let [x1, y1, x2, y2] = places.map(|place| f32::from(place) / 255.0);
            let turn = format!("gradientTransform='rotate({turn}) scale(1 .7)'");
            let stops = format!(
                "<stop stop-color='{a}'/><stop offset='{at:.2}' stop-color='{b}'/>\
                 <stop offset='1' stop-color='{c}'/>"
            );
            let blend = if is_round {
                format!(
                    "<radialGradient id='b{id}' cx='{x1}' cy='{y1}' fx='{x1}' fy='{y1}' \
                         r='.5' {turn}>{stops}</radialGradient>"
                )
            } else {
                let x2 = x2 + 0.3;
                format!(
                    "<linearGradient id='b{id}' x1='{x1}' y1='{y1}' x2='{x2}' y2='{y2}' \
                         {turn}>{stops}</linearGradient>"
                )
            };
            (blend, format!("url(#b{id})"))
        });
    prop_oneof![2 => color().prop_map(|color| (String::new(), color)), 1 => blend]
}

fn shape() -> impl Strategy<Value = String> {
    let place = || 5..60i32;
    let size = || 8..60i32;
    let shape = prop_oneof![
        (place(), place(), size(), size(), 0..20i32).prop_map(|(x, y, w, h, r)| format!(
            "<rect x='{x}' y='{y}' width='{w}' height='{h}' rx='{r}'"
        )),
        (place(), place(), size(), size())
            .prop_map(|(x, y, w, h)| format!("<ellipse cx='{x}' cy='{y}' rx='{w}' ry='{h}'")),
        prop::collection::vec((place(), place(), place(), place(), place(), place()), 1..4)
            .prop_map(|curves| {
                let curves = curves
                    .iter()
                    .map(|(a, b, c, d, e, f)| format!("C{a} {b} {c} {d} {e} {f}"));
                format!("<path d='M10 10{}'", curves.collect::<String>())
            }),
    ];
    let border = (
        paint(),
        1..12i32,
        select(vec!["butt", "round", "square"]),
        any::<bool>(),
    );
    let border = border.prop_map(|((defs, paint), width, cap, is_dashed)| {
        let dash = if is_dashed {
            " stroke-dasharray='30 17'"
        } else {
            ""
        };
        (
            defs,
            format!(
                " stroke='{paint}' stroke-width='{width}' stroke-linecap='{cap}' \
                        stroke-linejoin='round'{dash}"
            ),
        )
    });
    let move_ = prop_oneof![
        Just(String::new()),
        (-60..60i32).prop_map(|turn| format!(" transform='rotate({turn} 50 50)'")),
        (5..15i32, 5..15i32).prop_map(|(x, y)| format!(
            " transform='scale({} {})'",
            f64::from(x) / 10.0,
            f64::from(y) / 10.0
        )),
        (-30..30i32).prop_map(|by| format!(" transform='translate(100) scale(-1 1) skewX({by})'")),
    ];
    (shape, paint(), prop::option::of(border), move_).prop_map(
        |(shape, (defs, fill), border, by)| {
            let (more, border) = border.unwrap_or_default();
            format!("{defs}{more}{shape} fill='{fill}'{border}{by}/>")
        },
    )
}

fn drawing() -> impl Strategy<Value = String> {
    shape().prop_recursive(3, 12, 4, |inner| {
        let turn = -40..40i32;
        let children = prop::collection::vec(inner, 1..4);
        (children, turn, 3..=10u8, any::<bool>()).prop_map(|(children, turn, solid, is_cut)| {
            let children = children.concat();
            let solid = f32::from(solid) / 10.0;
            let (cut, by) = if is_cut {
                (
                    "<clipPath id='cut'><circle cx='45' cy='55' r='40'/></clipPath>",
                    " clip-path='url(#cut)'",
                )
            } else {
                ("", "")
            };
            format!(
                "{cut}<g opacity='{solid}' transform='translate(5 5) rotate({turn} 50 50) \
                     scale(.9)'{by}>{children}</g>"
            )
        })
    })
}

proptest! {
    #![proptest_config(zoba_file::testing::config(96))]

    #[test]
    fn any_drawing_looks_the_same(inside in drawing()) {
        let off = off(&inside);
        prop_assert!(off <= 120, "{} pixels of {}", off, inside);
    }

    #[test]
    fn nothing_breaks_it(text in "(<(g|path|rect|text|use|svg|mask)( (d|x|width|transform|fill)='[ -%(-;A-z]{0,12}')*/?>|</g>|a){0,8}") {
        let _ = STUDIO.draw(|artist| layers_of(svg(&text).as_bytes(), None, artist));
    }
}
