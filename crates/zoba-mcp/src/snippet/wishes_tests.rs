//
//  Zoba
//  wishes_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use zoba_engine::Design;
use zoba_image::{Painter, Photo, Shelf};

use super::*;
use crate::{
    Agent,
    testing::{Asks as _, HOME, Office, drawn, map, office, png, screen, workshop},
};

/// A picture with something in its middle.
fn cup() -> Vec<u8> {
    drawn((200, 100), "#FFFFFF", &[(100.0, 50.0, 30.0, "#C8562F")])
}

/// A phone screen with a picture, an agent, and painters who wait until they
/// are told to go on.
fn shop() -> (Office, Design, Agent) {
    let photo = Photo {
        title: "Bread",
        size: (3_000, 2_000),
        licence: "CC0",
        file: png(300, 200),
    };
    let web = Shelf::default().photos(&[photo]);
    let web = web
        .with("a.org/cup", cup())
        .with("a.org/gone", b"no".to_vec());
    let made = (
        Painter::Codex,
        drawn((300, 200), "#0000", &[(150.0, 100.0, 60.0, "#17231F")]),
    );
    let (office, design, agent) = workshop(&[screen()], web, &[made]);
    std::fs::write(office.at("mug.png"), png(300, 200)).unwrap();
    (office, design, agent)
}

/// A layer the way a file has it.
fn layer(design: &Design, name: &str) -> Json {
    let doc = design.now().doc;
    let path = zoba_doc::Draft::new(&doc).find(name).unwrap();
    doc.layer(path.first()).unwrap().to_json().into()
}

/// The wish that the picture of a layer stands in for.
fn wish_of(design: &Design, name: &str) -> Json {
    let doc = design.now().doc;
    let path = zoba_doc::Draft::new(&doc).find(name).unwrap();
    let shown = doc
        .assets()
        .find(|own| doc.filled_with(&own.id).contains(&path));
    shown
        .and_then(|own| own.wish().cloned())
        .unwrap_or_default()
}

#[test]
fn a_wish_stands_wherever_a_paint_goes() {
    let (office, design, agent) = shop();
    office.hold(true);
    agent.run(
        "insert('Home', {type: 'rect', name: 'One', w: 10, h: 10, fill: {new: 'one'}});
         insert('Home', {type: 'rect', name: 'Two', w: 10, h: 10, fill: ['#FFF', {new: 'two', opacity: .5}]});
         insert('Home', {type: 'rect', name: 'Three', w: 10, h: 10, stroke: {paint: {new: 'three'}, width: 4}});
         insert('Home', {type: 'frame', name: 'Four', children: [
             {type: 'text', name: 'Five', text: 'A', runs: [{text: 'A', fill: {new: 'five'}}]}]});
         insert('Home', {type: 'rect', name: 'Six', w: 10, h: 10, style: {backgroundImage: 'x'}, fill: '#FFF'});
         update('Heading', {fill: {type: 'image', new: 'seven', fit: 'contain'}});",
    );
    assert_eq!(wish_of(&design, "One"), json!({"new": "one"}));
    assert_eq!(wish_of(&design, "Two"), json!({"new": "two"}));
    let two = layer(&design, "Two");
    assert_eq!(
        (&two["fill"][0], &two["fill"][1]["opacity"]),
        (&json!("#FFFFFF"), &json!(0.5))
    );
    let three = layer(&design, "Three")["stroke"]["paint"]["asset"].clone();
    assert!(
        three.as_str().unwrap().starts_with("wait-three-"),
        "{three}"
    );
    let five = layer(&design, "Five")["runs"][0]["fill"]["asset"].clone();
    assert!(five.as_str().unwrap().starts_with("wait-five-"), "{five}");
    assert_eq!(wish_of(&design, "Heading"), json!({"new": "seven"}));
    assert_eq!(layer(&design, "Heading")["fill"]["fit"], "contain");
    let coming = office.desk.easel().under_way(&design);
    assert_eq!(coming.len(), 5, "{coming:?}");
    office.hold(false);
    office.land(&design);
}

