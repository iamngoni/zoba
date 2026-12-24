//
//  Zoba
//  pot_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for a coat of paint with everything that is in it.

use serde_json::{Value as Json, json};
use zoba_doc::{
    FillKind,
    testing::{design_with, map},
};
use zoba_file::Asset;

use super::*;
use crate::testing::{Table, lines};

const SHADER: &str = "// @label Glow\n// @default 0.5\nuniform float glow; // @range 0, 1\n\
    void mainImage(out vec4 o, in vec2 p) { o = vec4(glow, 0.0, 0.0, 1.0); }";

fn table(fill: &Json) -> Table {
    let mut table = Table::new(&[
        json!({"id": "one00001", "type": "rect", "w": 200, "h": 100, "fill": fill}),
        json!({"id": "two00001", "type": "rect", "x": 300, "w": 80, "h": 80, "fill": "#FFFFFF"}),
    ]);
    let vars = map(&json!({"ink": "#111111", "faint": "#11111180"}));
    table.edit(|draft| draft.set_vars(&vars));
    table.pick(&["one00001"]);
    table
}

fn pot(table: &mut Table) -> Pot {
    table
        .cell("fill.0")
        .pot()
        .expect("there is a coat of paint")
}

fn fill(table: &Table, id: &str) -> Json {
    table.keys(id)["fill"].clone()
}

fn make(table: &mut Table, change: Option<Change>) {
    let change = change.expect("it means something");
    change.make(&mut table.hand);
    table.take_in();
}

/// Answers in the box, while `stop` is selected.
fn answer(table: &mut Table, stop: usize, cell: &str, did: &Did) -> bool {
    let panel = pot(table).panel(stop);
    let cell = panel.cell(&format!("paint.{cell}"));
    let cell = cell.unwrap_or_else(|| panic!("no {cell:?} in {:#?}", lines(&panel)));
    let Some(change) = cell.write(did) else {
        return false;
    };
    make(table, Some(change));
    true
}

fn typed(table: &mut Table, stop: usize, cell: &str, words: &str) -> bool {
    answer(table, stop, cell, &Did::Typed(words.to_owned()))
}

fn said(table: &mut Table, stop: usize) -> Vec<String> {
    let all = lines(&pot(table).panel(stop));
    all.iter()
        .skip(1)
        .map(|own| own.trim().to_owned())
        .collect()
}

fn ramp(from: &str, to: &str) -> Json {
    json!({"paint": "linear", "from": [0.5, 0], "to": [0.5, 1], "stops": [[from, 0], [to, 1]]})
}

#[test]
fn a_colour_becomes_a_gradient_and_goes_back() {
    let mut table = table(&json!("$ink"));
    assert_eq!(pot(&mut table).sort(), Sort::Solid);
    let shades = pot(&mut table).shades();
    assert_eq!(shades[0].follows.as_deref(), Some("ink"));
    assert_eq!(shades[0].color.to_string(), "#111111");
    let change = pot(&mut table).turn_into(Sort::Linear, 0);
    make(&mut table, change);
    let own = fill(&table, "one00001");
    assert_eq!(own["paint"], "linear");
    // The colour it had comes first, with its variable.
    assert_eq!(own["stops"][0], json!(["$ink", 0]));
    assert_eq!(own["stops"][1][1], 1);
    assert_ne!(own["stops"][1][0], "#111111");
    // Its colours stay when only the kind changes.
    for sort in [Sort::Radial, Sort::Angular, Sort::Linear] {
        let change = pot(&mut table).turn_into(sort, 0);
        make(&mut table, change);
        assert_eq!(pot(&mut table).sort(), sort);
        assert_eq!(fill(&table, "one00001")["stops"], own["stops"]);
    }
    let change = pot(&mut table).turn_into(Sort::Mesh, 0);
    make(&mut table, change);
    let mesh = fill(&table, "one00001");
    assert_eq!(mesh["colors"].as_array().unwrap().len(), 4);
    assert_eq!(mesh["colors"][0], "$ink");
    assert_eq!(mesh["colors"][3], own["stops"][1][0]);
    // The one that is selected is the one that is left.
    let change = pot(&mut table).turn_into(Sort::Solid, 3);
    make(&mut table, change);
    assert_eq!(fill(&table, "one00001"), own["stops"][1][0]);
    // These have to be chosen.
    assert!(pot(&mut table).turn_into(Sort::Image, 0).is_none());
    assert!(pot(&mut table).turn_into(Sort::Shader, 0).is_none());
}

