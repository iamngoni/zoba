//
//  Zoba
//  camera_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for pictures of a design.

use serde_json::json;
use skia_safe::{Data, ImageInfo, images::raster_from_data};
use zoba_doc::testing::map;

use super::*;
use crate::testing::{Asks as _, HOME, Office, button, office, pictures, screen};

fn ask(json: &Json) -> Answer<Ask> {
    Ask::read(&mut Args::new(map(json)))
}

#[test]
fn how_big_a_picture_is_can_be_said_in_several_ways() {
    let most = |size: Json| ask(&json!({"size": size})).map(|ask| ask.wish.most);
    assert_eq!(ask(&json!({})).unwrap().wish.most, 1_200);
    assert_eq!(most(json!("overview")), Ok(700));
    assert_eq!(most(json!("detail")), Ok(2_000));
    assert_eq!(most(json!(true)), Ok(2_000));
    assert_eq!(most(json!("640")), Ok(640));
    assert_eq!(most(json!(640.4)), Ok(640));
    assert_eq!(most(json!(1_000_000)), Ok(8_000));
    let wrong = "`size` is \"overview\", \"detail\" or pixels, not ";
    assert_eq!(most(json!("huge")), Err(format!("{wrong}\"huge\"")));
    assert_eq!(most(json!(3)), Err(format!("{wrong}`3`")));
    let scale = ask(&json!({"scale": 2})).unwrap().wish;
    assert_eq!((scale.scale, scale.most), (Some(2.0), 8_000));
    let both = ask(&json!({"scale": 2, "size": 500})).unwrap().wish;
    assert_eq!((both.scale, both.most), (Some(2.0), 500));
    assert_eq!(
        ask(&json!({"scale": 0})).unwrap_err(),
        "`scale` has to be above zero"
    );
    assert_eq!(
        ask(&json!({"area": {"w": 10}})).unwrap_err(),
        "`area` takes {x, y, w, h}, in units"
    );
}

#[test]
fn each_layer_gets_a_picture_with_what_it_shows() {
    let (_office, _, agent) = office(&[screen(), button()[0].clone()]);
    let reply = agent.ask(
        "screenshot",
        json!({"file": HOME, "layers": ["Home", "Button"]}),
    );
    let [home, button] = &pictures(&reply)[..] else {
        panic!("two pictures: {}", reply.words())
    };
    let words = reply.words();
    assert!(
        words.starts_with(
            "frame \"Home\" (screen01): 300×400 at 0,0 on the page, 2 pixels to a unit"
        ),
        "{words}"
    );
    assert_eq!((home.w, home.h), (600, 800));
    assert_eq!(home.at(10, 10), "#FFFFFF");
    assert_eq!(home.at(300, 160), "#EEF2F0");
    // Its corners are round, and what is behind it is the page.
    assert_eq!(button.at(button.w / 2, 4), "#1E4B3C");
    assert_ne!(button.at(0, 0), "#1E4B3C");
}

#[test]
fn without_a_layer_it_is_the_page() {
    let (office, _, agent) = office(&[screen(), button()[0].clone()]);
    let reply = agent.ask("screenshot", json!({"file": HOME, "size": "overview"}));
    assert!(
        reply.words().starts_with("page \"Page 1\": "),
        "{}",
        reply.words()
    );
    assert_eq!(pictures(&reply).len(), 1);
    // From too far away nothing can be read, and it says so.
    let mut far = button()[0].clone();
    far["x"] = json!(9_000);
    office.add("far.zob", &[screen(), far]);
    let words = agent.told("screenshot", json!({"file": "far.zob"}));
    assert!(
        words.contains("\nThe 2 layers on the page are small here. Give some of them"),
        "{words}"
    );
    office.add("blank.zob", &[]);
    let why = agent.refused("screenshot", json!({"file": "blank.zob"}));
    assert_eq!(why, "there is nothing on the page");
}

#[test]
fn a_part_of_a_layer_can_be_looked_at() {
    let (_office, _, agent) = office(&[screen()]);
    let reply = agent.ask(
        "screenshot",
        json!({"file": HOME, "layers": "Card", "area": {"x": 2, "y": 20, "w": 10, "h": 5}, "scale": 4}),
    );
    let words = reply.words();
    assert!(
        words.starts_with("Part of frame \"Card\" (card0001): 10×5 at 22,"),
        "{words}"
    );
    let pictures = pictures(&reply);
    assert_eq!((pictures[0].w, pictures[0].h), (40, 20));
    assert_eq!(pictures[0].at(1, 10), "#EEF2F0");
    let area = json!({"w": 10, "h": 10});
    let page = agent.told(
        "screenshot",
        json!({"file": HOME, "layers": "page0001", "area": area}),
    );
    assert!(
        page.starts_with("Part of page \"Page 1\": 10×10 at 0,0"),
        "{page}"
    );
    let why = |layers: Json| {
        agent.refused(
            "screenshot",
            json!({"file": HOME, "layers": layers, "area": area}),
        )
    };
    assert_eq!(
        why(json!([])),
        "`area` is a part of a layer or page, so give that too"
    );
    assert_eq!(
        why(json!(["Rent", "Fibre"])),
        "`area` is a part of one layer or page, not of several"
    );
    agent.run("update('Rent', {hidden: true})");
    assert_eq!(why(json!("Rent")), "text \"Rent\" (rent0001) is hidden");
}