#[test]
fn a_wish_can_be_a_layer() {
    let (office, design, agent) = shop();
    office.hold(true);
    agent.run(
        "insert('Home', {drawing: 'a red bicycle', w: 200});
         insert('Home', {new: 'a loaf', type: 'ellipse', w: 80, h: 80});
         insert('Home', {type: 'frame', name: 'Card two', children: [{photo: 'bread', w: 90, h: 60, fit: 'x'}]});
         insert('Home', {type: 'frame', name: 'Sky', new: 'clouds', w: 50, h: 50});
         insert('Home', {drawing: 'a tree', name: 'Oak'});",
    );
    let bicycle = layer(&design, "A red bicycle");
    assert_eq!(
        (&bicycle["type"], &bicycle["w"], &bicycle["h"]),
        (&json!("rect"), &json!(200), &json!(200))
    );
    assert_eq!(layer(&design, "A loaf")["type"], "ellipse");
    assert_eq!(layer(&design, "Sky")["type"], "frame");
    assert_eq!(wish_of(&design, "Sky"), json!({"new": "clouds"}));
    let oak = layer(&design, "Oak");
    assert_eq!((&oak["w"], &oak["h"]), (&json!(400), &json!(400)));
    office.hold(false);
    office.land(&design);
    assert_eq!(layer(&design, "A red bicycle")["type"], "frame");
    assert_eq!(layer(&design, "Bread")["fill"]["asset"], "bread-3608ac");
}

#[test]
fn an_icon_or_a_text_can_be_called_new() {
    // `new` and `photo` are only wishes where a picture can be.
    let (_office, design, agent) = office(&[screen()]);
    let said = agent.run("insert('Card', {type: 'text', text: 'Hello', photo: 'x'})");
    assert!(said.contains("photo"), "{said}");
    assert!(!said.contains("On their way"), "{said}");
    assert_eq!(design.now().doc.assets().count(), 0);
}

#[test]
fn pictures_come_from_addresses_and_files() {
    let (office, design, agent) = shop();
    agent.run(
        "insert('Home', {type: 'rect', name: 'A', w: 90, h: 60, fill: 'https://a.org/cup.png?w=9'});
         insert('Home', {type: 'rect', name: 'B', w: 90, h: 60, fill: 'url(\"https://a.org/cup.png\")'});
         insert('Home', {type: 'rect', name: 'C', w: 90, h: 60, fill: {type: 'image', url: 'https://a.org/cup.png'}});
         insert('Home', {type: 'image', name: 'D', w: 90, h: 60, src: 'https://a.org/cup.png'});
         insert('Home', {type: 'rect', name: 'E', w: 90, h: 60, fill: {type: 'image', url: 'mug.png'}});
         insert('Home', {type: 'rect', name: 'F', w: 90, h: 60, fill: {cut: 'https://a.org/cup.png'}});
         insert('Home', {type: 'image', name: 'G', w: 90, h: 60, src: './mug.png'});",
    );
    office.land(&design);
    let shown = |name| layer(&design, name)["fill"]["asset"].clone();
    for name in ["A", "B", "C", "D"] {
        assert_eq!(shown(name), shown("A"), "{name}");
        assert!(shown(name).as_str().unwrap().starts_with("cup-"), "{name}");
    }
    assert_eq!(
        (shown("E"), shown("G")),
        (json!("mug-3608ac"), json!("mug-3608ac"))
    );
    assert_ne!(shown("F"), shown("A"));
    // The address stays with it, for whoever wants to know where it is from.
    let doc = design.now().doc;
    let id: AssetId = shown("A").as_str().unwrap().parse().unwrap();
    let extra = doc.asset(&id).unwrap().extra.clone().unwrap();
    assert!(
        extra["credit"]["page"]
            .as_str()
            .unwrap()
            .starts_with("https://a.org/cup.png")
    );
}