#[test]
fn how_it_would_look_as_another_kind() {
    let mut table = table(&json!({"paint": "solid", "color": "#2F9E80", "opacity": 0.5}));
    let pot = pot(&mut table);
    for sort in Sort::ALL {
        let seen = pot.like(sort).0;
        assert_eq!(seen.len(), usize::from(sort.has_colors()), "{sort:?}");
        if let Some(fill) = seen.first() {
            assert!((fill.opacity - 1.0).abs() < 1e-6, "{sort:?}");
        }
    }
    assert!(matches!(
        pot.like(Sort::Mesh).0[0].kind,
        FillKind::Mesh { .. }
    ));
}

#[test]
fn what_is_said_about_each_kind() {
    let mut table = table(&json!("#2F9E8080"));
    assert_eq!(
        said(&mut table, 0),
        ["#2F9E80", "Solid 50%", "Blend [Normal]"]
    );
    let turn = |table: &mut Table, sort: Sort| {
        let change = pot(table).turn_into(sort, 0);
        make(table, change);
        said(table, 1)
    };
    let own = turn(&mut table, Sort::Linear);
    assert_eq!(
        own[1..],
        ["Solid 50%", "At 100%", "Angle 180°", "Blend [Normal]"]
    );
    let own = turn(&mut table, Sort::Radial);
    let round = ["X 50%", "Y 50%", "W 100%", "H 100%", "Turned 0°"];
    assert_eq!(own[3..8], round);
    let own = turn(&mut table, Sort::Angular);
    assert_eq!(own[3..], ["From 0°", "X 50%", "Y 50%", "Blend [Normal]"]);
    let own = turn(&mut table, Sort::Mesh);
    assert_eq!(own[2..], ["Across 2", "Down 2", "Blend [Normal]"]);
    // A gradient without that colour has only what the paint itself has.
    assert!(pot(&mut table).dab(9).is_none());
}

#[test]
fn one_of_its_colours_changes() {
    let mut table = table(&ramp("#FF0000", "#0000FF80"));
    let first = |table: &Table| fill(table, "one00001")["stops"][0][0].clone();
    let last = |table: &Table| fill(table, "one00001")["stops"][1][0].clone();
    let green = Did::Dyed("#00FF0040".parse().unwrap());
    assert!(answer(&mut table, 1, "tint", &green));
    assert_eq!(last(&table), "#00FF0040");
    // What is typed doesn't say how solid it is, so that stays.
    assert!(typed(&mut table, 1, "tint", "#123456"));
    assert_eq!(last(&table), "#12345640");
    assert!(typed(&mut table, 1, "tint", "#12345680"));
    assert_eq!(last(&table), "#12345680");
    assert!(typed(&mut table, 1, "solid", "100"));
    assert_eq!(last(&table), "#123456");
    assert!(answer(&mut table, 1, "solid", &Did::By(-75.0)));
    assert_eq!(last(&table), "#12345640");
    assert!(!typed(&mut table, 1, "tint", ""));
    assert!(!typed(&mut table, 1, "tint", "nearly red"));
    assert!(!typed(&mut table, 1, "solid", "nearly"));
    // It can follow a variable, and stops when somebody picks a colour.
    assert!(typed(&mut table, 0, "tint", "$ink"));
    assert_eq!(first(&table), "$ink");
    assert_eq!(said(&mut table, 0)[0], "$ink (#111111)");
    assert!(answer(&mut table, 0, "tint", &Did::Unfollow));
    assert_eq!(first(&table), "#111111");
    assert!(answer(&mut table, 0, "tint", &Did::Follow("faint".into())));
    assert!(typed(&mut table, 0, "solid", "25%"));
    assert_eq!(first(&table), "#11111140");
}

