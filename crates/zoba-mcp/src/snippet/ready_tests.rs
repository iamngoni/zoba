//
//  Zoba
//  ready_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for taking looks, shaders and scripts from the library.

use serde_json::json;
use zoba_file::Kind;

use super::*;
use crate::testing::{Asks as _, button, office, screen};

#[test]
fn a_name_from_the_library_works_wherever_an_asset_does() {
    let [component, a_use] = button();
    let (_office, design, agent) = office(&[component, a_use]);
    agent.run(
        "insert({type: 'frame', name: 'Cover', w: 400, h: 300,
            fill: ['#FFFFFF', {paint: 'shader', asset: 'zoba:paper', opacity: 0.5}],
            stroke: {paint: 'zoba:gold', width: 3}, effects: ['zoba:grain'], children: [
                {type: 'rect', name: 'Short', w: 40, h: 40, fill: 'zoba:paper'},
                {type: 'text', name: 'Words', runs: [{text: 'A', fill: 'zoba:gold'}, {text: ' zoba:paper'}]},
                {type: 'script', name: 'Code', asset: 'zoba:qr', w: 100, h: 100},
            ]});
         update('Pay rent', {override: {Label: {fill: 'zoba:chrome'}}});
         update('Short', {backgroundColor: 'zoba:wood'}); update('Short', {fill: 'zoba:paper'})",
    );
    let cover = agent.value("get('Cover', {depth: 0})");
    let doc = design.now().doc;
    let id = |name: &str| Ready::named(name).unwrap().asset().id.to_string();
    assert_eq!(cover["fill"][1]["asset"], json!(id("paper")));
    assert_eq!(
        cover["stroke"]["paint"],
        json!({"paint": "shader", "asset": id("gold")})
    );
    assert_eq!(
        cover["effects"],
        json!([{"effect": "shader", "asset": id("grain")}])
    );
    assert_eq!(
        agent.value("get('Short').fill"),
        json!({"paint": "shader", "asset": id("paper")})
    );
    let runs = agent.value("get('Words').runs");
    assert_eq!(runs[0]["fill"]["asset"], json!(id("gold")));
    assert_eq!(
        runs[1]["text"],
        json!(" zoba:paper"),
        "words are left alone"
    );
    assert_eq!(agent.value("get('Code').asset"), json!(id("qr")));
    let label = agent.value("get('Pay rent', {inside: true}).children[0].fill.asset");
    assert_eq!(label, json!(id("chrome")));
    // Each is there once, however often it is used.
    let mut known: Vec<String> = doc.assets().map(|asset| asset.id.to_string()).collect();
    known.sort();
    let mut wanted = ["paper", "gold", "grain", "qr", "chrome", "wood"].map(id);
    wanted.sort();
    assert_eq!(known, wanted);
    let code = doc.layers().find(|layer| layer.kind == Kind::Script);
    assert!(code.is_some());
}

#[test]
fn other_ways_of_putting_layers_in_know_the_names_too() {
    let (_office, _, agent) = office(&[screen()]);
    let fills = agent.value(
        "copy('Card', null, {name: 'Paper', fill: 'zoba:paper'});
         replace('Heading', {type: 'rect', name: 'Bar', w: 100, h: 20, fill: 'zoba:gold'});
         wrap(['rent0001', 'fibre001'], {name: 'Both', layout: 'column', fill: 'zoba:linen'});
         return ['Paper', 'Bar', 'Both'].map((name) => get(name).fill.asset.split('-')[0])",
    );
    assert_eq!(fills, json!(["paper", "gold", "linen"]));
}

#[test]
fn a_shader_is_not_a_layer_and_a_script_is_not_a_colour() {
    let (_office, _, agent) = office(&[]);
    let why = agent.fail("insert({type: 'script', asset: 'zoba:paper', w: 10, h: 10})");
    assert!(
        why.contains("`zoba:paper` is a shader, so it is a fill: {type: \"rect\""),
        "{why}"
    );
    let is_layer = "`zoba:qr` draws layers, so it is a layer: {type: \"script\"";
    for wrong in [
        "{type: 'rect', fill: 'zoba:qr'}",
        "{type: 'rect', fill: {paint: 'shader', asset: 'zoba:qr'}}",
        "{type: 'rect', effects: [{effect: 'shader', asset: 'zoba:qr'}]}",
        "{type: 'frame', children: [{type: 'rect', effects: ['zoba:qr']}]}",
    ] {
        let why = agent.fail(&format!("insert({wrong})"));
        assert!(why.contains(is_layer), "{wrong}: {why}");
    }
    let why = agent.fail("insert({type: 'rect', fill: 'zoba:papr'})");
    assert!(
        why.contains("there is no `zoba:papr`. Did you mean `paper`? The guides `shaders`"),
        "{why}"
    );
    let why = agent.fail("readAsset('zoba:xyzzy')");
    assert!(
        why.contains("there is no `zoba:xyzzy`. The guides"),
        "{why}"
    );
}