#[test]
fn a_picture_that_isnt_there_leaves_its_stand_in() {
    let (office, design, agent) = shop();
    let mut said = agent.run(
        "insert('Home', {type: 'rect', name: 'A', w: 90, h: 60, fill: 'https://a.org/nowhere.png'});
         insert('Home', {type: 'rect', name: 'B', w: 90, h: 60, fill: 'https://a.org/gone.png'});",
    );
    office.land(&design);
    assert_eq!(
        wish_of(&design, "A"),
        json!({"of": "https://a.org/nowhere.png"})
    );
    said += &agent.told("check", json!({"file": HOME}));
    assert!(said.contains("There is no picture at a.org: "), "{said}");
    let (_, lost) = said.split_once("whose pictures never came").unwrap();
    assert!(
        lost.contains("{\"of\":\"https://a.org/nowhere.png\"}, in rect \"A\""),
        "{said}"
    );
}

#[test]
fn a_component_can_be_given_a_picture() {
    let (office, design, agent) = shop();
    agent.run(
        "const card = insert({type: 'frame', name: 'Tile', component: true, w: 100, h: 100,
             props: {picture: {layer: 'Shot', key: 'fill'}}, children: [
                 {type: 'rect', name: 'Shot', w: 100, h: 60, fill: '#EEE'},
                 {type: 'rect', name: 'Mark', w: 10, h: 10, fill: '#111'}]});
         insert({type: 'use', name: 'First', of: card, set: {picture: {photo: 'bread'}}});
         insert({type: 'use', name: 'Second', of: card, override: {Mark: {fill: {photo: 'bread'}}}});",
    );
    office.land(&design);
    assert_eq!(
        layer(&design, "First")["set"]["picture"]["asset"],
        "bread-3608ac"
    );
    let second = layer(&design, "Second");
    let own = second["override"]
        .as_object()
        .unwrap()
        .values()
        .next()
        .unwrap();
    assert!(
        own["fill"]["asset"].as_str().unwrap().starts_with("bread-"),
        "{second}"
    );
}

#[test]
fn a_layer_can_be_given_a_picture_later() {
    let (office, design, agent) = shop();
    agent.run(
        "insert('Home', {type: 'rect', name: 'Plain', w: 90, h: 60});
         insert('Home', {type: 'rect', name: 'Red', w: 90, h: 60, fill: ['#F00', '#0008']});
         insert('Home', {type: 'rect', name: 'Mug', w: 90, h: 60,
             fill: ['#FFF', {type: 'image', url: 'mug.png', crop: [0, 0, .5, 1], fit: 'contain'}, '#0002']});",
    );
    let made = agent.value("JSON.stringify(image(['Plain', 'Red', 'Mug'], {photo: 'bread'}))");
    assert_eq!(made.as_array().unwrap().len(), 3);
    office.land(&design);
    assert_eq!(layer(&design, "Plain")["fill"]["asset"], "bread-3608ac");
    // What is painted over it stays, and so does how it was shown.
    let red = layer(&design, "Red");
    assert_eq!(
        (&red["fill"][0]["asset"], &red["fill"][1]),
        (&json!("bread-3608ac"), &json!("#00000088"))
    );
    let mug = layer(&design, "Mug");
    let shown = json!({"paint": "image", "asset": "bread-3608ac", "fit": "contain"});
    assert_eq!(mug["fill"], json!(["#FFFFFF", shown, "#00000022"]));
}