#[test]
fn a_plain_colour_changes() {
    let mut table = table(&json!({"paint": "solid", "color": "$faint", "opacity": 0.5,
        "blend": "multiply"}));
    // As solid as it looks: half of a half.
    let shade = pot(&mut table).dab(0).unwrap().shade;
    assert_eq!(shade.color.to_string(), "#11111140");
    assert!(answer(&mut table, 0, "tint", &Did::Dyed(shade.color)));
    assert_eq!(
        fill(&table, "one00001"),
        json!({"paint": "solid", "color": "#11111140", "blend": "multiply"})
    );
    assert!(answer(&mut table, 0, "tint", &Did::Dyed(Color::BLACK)));
    let own = fill(&table, "one00001");
    assert_eq!(own["color"], "#000000");
    assert!(typed(&mut table, 0, "solid", "50"));
    assert_eq!(fill(&table, "one00001")["color"], "#00000080");
    assert!(answer(&mut table, 0, "blend", &Did::Chose(0)));
    assert_eq!(fill(&table, "one00001"), "#00000080");
}

#[test]
fn colours_come_and_go() {
    let mut table = table(&ramp("#000000", "#FFFFFF"));
    let (change, at) = pot(&mut table).add_stop(0.25).unwrap();
    assert_eq!(at, 1);
    make(&mut table, Some(change));
    let stops = |table: &Table| fill(table, "one00001")["stops"].clone();
    // It has the colour that was there.
    assert_eq!(
        stops(&table),
        json!([["#000000", 0], ["#404040", 0.25], ["#FFFFFF", 1]])
    );
    assert!(typed(&mut table, 1, "along", "30%"));
    let change = pot(&mut table).reverse();
    make(&mut table, change);
    assert_eq!(
        stops(&table),
        json!([["#FFFFFF", 0], ["#404040", 0.7], ["#000000", 1]])
    );
    let change = pot(&mut table).remove_stop(1);
    make(&mut table, change);
    assert_eq!(stops(&table), json!([["#FFFFFF", 0], ["#000000", 1]]));
    // Two are left at least.
    assert!(pot(&mut table).remove_stop(1).is_none());
    // Plain colours have none of that.
    table.pick(&["two00001"]);
    let own = pot(&mut table);
    assert!(own.add_stop(0.5).is_none() && own.reverse().is_none());
    assert!(own.remove_stop(0).is_none());
}

#[test]
fn a_gradient_goes_another_way() {
    let mut table = table(&ramp("#000000", "#FFFFFF"));
    assert!(typed(&mut table, 0, "angle", "90"));
    let own = fill(&table, "one00001");
    assert_eq!(
        (&own["from"], &own["to"]),
        (&json!([0, 0.5]), &json!([1, 0.5]))
    );
    // As in CSS, the corners get the first and the last colour.
    assert!(typed(&mut table, 0, "angle", "45"));
    assert_eq!(said(&mut table, 0)[3], "Angle 45°");
    let own = fill(&table, "one00001");
    assert_eq!(
        (&own["from"], &own["to"]),
        (&json!([0.125, 1.25]), &json!([0.875, -0.25]))
    );
    assert!(answer(&mut table, 0, "angle", &Did::By(-90.0)));
    assert_eq!(said(&mut table, 0)[3], "Angle 315°");
    assert!(!answer(&mut table, 0, "angle", &Did::Switched(true)));
}