#[test]
fn a_ready_made_one_can_be_read_and_changed_in_a_copy() {
    let (_office, design, agent) = office(&[]);
    let paper = Ready::named("paper").unwrap();
    let same = agent.value("readAsset('zoba:paper').length");
    assert_eq!(same, json!(paper.text.encode_utf16().count()));
    let made = agent.value(
        "insert({type: 'rect', name: 'Plain', w: 10, h: 10, fill: 'zoba:paper'});
         const own = editAsset('zoba:paper', {find: 'void main', replace: '// Mine\\nvoid main'});
         insert({type: 'rect', name: 'Own', w: 10, h: 10, fill: {paint: 'shader', asset: own}});
         return [own, get('Plain').fill.asset, readAsset(own).includes('// Mine')]",
    );
    assert_ne!(made[0], made[1], "what uses the ready-made one stays");
    assert_eq!(made[1], json!(paper.asset().id.to_string()));
    assert_eq!(made[2], json!(true));
    assert_eq!(design.now().doc.assets().count(), 2);
}

#[test]
fn a_script_keeps_what_an_update_does_not_say() {
    let (_office, _, agent) = office(&[]);
    let inputs = "return get('Chart').inputs";
    let made = agent.value(&format!(
        "insert({{type: 'script', name: 'Chart', asset: 'zoba:bars', w: 300, h: 200,
            inputs: {{values: [1, 2, 3], labels: 'a, b, c', color: '#FF0000'}}}});
         update('Chart', {{inputs: {{values: [4, 5]}}, w: 320}}); {inputs}"
    ));
    assert_eq!(
        made,
        json!({"values": [4, 5], "labels": "a, b, c", "color": "#FF0000"})
    );
    // `null` is what the script says itself.
    let less = agent.value(&format!(
        "update('Chart', {{inputs: {{color: null, before: '$'}}}}); {inputs}"
    ));
    assert_eq!(
        less,
        json!({"values": [4, 5], "labels": "a, b, c", "before": "$"})
    );
    // Without `inputs` nothing happens to them, and `null` takes all away.
    agent.run("update('Chart', {w: 300})");
    assert_eq!(agent.value(inputs), less);
    // The same script by its name is the same script, another takes others.
    agent.run("update('Chart', {asset: 'zoba:bars', inputs: {labels: 'x, y'}})");
    assert_eq!(
        agent.value(inputs),
        json!({"values": [4, 5], "labels": "x, y", "before": "$"})
    );
    agent.run("update('Chart', {asset: 'zoba:ring', inputs: {values: [30, 70]}})");
    assert_eq!(agent.value(inputs), json!({"values": [30, 70]}));
    agent.run("update('Chart', {inputs: null})");
    assert_eq!(agent.value("get('Chart').inputs ?? 'none'"), json!("none"));
}

#[test]
fn a_look_sets_its_variables() {
    let (_office, _, agent) = office(&[]);
    let ledger = Look::named("ledger").unwrap();
    let names = agent.value("useStyle('ledger')");
    assert_eq!(names.as_array().unwrap().len(), 32);
    let seen = agent.value(
        "insert({type: 'frame', name: 'A', w: 10, h: 10, fill: '$ground', radius: '$radius-m'});
         return [axes(), variables().ground.value, variables()['font-text'].value]",
    );
    let [light, _] = ledger.tones(None);
    assert_eq!(
        seen,
        json!([{"mode": ["light", "dark"]}, light.ground.to_string(), ledger.text.name])
    );
    // The same look once more is no change at all, another has other values.
    assert_eq!(agent.run("useStyle('ledger'); 'done'"), "done");
    let why = agent.fail("useStyle('velvet')");
    assert!(
        why.contains("the design has variables of its own with these names")
            && why.contains("useStyle(\"velvet\", {replace: true})"),
        "{why}"
    );
    agent.run("useStyle('velvet', {replace: true})");
    let font = agent.value("variables()['font-text'].value");
    assert_eq!(font, json!(Look::named("velvet").unwrap().text.name));
}

#[test]
fn a_look_can_be_built_around_a_colour() {
    let (_office, _, agent) = office(&[]);
    let own = agent.value("useStyle('ledger', {accent: '#7a1535'}); return variables().accent");
    let accent = "#7A1535".parse().unwrap();
    let [light, _] = Look::named("ledger").unwrap().tones(Some(accent));
    assert_eq!(own["value"], json!(light.accent.to_string()));
    let why = agent.fail("useStyle('ledger', {accent: 'nice'})");
    assert!(
        why.contains("`accent` takes a colour such as \"#7A1535\", not \"nice\""),
        "{why}"
    );
    let why = agent.fail("useStyle('ledger', {dark: true})");
    assert!(
        why.contains("useStyle takes accent and replace, not `dark`"),
        "{why}"
    );
    let why = agent.fail("useStyle('ledgr')");
    assert!(
        why.contains("there is no look `ledgr`. Did you mean `ledger`? There are"),
        "{why}"
    );
    let why = agent.fail("useStyle()");
    assert!(
        why.contains("the look's name, such as \"ledger\", is missing"),
        "{why}"
    );
}