#[test]
fn what_is_done_to_a_picture_keeps_how_it_is_shown() {
    let (office, design, agent) = shop();
    std::fs::write(office.at("cup.png"), cup()).unwrap();
    agent.run(
        "insert('Home', {type: 'rect', name: 'Cup', w: 90, h: 60,
             fill: {type: 'image', url: 'cup.png', crop: [.1, 0, .9, 1]}})",
    );
    let before = layer(&design, "Cup")["fill"].clone();
    agent.run("image('Cup', {cut: true})");
    office.land(&design);
    let after = layer(&design, "Cup")["fill"].clone();
    assert_ne!(after["asset"], before["asset"]);
    assert_eq!(after["crop"], before["crop"]);
    let doc = design.now().doc;
    let id: AssetId = after["asset"].as_str().unwrap().parse().unwrap();
    let AssetDataBytes(file) = asset_bytes(doc.asset(&id).unwrap());
    let pixels = crate::testing::Pixels::of(&file);
    assert_eq!(
        pixels.at(5, 5),
        "#FFFFFF00".replace("FFFFFF", &pixels.at(5, 5)[1..7])
    );
    assert_eq!(pixels.at(pixels.w / 2, pixels.h / 2), "#C8562F");
}

/// The bytes of a picture.
struct AssetDataBytes(Vec<u8>);