#[test]
fn several_layers_at_once() {
    let mut table = table(&ramp("#000000", "#FFFFFF"));
    table.pick(&["one00001", "two00001"]);
    // They have no coat in common until they are filled alike.
    assert!(table.panel().cell("fill.0").is_none());
    table.add("fill", "Fill them alike");
    let own = pot(&mut table);
    assert_eq!(own.sort(), Sort::Linear);
    assert!(own.coat().is_none(), "it can't be changed on the canvas");
    // Each has its own shape.
    assert!(typed(&mut table, 0, "angle", "45"));
    assert_eq!(fill(&table, "one00001")["to"], json!([0.875, -0.25]));
    assert_eq!(fill(&table, "two00001")["to"], json!([1, 0]));
    // A colour that only one of them has changes only there.
    let change = pot(&mut table).add_stop(0.5).map(|(change, _)| change);
    make(&mut table, change);
    for id in ["one00001", "two00001"] {
        assert_eq!(fill(&table, id)["stops"].as_array().unwrap().len(), 3);
    }
    let blue = Did::Dyed(Color::rgb(0, 0, 255));
    assert!(answer(&mut table, 0, "tint", &blue));
    assert_eq!(fill(&table, "two00001")["stops"][0][0], "#0000FF");
}

#[test]
fn a_border_is_painted_the_same_way() {
    let mut table = Table::new(&[json!({"id": "one00001", "type": "rect", "w": 50, "h": 40,
        "stroke": {"paint": "#000000", "width": 3}})]);
    table.pick(&["one00001"]);
    let own = table.cell("stroke.0.paint.0").pot().unwrap();
    assert_eq!(own.coat().unwrap().border, Some(0));
    let change = own.turn_into(Sort::Angular, 0);
    make(&mut table, change);
    let stroke = table.keys("one00001")["stroke"].clone();
    assert_eq!(
        (&stroke["paint"]["paint"], &stroke["width"]),
        (&json!("angular"), &json!(3))
    );
}

#[test]
fn pictures_and_shaders_are_poured_in() {
    let photo = |name: &str| Asset::from_picture(name, png()).unwrap();
    let shader = Asset::text("glow", "x-shader/x-fragment", SHADER);
    let script = Asset::text("bars", "text/javascript", "print(1)");
    let doc = design_with(
        &[photo("sea"), photo("hero"), shader.clone(), script.clone()],
        &[json!({"id": "one00001", "type": "rect", "w": 50, "h": 40, "fill": "#FF000080"})],
    );
    let mut table = Table::with(doc);
    table.pick(&["one00001"]);
    let shelf = |table: &mut Table, sort: Sort| -> Vec<String> {
        let own = pot(table).shelf(sort).into_iter();
        own.map(|asset| stem(asset.id.as_str()).to_owned())
            .collect()
    };
    assert_eq!(shelf(&mut table, Sort::Image), ["hero", "sea"]);
    assert_eq!(shelf(&mut table, Sort::Shader), ["glow"]);
    let hero = Arc::clone(&pot(&mut table).shelf(Sort::Image)[0]);
    assert!(matches!(
        sample(&hero).unwrap().kind,
        FillKind::Image { .. }
    ));
    let change = pot(&mut table).pour(&hero);
    make(&mut table, change);
    assert_eq!(pot(&mut table).asset(), Some(&hero.id));
    assert_eq!(
        said(&mut table, 0),
        ["Solid 100%", "[Fills it]", "Blend [Normal]"]
    );
    assert!(answer(&mut table, 0, "fit", &Did::Chose(1)));
    assert!(typed(&mut table, 0, "solid", "40"));
    // A new one goes into the design, and is placed like the last one.
    let change = pot(&mut table).bring(Asset::from_picture("new one", png()).unwrap());
    make(&mut table, change);
    let own = fill(&table, "one00001");
    assert_eq!(
        (&own["fit"], &own["opacity"]),
        (&json!("contain"), &json!(0.4))
    );
    assert_eq!(
        table.made.last().unwrap(),
        "Painted with the picture new-one"
    );
    assert_eq!(pot(&mut table).sort(), Sort::Image);
    // A shader says itself what it takes.
    let glow = Arc::clone(&pot(&mut table).shelf(Sort::Shader)[0]);
    assert!(matches!(
        sample(&glow).unwrap().kind,
        FillKind::Shader { .. }
    ));
    let change = pot(&mut table).pour(&glow);
    make(&mut table, change);
    assert_eq!(said(&mut table, 0)[1], "Glow 0.5");
    assert!(typed(&mut table, 0, "inputs.glow", "0.75"));
    assert_eq!(fill(&table, "one00001")["inputs"], json!({"glow": 0.75}));
    // Scripts aren't paint.
    assert!(pot(&mut table).pour(&script).is_none());
    assert!(pot(&mut table).bring(script.clone()).is_none());
    assert!(sample(&Arc::new(script)).is_none());
    // Out of these come fresh colours.
    let change = pot(&mut table).turn_into(Sort::Mesh, 0);
    make(&mut table, change);
    assert_eq!(pot(&mut table).shades().len(), 4);
}