#[test]
fn layers_can_be_alone_or_together() {
    let (_office, _, agent) = office(&[screen(), button()[0].clone()]);
    let take = |more: Json| {
        let mut args = json!({"file": HOME, "layers": ["Rent", "Fibre"], "margin": 4});
        args.as_object_mut().unwrap().extend(map(&more));
        agent.ask("screenshot", args)
    };
    assert_eq!(pictures(&take(json!({}))).len(), 2);
    let both = take(json!({"together": true}));
    assert_eq!(pictures(&both).len(), 1);
    assert!(
        both.words()
            .starts_with("text \"Rent\" (rent0001), text \"Fibre\" (fibre001): ")
    );
    let behind = |reply: &Reply| pictures(reply)[0].at(1, 1);
    assert_eq!(behind(&both), "#EEF2F0");
    let alone = take(json!({"alone": true, "background": "#102030"}));
    assert_eq!(behind(&alone), "#102030");
    let nothing = take(json!({"alone": true, "background": "none"}));
    assert_eq!(behind(&nothing), "#00000000");
    let why = take(json!({"background": "bluish"}));
    assert_eq!(why.words(), "`bluish` isn't a colour");
    agent.run("insert(addPage('Ideas'), {type: 'rect', name: 'Idea', w: 10, h: 10})");
    let why = |layers: Json| {
        agent.refused(
            "screenshot",
            json!({"file": HOME, "layers": layers, "together": true}),
        )
    };
    assert_eq!(
        why(json!(["Rent", "Idea"])),
        "layers on different pages can't be in one picture"
    );
    assert_eq!(
        why(json!(["Rent", "Ideas"])),
        "pages can't be in one picture. Leave out `together`"
    );
}

#[test]
fn a_theme_is_only_for_the_picture() {
    let (_office, design, agent) = office(&[screen()]);
    agent.run(
        "setVariables({paper: {light: '#FAFAFA', dark: '#111111'}});
         setAxes({...axes(), size: ['small', 'large']});
         update('Home', {fill: '$paper', theme: {size: 'large'}})",
    );
    let before = design.now().revision;
    let corner = |more: Json| {
        let mut args = json!({"file": HOME, "layers": ["Home"]});
        args.as_object_mut().unwrap().extend(map(&more));
        pictures(&agent.ask("screenshot", args))[0].at(3, 3)
    };
    assert_eq!(corner(json!({})), "#FAFAFA");
    assert_eq!(corner(json!({"theme": {"mode": "dark"}})), "#111111");
    // The word is enough when only one axis has it.
    assert_eq!(corner(json!({"theme": "dark"})), "#111111");
    assert_eq!(
        corner(json!({"alone": true, "background": "$paper", "layers": ["Rent"]})),
        "#FAFAFA"
    );
    assert_eq!(design.now().revision, before);
    let why = agent.refused(
        "screenshot",
        json!({"file": HOME, "layers": ["Home"], "theme": {"mode": "dusk"}}),
    );
    assert_eq!(
        why,
        "there is no theme `mode: dusk`. `mode` is light or dark"
    );
}

#[test]
fn there_are_only_so_many_pictures_at_a_time() {
    let layers: Vec<Json> = (0..11)
        .map(|at| json!({"id": format!("tile00{at:02}"), "type": "rect", "x": at * 20, "w": 10, "h": 10, "fill": "#000000"}))
        .collect();
    let (_office, _, agent) = office(&layers);
    let all: Vec<_> = layers.iter().map(|layer| layer["id"].clone()).collect();
    let why = agent.refused("screenshot", json!({"file": HOME, "layers": all}));
    assert_eq!(
        why,
        "that is 11 pictures, and 10 is the most at a time. Give fewer, or set `together` to have \
         them all in one"
    );
    let together = agent.ask(
        "screenshot",
        json!({"file": HOME, "layers": all, "together": true}),
    );
    assert_eq!(pictures(&together).len(), 1);
}

#[test]
fn earlier_versions_can_be_looked_at() {
    let (_office, design, agent) = office(&[screen()]);
    let before = design.now().revision;
    agent.run("update('Home', {fill: '#102030'})");
    let corner = |version: Option<u64>| {
        let args = json!({"file": HOME, "layers": ["Home"], "version": version});
        pictures(&agent.ask("screenshot", args))[0].at(3, 3)
    };
    assert_eq!(corner(None), "#102030");
    assert_eq!(corner(Some(before)), "#FFFFFF");
}

#[test]
fn heavy_pictures_are_packed_tighter() {
    let side = 1_000;
    let info = ImageInfo::new_n32((side, side), skia_safe::AlphaType::Premul, None);
    // Noise is what no PNG gets smaller.
    let mut state = 1_u32;
    let mut noise: Vec<u8> = (0..info.compute_min_byte_size())
        .map(|_| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            state.to_be_bytes()[0]
        })
        .collect();
    noise
        .iter_mut()
        .skip(3)
        .step_by(4)
        .for_each(|alpha| *alpha = 255);
    let image = raster_from_data(&info, Data::new_copy(&noise), info.min_row_bytes()).unwrap();
    let taken = Taken {
        image,
        area: Rect::new(0.0, 0.0, 10.0, 10.0),
        scale: 100.0,
    };
    let (data, mime) = packed(&taken, false).unwrap();
    assert_eq!(mime, "image/jpeg");
    assert!(data.len() < 4_000_000);
    assert_eq!(packed(&taken, true).unwrap().1, "image/webp");
    let office = Office::new();
    office.add(HOME, &[screen()]);
    let reply = office
        .agent("Claude")
        .ask("screenshot", json!({"file": HOME}));
    assert!(matches!(
        &reply.parts[1],
        crate::Part::Picture {
            mime: "image/png",
            ..
        }
    ));
}