fn asset_bytes(asset: &Asset) -> AssetDataBytes {
    match &asset.data {
        zoba_file::AssetData::Bytes(bytes) => AssetDataBytes(bytes.to_vec()),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_picture_that_was_just_wished_for_is_cut_in_one_go() {
    let (office, design, agent) = shop();
    office.hold(true);
    agent.run(
        "insert('Home', {type: 'rect', name: 'A', w: 90, h: 60, fill: {new: 'a mug'}});
         image('A', {cut: true, holes: false});",
    );
    assert_eq!(
        wish_of(&design, "A"),
        json!({"new": "a mug", "cut": true, "holes": false})
    );
    assert_eq!(office.desk.easel().under_way(&design).len(), 1);
    // Later there is nothing to cut out of yet.
    let why = agent.fail("image('A', {cut: true})");
    assert!(
        why.contains("isn't there yet, so nothing can be done with it"),
        "{why}"
    );
    office.hold(false);
    office.land(&design);
    assert!(
        office.asked()[0].contains("transparent"),
        "{:?}",
        office.asked()
    );
}

#[test]
fn icons_are_drawn_together() {
    let (office, design, agent) = shop();
    office.hold(true);
    agent.run(
        "insert('Home', {type: 'rect', name: 'Cart', w: 24, h: 24});
         insert('Home', {type: 'rect', name: 'Bell', w: 24, h: 24});
         image(['Cart', 'Bell'], {icons: ['a cart', 'a bell'], style: 'thin lines'});",
    );
    let own = json!({"icons": ["a cart", "a bell"], "style": "thin lines", "colors": "any"});
    assert_eq!(
        (wish_of(&design, "Cart"), wish_of(&design, "Bell")),
        (own.clone(), own)
    );
    let why = agent.fail("image(['Cart'], {icons: ['a cart', 'a bell']})");
    assert!(why.contains("there are 2 icons for 1 layers"), "{why}");
    let why = agent.fail("insert('Home', {type: 'rect', w: 9, h: 9, fill: {icons: ['a cart']}})");
    assert!(why.contains("icons need a layer each"), "{why}");
    office.hold(false);
    office.land(&design);
}

#[test]
fn a_frame_with_something_in_it_gets_shapes_behind_that() {
    let (office, design, agent) = shop();
    office.hold(true);
    agent.run("image('Card', {drawing: 'waves'})");
    let card = layer(&design, "Card");
    assert_eq!(card["fill"], "#EEF2F0");
    let doc = design.now().doc;
    let first = doc.children(&"card0001".parse().unwrap())[0];
    let first = doc.layer(first).unwrap().to_json();
    assert_eq!(
        (&first["place"], first.get("x"), &first["w"]),
        (&json!("free"), None, &json!(260))
    );
    office.hold(false);
    office.land(&design);
}

#[test]
fn a_picture_without_a_layer_is_kept_for_later() {
    let (office, design, agent) = shop();
    let id = agent.value("shot = image({photo: 'bread'})");
    let id = id.as_str().unwrap();
    assert!(id.starts_with("wait-bread-"), "{id}");
    office.land(&design);
    // Whoever still has the name of the stand-in gets the picture.
    agent.run("insert('Home', {type: 'rect', name: 'A', w: 9, h: 9, fill: {paint: 'image', asset: shot}})");
    assert_eq!(layer(&design, "A")["fill"]["asset"], "bread-3608ac");
    agent.run("insert('Home', {...picture(shot, {w: 30}), name: 'B'})");
    assert_eq!(layer(&design, "B")["fill"]["asset"], "bread-3608ac");
    let known = agent.value("JSON.stringify(assets())");
    assert_eq!(known[0]["credit"]["title"], "Bread");
}

#[test]
fn somebody_can_think_better_of_a_wish() {
    let (office, design, agent) = shop();
    let said = agent.run(
        "const it = insert('Home', {type: 'rect', w: 9, h: 9, fill: {new: 'a mug'}}); remove(it);",
    );
    assert!(!said.contains("On their way"), "{said}");
    assert_eq!(office.desk.easel().under_way(&design), []);
    let why =
        agent.fail("insert('Home', {type: 'rect', w: 9, h: 9, fill: {new: 'a mug'}}); throw 1");
    assert!(!why.contains("On their way"), "{why}");
    assert_eq!(office.asked(), Vec::<String>::new());
}

#[test]
fn it_says_what_it_cant_do() {
    let (_office, _, agent) = shop();
    for (code, words) in [
        ("image('Card', {foto: 'bread'})", "say what the picture is"),
        (
            "image('Card', {photo: 'bread', size: 3})",
            "a picture takes photo, art, new, drawing",
        ),
        (
            "image('Card', {cut: true})",
            "\"Card\" (card0001) doesn't show a picture",
        ),
        (
            "image({cut: true})",
            "say which picture: a file, an asset, an address",
        ),
        (
            "image('Card', 'bread')",
            "image takes a layer and what it is to show",
        ),
        (
            "image('Card')",
            "image takes a layer and what it is to show",
        ),
        ("image('Cart', {photo: 'bread'})", "Cart"),
        ("image('Card', {cut: 'nowhere.png'})", "nowhere.png"),
        (
            "image('Card', {cut: 'mug-000000'})",
            "there is no asset `mug-000000`",
        ),
        (
            "insert({type: 'group', name: 'G', children: [{type: 'rect', w: 9, h: 9}]}); image('G', {photo: 'x'})",
            "is a group, which can't be filled",
        ),
        (
            "update('Card', {fill: {drawing: 'a', colors: ['$nope']}})",
            "the design has no colour called `$nope`",
        ),
        (
            "update('Card', {fill: {drawing: 'a', colors: ['nope']}})",
            "\"nope\" isn't a colour",
        ),
    ] {
        let why = agent.fail(code);
        assert!(why.contains(words), "{code}: {why}");
    }
}

#[test]
fn whoever_draws_knows_what_it_will_be_seen_on() {
    let (office, design, agent) = shop();
    agent.run(
        "setVariables({paper: '#F6EFE3'});
         insert('Home', {type: 'frame', name: 'Shop', w: 300, h: 300, fill: '$paper', children: [
             {drawing: 'a shop', w: 200, h: 200},
             {type: 'frame', name: 'Round', y: 220, w: 50, h: 50, radius: 25, fill: '#C8562F', children: [
                 {type: 'rect', name: 'Sign', w: 24, h: 24, x: 13, y: 13}]},
             {type: 'rect', name: 'Free', w: 24, h: 24, x: 250, y: 250}]});",
    );
    // One after the other, because both are written down in the same place.
    office.land(&design);
    agent.run("image(['Sign', 'Free'], {icons: ['a loaf', 'a mill']})");
    office.land(&design);
    let asked = office.asked();
    let on = |what: &str| {
        let own = asked.iter().find(|own| own.contains(what)).unwrap();
        let (_, on) = own.split_once("Later it is cut out and put on ").unwrap();
        on.split_once(", so").unwrap().0.to_owned()
    };
    assert_eq!(on("a shop"), "#F6EFE3");
    assert_eq!(on("a loaf"), "#C8562F and on #F6EFE3");
}

#[test]
fn drawings_follow_the_variables_of_the_design() {
    let (office, design, agent) = shop();
    agent.run(
        "setVariables({ink: '#17231F', accent: '#C8562F', surface: '#FFFFFF'});
         insert('Home', {drawing: 'a dot', w: 60, h: 40});",
    );
    office.land(&design);
    assert!(office.asked()[0].contains("Only these colours: #17231F, #C8562F, #FFFFFF."));
    let doc = design.now().doc;
    let frame = zoba_doc::Draft::new(&doc).find("A dot").unwrap();
    let dot = doc.layer(doc.children(&frame)[0]).unwrap().to_json();
    assert_eq!(dot["fill"], "$ink");
}

#[test]
fn the_names_pen_has_for_it_work() {
    let (office, design, agent) = shop();
    std::fs::write(office.at("cup.png"), cup()).unwrap();
    office.hold(true);
    agent.run(
        "Insert('Home', {type: 'frame', name: 'A', width: 90, height: 60, placeholder: true});
         Insert('Home', {type: 'frame', name: 'B', width: 90, height: 60, placeholder: true});
         Insert('Home', {type: 'frame', name: 'C', width: 24, height: 24, placeholder: true});
         Insert('Home', {type: 'frame', name: 'D', width: 90, height: 60, placeholder: true});
         Insert('Home', {type: 'rect', name: 'E', width: 90, height: 60});
         Generate('ai', 'A', 'a loaf');
         Generate('svg', 'B', 'a mill');
         Generate('icons', [{nodeId: 'C', subject: 'a cart'}], 'thin');
         Generate('vectorize-image', 'D', 'cup.png');
         const url = Generate('remove-background', 'cup.png');
         Update('E', {fill: {type: 'image', url}});",
    );
    assert_eq!(wish_of(&design, "A"), json!({"new": "a loaf"}));
    assert_eq!(
        wish_of(&design, "B"),
        json!({"drawing": "a mill", "colors": "any"})
    );
    assert_eq!(
        wish_of(&design, "C"),
        json!({"icons": ["a cart"], "style": "thin", "colors": "any"})
    );
    office.hold(false);
    office.land(&design);
    assert!(
        layer(&design, "E")["fill"]["asset"]
            .as_str()
            .unwrap()
            .starts_with("cup-")
    );
    agent.run(
        "Generate('stock', 'A', 'bread'); Generate('replace-background', 'cup.png', 'a beach')",
    );
    office.land(&design);
    assert_eq!(layer(&design, "A")["fill"]["asset"], "bread-3608ac");
    let why = agent.fail("Generate('video', 'A', 'x')");
    assert!(why.contains("Generate makes \"ai\", \"stock\""), "{why}");
}

#[test]
fn only_what_is_filled_becomes_a_wish() {
    let lifted = |json: Json, is_new| {
        let mut own = map(&json);
        lift_layer(&mut own, is_new);
        Json::Object(own)
    };
    // It has a fill already, so this means something else.
    let own = json!({"type": "rect", "fill": "#FFF", "photo": "x"});
    assert_eq!(lifted(own.clone(), true), own);
    let own = json!({"type": "text", "text": "x", "new": "x"});
    assert_eq!(lifted(own.clone(), true), own);
    assert_eq!(
        lifted(json!({"new": "a mug", "w": 9, "clear": true}), true),
        json!({"type": "rect", "w": 9, "name": "A mug", "fill": {"new": "a mug", "clear": true}})
    );
    // A drawing is as high as it is wide, until somebody says so.
    assert_eq!(
        lifted(json!({"trace": "a/b.png", "height": 90}), true),
        json!({"type": "rect", "height": 90, "w": 90.0, "fill": {"trace": "a/b.png"}})
    );
    // What changes about a layer has no kind.
    assert_eq!(
        lifted(json!({"photo": "bread", "radius": 4}), false),
        json!({"radius": 4, "fill": {"photo": "bread"}})
    );
}