fn png() -> Vec<u8> {
    // One red pixel.
    const BYTES: &str = "89504e470d0a1a0a0000000d4948445200000001000000010802000000907753de\
        0000000c49444154789c63f8cfc0000003010100c9fe92ef0000000049454e44ae426082";
    let digits: Vec<u8> = BYTES.bytes().filter(u8::is_ascii_hexdigit).collect();
    let pairs = digits.chunks(2);
    pairs
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

#[test]
fn a_mesh_gets_more_points() {
    let mut table = table(&json!({"paint": "mesh", "columns": 2, "rows": 2,
        "colors": ["#000000", "#FF0000", "#0000FF", "$ink"]}));
    let own = pot(&mut table);
    let places: Vec<Place> = own.shades().iter().map(|shade| shade.at).collect();
    assert_eq!(places, [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)]);
    assert_eq!(own.net().unwrap().columns, 2);
    assert!(typed(&mut table, 0, "columns", "3"));
    let own = fill(&table, "one00001");
    assert_eq!(
        own["colors"],
        json!([
            "#000000", "#800000", "#FF0000", "#0000FF", "#090988", "$ink"
        ])
    );
    assert!(answer(&mut table, 0, "rows", &Did::By(40.0)));
    assert_eq!(fill(&table, "one00001")["rows"], 16);
    assert!(typed(&mut table, 5, "tint", "#00FF00"));
    assert_eq!(fill(&table, "one00001")["colors"][5], "#00FF00");
}

#[test]
fn any_colour_can_be_picked() {
    let mut table = Table::new(&[json!({"id": "one00001", "type": "rect", "w": 50, "h": 40,
        "effects": [{"effect": "shadow", "y": 4, "blur": 16, "color": "#0000001F"}]})]);
    table.pick(&["one00001"]);
    let cell = table.cell("effects.0.color");
    assert!(cell.pot().is_none());
    let dab = cell.dab().unwrap();
    assert_eq!(dab.shade.color.to_string(), "#0000001F");
    let own: Vec<String> = lines(&dab.panel);
    assert_eq!(own[1..], ["  #000000", "  Solid 12%"]);
    let tint = dab.panel.cell("paint.tint").unwrap();
    let change = tint.write(&Did::Dyed("#2F9E8033".parse().unwrap()));
    make(&mut table, change);
    let own = table.keys("one00001")["effects"].clone();
    assert_eq!(own[0]["color"], "#2F9E8033", "{own}");
    // Other cells have no colour.
    assert!(table.cell("opacity").dab().is_none());
    assert!(table.cell("opacity").pot().is_none());
}

#[test]
fn the_colours_of_a_page_by_how_often_they_are_used() {
    let table = Table::new(&[
        json!({"id": "one00001", "type": "frame", "w": 50, "h": 40, "fill": "#FFFFFF",
        "stroke": "#111111", "children": [
            {"id": "in000001", "type": "rect", "w": 10, "h": 10, "fill": "#111111"},
            {"id": "in000002", "type": "rect", "w": 10, "h": 10, "fill": "#11111100"},
            {"id": "in000003", "type": "rect", "w": 10, "h": 10, "fill": ramp("#111111", "#22AA44")},
        ]}),
    ]);
    let own = |most: usize| -> Vec<String> {
        let all = used(&table.hand, most).into_iter();
        all.map(|color| color.to_string()).collect()
    };
    assert_eq!(own(9), ["#111111", "#FFFFFF", "#22AA44"]);
    assert_eq!(own(1), ["#111111"]);
}
