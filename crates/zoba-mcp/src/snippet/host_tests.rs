//
//  Zoba
//  host_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for what a snippet can do with a design.

use std::fs;

use proptest::prelude::*;
use serde_json::json;
use zoba_doc::testing::path;
use zoba_engine::Selection;

use super::*;
use crate::testing::{Asks as _, HOME, button, office, pictures, screen};

#[test]
fn a_layer_goes_where_it_is_put() {
    let (_office, _, agent) = office(&[screen()]);
    let order = agent.value(
        "insert('Card', {type: 'text', name: 'Last', text: 'a'});
         insert('Card', {type: 'text', name: 'First', text: 'b'}, 'start');
         insert('Card', {type: 'text', name: 'Second', text: 'c'}, 1);
         insert('Card', {type: 'text', name: 'Before', text: 'd'}, {before: 'Fibre'});
         insert(find('Card'), [{type: 'text', name: 'A', text: 'e'}, {type: 'text', name: 'B', text: 'f'}], {after: find('Rent')});
         return get('Card').children.map((child) => child.name)",
    );
    assert_eq!(
        order,
        json!([
            "First", "Second", "Rent", "A", "B", "Before", "Fibre", "Last"
        ])
    );
}

#[test]
fn what_is_on_the_page_the_user_sees_is_where_new_layers_go() {
    let (_office, design, agent) = office(&[screen()]);
    agent.run("addPage('Ideas')");
    let here = "const id = insert({type: 'rect', name: 'Tile', w: 10, h: 10}); return [...walk((layer, at) => layer.id === id ? at.page : undefined)]";
    assert_eq!(agent.value(here), json!(["page0001"]));
    let ideas = design.now().doc.pages()[1].id;
    design.select(Selection {
        page: Some(ideas),
        ..Selection::default()
    });
    assert_eq!(agent.value(here), json!([ideas.to_string()]));
    assert_eq!(agent.value("currentPage().name"), json!("Ideas"));
}

#[test]
fn screens_without_a_place_go_side_by_side() {
    let (_office, _, agent) = office(&[screen()]);
    let boxes = agent.value(
        "const a = insert({type: 'frame', name: 'A', w: 100, h: 50});
         const b = insert({type: 'frame', name: 'B', w: 100, h: 50});
         const c = insert({type: 'frame', name: 'C', w: 100, h: 50, x: 5, y: 900});
         return [a, b, c].map((id) => { const {x, y} = box(id); return [x, y]; })",
    );
    assert_eq!(boxes, json!([[380, 0], [560, 0], [5, 900]]));
    // A place that is given later counts as well.
    let later = agent.value(
        "const d = insert({type: 'frame', name: 'D', w: 100, h: 50}); update(d, {x: 7, y: 7});
         const {x, y} = box(d); return [x, y]",
    );
    assert_eq!(later, json!([7, 7]));
    // What was in a layer has no use for its old place on a page.
    let out = agent.value(
        "insert('Card', {type: 'rect', name: 'Chip', place: 'free', x: 3, y: 3, w: 20, h: 20});
         move('Chip', currentPage()); const {x, y} = box('Chip'); return [x > 300, y]",
    );
    assert_eq!(out, json!([true, 0]));
}

#[test]
fn a_layer_that_is_there_is_not_put_in_twice() {
    let (_office, design, agent) = office(&[screen()]);
    let before = design.now().revision;
    let why = agent.fail("insert('Card', get('Heading'))");
    assert!(
        why.contains("text \"Heading\" (heading1) is there already. Use `copy`"),
        "{why}"
    );
    let why = agent.fail(
        "insert('Card', {type: 'frame', children: [{type: 'frame', children: [get('Rent')]}]})",
    );
    assert!(
        why.contains("text \"Rent\" (rent0001) is there already."),
        "{why}"
    );
    let why = agent.fail("insert('Card', {type: 'frame', children: ['Rent', 'rent0001']})");
    assert!(
        why.contains("(rent0001) is there already. Use `copy` for another one like it, `move`"),
        "{why}"
    );
    let why = agent.fail("insert('Card', {type: 'frame', children: 'Rent'})");
    assert!(
        why.contains("`children` takes a list of layers, not `\"Rent\"`"),
        "{why}"
    );
    assert_eq!(design.now().revision, before);
    // Without its ID it is a new layer, and words are text.
    let said = agent.run("const {id, ...rest} = get('Rent'); insert('Card', {...rest, name: 'Again'}); insert('Card', {type: 'frame', name: 'Row', children: ['Gas']})");
    assert!(said.contains("Made 3 layers."), "{said}");
}

#[test]
fn an_id_of_ones_own_is_mentioned() {
    let (_office, _, agent) = office(&[screen()]);
    let said = agent.run(
        "return insert('Card', {type: 'text', id: 'gas-row', name: 'Gas', text: 'Gas'}).length",
    );
    assert!(
        said.contains(
            "- text \"Gas\": an ID is 8 letters and digits, so it can't be \"gas-row\". The layer got another"
        ),
        "{said}"
    );
    assert!(said.starts_with("8\n"), "{said}");
}

#[test]
fn a_layer_can_be_changed_by_what_it_is() {
    let (_office, design, agent) = office(&[screen()]);
    agent.run(
        "update(['Rent', find('Fibre')], {size: 20});
         update('Rent', (layer) => ({text: layer.text + ' due'}));
         update(find('Fibre'), (layer) => ({text: layer.text.toUpperCase()}))",
    );
    let doc = design.now().doc;
    let json = |id: &str| doc.layer(id.parse().unwrap()).unwrap().to_json();
    assert_eq!(json("rent0001")["text"], "Rent due");
    assert_eq!(json("rent0001")["size"], 20);
    assert_eq!(json("fibre001")["text"], "FIBRE");
    // A layer that was read can be given back, whole or without its layers.
    agent.run("const card = get('Card', {depth: 0}); card.gap = 20; update('Card', card)");
    agent.run("const card = get('Card'); card.children[0].text = 'Gas'; update('Card', card)");
    let doc = design.now().doc;
    assert_eq!(
        doc.children(&path("card0001")),
        ["rent0001", "fibre001"].map(|id| id.parse().unwrap())
    );
    assert_eq!(
        doc.layer("rent0001".parse().unwrap()).unwrap().to_json()["text"],
        "Gas"
    );
    assert_eq!(
        doc.layer("card0001".parse().unwrap()).unwrap().to_json()["gap"],
        20
    );
    for (code, why) in [
        (
            "update('Rent')",
            "update takes changes such as {fill: \"#fff\"}, not nothing",
        ),
        (
            "update(3, {})",
            "update takes a layer's ID, path or name, or a layer from find(), not 3",
        ),
        ("update('Rent', () => {})", "update takes changes such as"),
        (
            "insert('Card', 'text')",
            "insert takes a layer such as {type: \"frame\"}, not \"text\"",
        ),
        (
            "replace('Rent')",
            "replace takes a layer such as {type: \"text\"}, not nothing",
        ),
        ("walk('Card')", "walk takes a function"),
        (
            "find()",
            "find takes a name, or an object such as {type: \"text\"}",
        ),
    ] {
        let said = agent.fail(code);
        assert!(said.contains(why), "{code}: {said}");
    }
}

#[test]
fn a_layer_can_be_swapped_for_another() {
    let (_office, design, agent) = office(&[screen()]);
    let id = agent.value(
        "replace('Rent', {type: 'frame', name: 'Row', children: [{type: 'text', text: 'Gas'}]})",
    );
    assert_eq!(id, json!("rent0001"));
    let doc = design.now().doc;
    assert_eq!(doc.children(&path("rent0001")).len(), 1);
    assert!(
        agent
            .fail("replace('Row', {type: 'frame', children: ['fibre001']})")
            .contains("is there already")
    );
}

#[test]
fn layers_move_between_and_within_others() {
    let (_office, _, agent) = office(&[screen()]);
    let order = |of: &str| agent.value(&format!("get('{of}').children.map((child) => child.id)"));
    agent.run("move('Fibre', 0)");
    assert_eq!(order("Card"), json!(["fibre001", "rent0001"]));
    agent.run("move('Fibre', {after: 'Rent'})");
    assert_eq!(order("Card"), json!(["rent0001", "fibre001"]));
    agent.run("move(['Rent', 'Fibre'], 'Home', 0)");
    assert_eq!(
        order("Home"),
        json!(["rent0001", "fibre001", "heading1", "card0001"])
    );
    agent.run("move('Heading', 'Card', 'end')");
    assert_eq!(order("Card"), json!(["heading1"]));
    for (code, why) in [
        (
            "move('Rent', {before: 'Card', after: 'Card'})",
            "move takes a place such as 0, \"end\" or {before: layer}",
        ),
        (
            "move('Rent', 'Card', 'middle')",
            "a place is a number, \"start\", \"end\", {before: layer} or {after: layer}, not `\"middle\"`",
        ),
        ("move('Card', 'Card')", "Card"),
        ("move('Rent', 'Card', -1)", "a place is a number"),
    ] {
        let said = agent.fail(code);
        assert!(said.contains(why), "{code}: {said}");
    }
}

#[test]
fn copies_go_next_to_what_they_are_of() {
    let (_office, design, agent) = office(&[screen()]);
    let place = agent
        .value("const id = copy('Home', {name: 'Second'}); const {x, y} = box(id); return [x, y]");
    assert_eq!(place, json!([380, 0]));
    let order = agent.value("copy('rent0001', null, {name: 'Gas', text: 'Gas'}); copy('rent0001', 'screen01', {name: 'Top'}, 0); return get('card0001').children.map((child) => child.name)");
    assert_eq!(order, json!(["Rent", "Gas", "Fibre"]));
    // What is inside a copy can be different at once.
    agent.run("copy('card0001', undefined, {name: 'Other', override: {Rent: {text: 'Water'}}})");
    let doc = design.now().doc;
    let words = agent.value("get('Other').children.map((child) => child.text)");
    assert_eq!(words, json!(["Water", "Gas", "Fibre"]));
    // A page is copied with everything on it.
    let pages = doc.pages().len();
    agent.run("copy(currentPage(), {name: 'Next'}); copyPage('Next', 'Third')");
    let doc = design.now().doc;
    assert_eq!(doc.pages().len(), pages + 2);
    assert_eq!(&*doc.pages()[2].name, "Third");
}

#[test]
fn copying_a_component_makes_a_use_of_it() {
    let (_office, _, agent) = office(&button());
    let made = agent.value("get(copy('Button', null, {set: {label: 'Save'}}), {inside: true})");
    assert_eq!(made["of"], "button01");
    assert_eq!(made["children"][0]["text"], "Save");
}

#[test]
fn something_that_is_used_is_only_removed_on_purpose() {
    let (_office, design, agent) = office(&button());
    let why = agent.fail("remove('Button')");
    assert!(why.contains("Button"), "{why}");
    let why = agent.fail("remove('Button', {uses: 'keep'})");
    assert!(
        why.contains("`uses` is \"detach\" or \"remove\", not \"keep\""),
        "{why}"
    );
    agent.run("remove('Button', {uses: 'detach'})");
    let doc = design.now().doc;
    assert_eq!(
        doc.layer("use00001".parse().unwrap()).unwrap().kind,
        zoba_file::Kind::Frame
    );
    let said = agent.run("remove(findAll({type: 'frame'}))");
    assert!(said.contains("Removed 2."), "{said}");
}

#[test]
fn layers_are_found_by_what_they_have() {
    let (_office, _, agent) = office(&[screen(), button()[0].clone(), button()[1].clone()]);
    let ids = |code: &str| agent.value(&format!("findAll({code}).map((layer) => layer.id)"));
    assert_eq!(ids("/^r/i"), json!(["rent0001"]));
    assert_eq!(
        ids("{type: 'text', in: 'Card'}"),
        json!(["rent0001", "fibre001"])
    );
    assert_eq!(
        ids("{type: 'text', in: find('Card')}"),
        json!(["rent0001", "fibre001"])
    );
    assert_eq!(ids("{text: /^b/i}"), json!(["heading1"]));
    assert_eq!(ids("{of: 'Button'}"), json!(["use00001"]));
    assert_eq!(ids("{size: 24}"), json!(["heading1"]));
    assert_eq!(agent.value("findAll().length"), json!(8));
    assert_eq!(agent.value("find({text: 'Fibre'}).id"), json!("fibre001"));
    // One that was found has only the IDs of what is in it.
    assert_eq!(
        agent.value("find('Card').children"),
        json!(["rent0001", "fibre001"])
    );
    for (code, why) in [
        (
            "find({type: 'text', in: 'Card'})",
            "2 layers fit `{\"type\":\"text\",\"in\":\"Card\"}`: text \"Rent\" (rent0001), text \"Fibre\" (fibre001). Say more about the one you mean, or use `findAll`",
        ),
        ("find({text: 'Gas'})", "no layer fits `{\"text\":\"Gas\"}`"),
        ("find('Fibrd')", "Fibre"),
    ] {
        let said = agent.fail(code);
        assert!(said.contains(why), "{code}: {said}");
    }
}

#[test]
fn a_long_list_of_what_fits_is_cut() {
    let (_office, _, agent) = office(&[]);
    agent.run("for (let i = 0; i < 9; i++) insert({type: 'rect', name: 'Dot', w: 2, h: 2})");
    let why = agent.fail("find({name: 'Dot'})");
    assert!(why.contains(" and 3 more. Say more"), "{why}");
}

#[test]
fn a_walk_sees_every_layer_in_its_place() {
    let (_office, _, agent) = office(&[screen()]);
    let seen = agent.value(
        "walk((layer, at) => [layer.name, at.depth, at.index, at.page, at.parent?.name ?? null, at.box.w > 0])",
    );
    assert_eq!(
        seen,
        json!([
            ["Home", 0, 0, "page0001", null, true],
            ["Heading", 1, 0, "page0001", "Home", true],
            ["Card", 1, 1, "page0001", "Home", true],
            ["Rent", 2, 0, "page0001", "Card", true],
            ["Fibre", 2, 1, "page0001", "Card", true],
        ])
    );
    let skipped = agent.value(
        "walk('Home', (layer, at) => { if (layer.name === 'Card') at.skip(); return layer.name; })",
    );
    assert_eq!(skipped, json!(["Home", "Heading", "Card"]));
    let shallow = agent.value("walk('Home', (layer) => layer.children ?? null, {depth: 1})");
    assert_eq!(
        shallow,
        json!([["heading1", "card0001"], null, ["rent0001", "fibre001"]])
    );
    assert_eq!(
        agent.value("walk((layer) => layer.name, {depth: 0})"),
        json!(["Home"])
    );
    // As Pen has it.
    let pen = agent.value("Get('Card', (node, ctx) => { ctx.skipChildren(); return [ctx.node.id, ctx.bounds.w, ctx.parentCtx ?? null]; })");
    assert_eq!(pen, json!([["card0001", 260, null]]));
    assert!(
        agent
            .fail("walk(() => 1, {deep: 1})")
            .contains("it takes depth, inside and values, not `deep`")
    );
}

#[test]
fn a_box_is_where_a_layer_turned_out() {
    let (_office, _, agent) = office(&[screen()]);
    let card = agent.value("box('Card')");
    assert_eq!(
        (&card["x"], &card["w"], &card["pageX"]),
        (&json!(20), &json!(260), &json!(20))
    );
    assert_eq!(
        agent.value("box(currentPage())"),
        json!({"x": 0, "y": 0, "w": 300, "h": 400})
    );
    // Changes earlier in the snippet count.
    assert_eq!(
        agent.value("update('Home', {w: 400}); return box('Card').w"),
        json!(360)
    );
    let why = agent.fail("update('Rent', {hidden: true}); box('Rent')");
    assert!(
        why.contains("text \"Rent\" (rent0001) is hidden, so it isn't anywhere"),
        "{why}"
    );
}

#[test]
fn pages_can_be_made_moved_and_removed() {
    let (_office, design, agent) = office(&[screen()]);
    let names = || {
        design
            .now()
            .doc
            .pages()
            .iter()
            .map(|page| page.name.to_string())
            .collect::<Vec<_>>()
    };
    agent.run(
        "addPage('B'); addPage('A', {at: 0, background: '#EEEEEE'}); addPage('C', {at: {after: 'A'}});
         movePage('B', {before: 'C'})",
    );
    assert_eq!(names(), ["A", "B", "C", "Page 1"]);
    agent.run("movePage('A', 'end')");
    assert_eq!(names(), ["B", "C", "Page 1", "A"]);
    agent.run("movePage('A', 'start'); movePage('B', 3)");
    assert_eq!(names(), ["A", "C", "B", "Page 1"]);
    agent.run("removePage('C'); remove(pages()[1])");
    assert_eq!(names(), ["A", "Page 1"]);
    let pages = agent.value("pages()");
    assert_eq!(pages[0]["background"], "#EEEEEE");
    assert_eq!(
        (&pages[0]["current"], &pages[0]["isActive"]),
        (&json!(true), &json!(true))
    );
    assert_eq!(pages[1]["children"], json!(["screen01"]));
    for (code, why) in [
        (
            "movePage('Rent', 0)",
            "text \"Rent\" (rent0001) isn't a page",
        ),
        (
            "addPage('D', {at: 'middle'})",
            "a page's place is a number, not `\"middle\"`",
        ),
        (
            "addPage('D', {at: -1})",
            "a page's place is a number from 0",
        ),
        ("removePage('Z')", "Z"),
    ] {
        let said = agent.fail(code);
        assert!(said.contains(why), "{code}: {said}");
    }
}

#[test]
fn variables_and_axes_are_read_the_way_they_are_set() {
    let (_office, _, agent) = office(&[screen()]);
    let vars = agent.value("setVariables({ink: '#17231F', paper: {light: '#FFFFFF', dark: '#111111'}, gap: 12}); return variables()");
    assert_eq!(vars["ink"]["value"], "#17231F");
    assert_eq!(vars["gap"]["value"], 12);
    assert_eq!(
        agent.value("setVariables(variables()); return variables()"),
        vars
    );
    assert_eq!(agent.value("axes()"), json!({"mode": ["light", "dark"]}));
    agent.run("setAxes({mode: ['light', 'dark', 'dim']})");
    assert_eq!(agent.value("axes().mode.length"), json!(3));
    agent.run("update('Home', {fill: '$paper'}); renameVariable('$paper', 'wall')");
    assert_eq!(agent.value("get('Home').fill"), json!("$wall"));
    // Everything that isn't in the new list goes.
    let left = agent.value("setVariables({ink: '#000000'}, true); return Object.keys(variables())");
    assert_eq!(left, json!(["ink"]));
    let left =
        agent.value("SetVariables({gap: 4}, {replace: true}); return Object.keys(GetVariables())");
    assert_eq!(left, json!(["gap"]));
    assert!(
        agent
            .fail("setVariables('ink')")
            .contains("setVariables takes an object such as {ink: \"#17231F\"}")
    );
    assert!(
        agent
            .fail("setAxes(['mode'])")
            .contains("setAxes takes an object such as")
    );
}

#[test]
fn a_selection_is_what_the_user_picked() {
    let (_office, design, agent) = office(&[screen()]);
    assert_eq!(agent.value("selection()"), json!([]));
    design.select(Selection {
        page: None,
        layers: vec![path("rent0001"), path("gone0001")],
        ..Selection::default()
    });
    assert_eq!(
        agent.value("selection().map((layer) => layer.name)"),
        json!(["Rent"])
    );
    assert_eq!(agent.value("Selection().length"), json!(1));
}

#[test]
fn layers_can_be_arranged() {
    let (_office, _, agent) = office(&[]);
    let places = |code: &str| {
        agent.value(&format!(
            "for (const layer of findAll()) remove(layer);
             const [a, b, c] = [[0, 0, 10], [50, 30, 20], [90, 10, 30]].map(([x, y, w], i) =>
               insert({{type: 'rect', name: 'ABC'[i], x, y, w, h: 10}}));
             {code};
             return [a, b, c].map((id) => {{ const {{x, y}} = box(id); return [x, y]; }})"
        ))
    };
    assert_eq!(
        places("align([a, b, c], 'left')"),
        json!([[0, 0], [0, 30], [0, 10]])
    );
    assert_eq!(
        places("align([a, b, c], 'right')"),
        json!([[110, 0], [100, 30], [90, 10]])
    );
    assert_eq!(
        places("align([a, b, c], 'centre')"),
        json!([[55, 0], [50, 30], [45, 10]])
    );
    assert_eq!(
        places("align([a, b, c], 'top')"),
        json!([[0, 0], [50, 0], [90, 0]])
    );
    assert_eq!(
        places("align([a, b, c], 'middle')"),
        json!([[0, 15], [50, 15], [90, 15]])
    );
    assert_eq!(
        places("align([a, b, c], 'bottom')"),
        json!([[0, 30], [50, 30], [90, 30]])
    );
    assert_eq!(
        places("spaceOut([a, b, c], 'x', 5)"),
        json!([[0, 0], [15, 30], [40, 10]])
    );
    assert_eq!(
        places("spaceOut([a, b, c], 'down')"),
        json!([[0, 0], [50, 30], [90, 15]])
    );
    assert!(
        agent
            .fail("align(['A', 'B'], 'justify')")
            .contains("align takes \"left\", \"center\"")
    );
    assert!(
        agent
            .fail("align(['A', 'B'])")
            .contains("how to line them up is missing, and got `null`")
    );
    assert!(
        agent
            .fail("spaceOut(['A', 'B', 'C'])")
            .contains("spaceOut takes \"x\" or \"y\"")
    );
}

#[test]
fn a_frame_can_be_put_around_layers_and_taken_away() {
    let (_office, _, agent) = office(&[screen()]);
    let around = agent.value(
        "const row = wrap(['Rent', 'Fibre'], {name: 'Bills', fill: '#FFFFFF'});
         return [get(row).name, get(row).children.length, get('Card').children.length]",
    );
    assert_eq!(around, json!(["Bills", 2, 1]));
    let back = agent.value("const left = unwrap('Bills'); return [left, get('Card').children.map((child) => child.id)]");
    assert_eq!(
        back,
        json!([["rent0001", "fibre001"], ["rent0001", "fibre001"]])
    );
    assert!(
        agent.fail("wrap(['Rent', 'Heading'])").contains("Rent"),
        "they are in different layers"
    );
}

#[test]
fn a_use_can_be_taken_apart() {
    let (_office, _, agent) = office(&button());
    let made = agent.value(
        "detach('Pay rent'); const pay = get('Pay rent'); return [pay.type, pay.children[0].text]",
    );
    assert_eq!(made, json!(["frame", "Pay rent"]));
}

#[test]
fn empty_space_is_found_where_it_is_wanted() {
    let (_office, _, agent) = office(&[screen()]);
    let space = |code: &str| {
        let found = agent.value(code);
        json!([found["x"], found["y"]])
    };
    assert_eq!(space("emptySpace({w: 100, h: 100})"), json!([380, 0]));
    assert_eq!(space("emptySpace(100, 100, {gap: 20})"), json!([320, 0]));
    assert_eq!(
        space("emptySpace({w: 100, h: 100, near: 'Home', side: 'below', gap: 10})"),
        json!([0, 410])
    );
    assert_eq!(
        space("emptySpace({w: 100, h: 100, side: 'left'})"),
        json!([-180, 0])
    );
    assert_eq!(
        space("emptySpace({w: 100, h: 100, side: 'top'})"),
        json!([0, -180])
    );
    // As Pen has it.
    let pen = agent.value(
        "FindEmptySpace(currentPage(), {width: 100, height: 100, direction: 'right', padding: 30})",
    );
    assert_eq!(
        pen,
        json!({"x": 330, "y": 0, "in": "page0001", "parentId": "page0001"})
    );
    let other = agent.value("const id = addPage('Ideas'); const found = emptySpace({w: 5, h: 5, page: 'Ideas'}); return [found.in === id, found.x, found.y]");
    assert_eq!(other, json!([true, 0, 0]));
    assert!(
        agent
            .fail("emptySpace()")
            .contains("emptySpace takes how much room there has to be")
    );
    assert!(
        agent
            .fail("emptySpace({w: 1, h: 1, side: 'inside'})")
            .contains("`side` is \"right\"")
    );
}

#[test]
fn pictures_come_with_the_reply() {
    let (_office, _, agent) = office(&[screen()]);
    let code = "update('Home', {fill: '#102030'}); screenshot('Home', {scale: 1}); screenshot(['Card'], 'overview'); TakeScreenshot('Rent')";
    let reply = agent.ask("edit", json!({"file": HOME, "code": code}));
    let shown = pictures(&reply);
    assert_eq!(shown.len(), 3);
    assert_eq!((shown[0].w, shown[0].at(3, 3)), (300, "#102030".to_owned()));
    let why = agent.fail("screenshot('Home', {colour: 'red'})");
    assert!(why.contains("screenshot takes size, scale, area, margin, background, theme, alone, together and shadows, not `colour`"), "{why}");
}

#[test]
fn files_are_only_written_once_the_changes_are_in() {
    let (office, _, agent) = office(&[screen()]);
    let said = agent.run("return exportTo('Home', 'png', 'out/', {scale: 1})");
    assert!(
        said.contains("[\"") && said.contains("out/Home.png\"]"),
        "{said}"
    );
    assert!(said.contains("\nWritten:\n- "), "{said}");
    assert!(office.at("out/Home.png").exists());
    agent.run("Export(['Home'], {to: 'other.jpg'})");
    assert!(office.at("other.jpg").exists());
    agent.fail("exportTo('Home', 'png', 'gone.png'); throw new Error('no')");
    assert!(!office.at("gone.png").exists());
    let why = agent.fail("exportTo('Home', 'png', 'a/', {size: 3})");
    assert!(
        why.contains(
            "exportTo takes format, to, scale, quality, background, theme and shadows, not `size`"
        ),
        "{why}"
    );
    // The change is made, even when the file can't be.
    fs::write(office.at("taken"), "").unwrap();
    let said =
        agent.run("update('Rent', {text: 'Gas'}); exportTo('Home', 'png', 'taken/home.png')");
    assert!(said.contains("\nNot written: "), "{said}");
    assert_eq!(agent.value("get('Rent').text"), json!("Gas"));
}

const DOTS: &str = "for (let i = 0; i < 3; i++) dot(i)";

#[test]
fn scripts_and_shaders_are_kept_in_the_design() {
    let (_office, design, agent) = office(&[screen()]);
    let id = agent.value(&format!("writeAsset('dots.js', {DOTS:?})"));
    let id = id.as_str().unwrap().to_owned();
    assert!(id.starts_with("dots-"), "{id}");
    // Nothing uses it yet, so it is still there but wouldn't be saved.
    let all = agent.value("assets()");
    assert_eq!(
        all,
        json!([{"id": id, "mime": "text/javascript", "used": false}])
    );
    agent.run(&format!(
        "insert({{type: 'script', name: 'Dots', asset: {id:?}, w: 50, h: 50}})"
    ));
    assert_eq!(agent.value(&format!("readAsset({id:?})")), json!(DOTS));
    let new = agent.value(&format!(
        "editAsset({id:?}, {{find: 'i < 3', replace: 'i < 5'}})"
    ));
    assert_ne!(new, json!(id));
    assert_eq!(agent.value("get('Dots').asset"), new);
    assert_eq!(
        agent.value(&format!("ReadAsset({new})")),
        json!(DOTS.replace('3', "5"))
    );
    assert_eq!(
        design
            .now()
            .doc
            .assets()
            .filter(|asset| asset.id.name() == "dots")
            .count(),
        1,
        "the old one isn't kept"
    );
    // One that is changed twice can go by the ID it had at first.
    let twice = agent.value(&format!(
        "editAsset({new}, {{find: '5', replace: '6'}}); return readAsset(editAsset({new}, {{find: '6', replace: '7'}}))"
    ));
    assert_eq!(twice, json!(DOTS.replace('3', "7")));
    let new = agent.value("get('Dots').asset");
    let new = json!(new).to_string();
    for (code, why) in [
        (
            format!(
                "editAsset({new}, {{find: 'i <', replace: 'j <'}}); editAsset({new}, {{find: 'zz', replace: ''}})"
            ),
            "`\"zz\"` isn't in it",
        ),
        (
            format!("editAsset({new}, {{find: 'i', replace: 'j'}})"),
            "times. Give more of the text around it, or set `all: true`",
        ),
        (
            format!("editAsset({new}, ['x'])"),
            "an edit is an object such as",
        ),
        (
            "readAsset('gone')".to_owned(),
            "there is no asset `gone`. There are ",
        ),
        (
            "writeAsset('a.js')".to_owned(),
            "its text is missing, and got `null`",
        ),
    ] {
        let said = agent.fail(&code);
        assert!(said.contains(why), "{code}: {said}");
    }
}

#[test]
fn a_picture_on_disk_can_be_used() {
    let (office, _, agent) = office(&[screen()]);
    agent.run("exportTo('Home', 'png', 'home.png', {scale: 1})");
    let id = agent.value("const id = addPicture('home.png'); update('Card', {fill: {paint: 'image', asset: id}}); return id");
    assert!(id.as_str().unwrap().starts_with("home-"), "{id}");
    assert_eq!(
        agent.value("assets()"),
        json!([{"id": id, "mime": "image/png", "used": true, "w": 300, "h": 400}])
    );
    let why = agent.fail("readAsset(assets()[0])");
    assert!(
        why.contains("is image/png, which has no text to read"),
        "{why}"
    );
    fs::write(office.at("notes.txt"), "hello").unwrap();
    assert!(
        agent
            .fail("addPicture('notes.txt')")
            .contains("notes.txt: ")
    );
    assert!(agent.fail("addPicture('gone.png')").contains("gone.png: "));
    let (_other, _, agent) = crate::testing::office(&[]);
    assert!(
        agent
            .fail("readAsset('x')")
            .contains("there is no asset `x`. The design has none")
    );
}

#[test]
fn another_design_can_be_a_library() {
    let (office, design, agent) = office(&[screen()]);
    fs::create_dir(office.at("kit")).unwrap();
    office.add("kit/ui.zob", &[button()[0].clone()]);
    let made = agent.value(
        "const all = useLibrary('ui', 'kit/ui.zob');
         insert('Card', {type: 'use', of: 'ui:Button', name: 'Pay', set: {label: 'Pay now'}});
         return [all, get('Pay', {inside: true}).children[0].text, box('Pay').w > 50, libraries()]",
    );
    assert_eq!(
        made,
        json!([["ui:Button"], "Pay now", true, {"ui": "kit/ui.zob"}])
    );
    assert_eq!(&*design.now().doc.libraries()[0].file, "kit/ui.zob");
    let said = agent.told("read", json!({"file": HOME}));
    assert!(
        said.contains("Libraries:\n- ui: kit/ui.zob, 1 component"),
        "{said}"
    );
    assert!(
        agent
            .fail("useLibrary('b', 'gone.zob')")
            .contains("there is no design at ")
    );
    assert!(agent.fail("removeLibrary('ui')").contains("ui"));
    agent.run("removeLibrary('ui', {uses: 'detach'})");
    assert_eq!(agent.value("libraries()"), json!({}));
    assert_eq!(agent.value("get('Pay').type"), json!("frame"));
}

#[test]
fn a_design_has_a_name() {
    let (_office, design, agent) = office(&[]);
    agent.run("renameDesign('Bills app')");
    assert_eq!(&**design.now().doc.name(), "Bills app");
}

#[test]
fn a_part_of_a_use_is_a_target_too() {
    let (_office, _, agent) = office(&button());
    agent.run("update('Pay rent/Label', {fill: '#FFEE00'})");
    assert_eq!(
        agent.value("get('use00001/label001').fill"),
        json!("#FFEE00")
    );
    assert!(
        agent
            .fail("move('use00001/label001', 0)")
            .contains("can't be moved within a component")
    );
    assert!(
        agent
            .fail("move('Button', 'Button', {before: 'use00001/label001'})")
            .contains("is part of a component")
    );
}

#[test]
fn files_are_told_apart_by_their_names_and_content() {
    for (name, text, mime) in [
        ("dots.js", "", "text/javascript"),
        ("dots.MJS", "", "text/javascript"),
        ("grain.sksl", "", "x-shader/x-fragment"),
        ("grain.frag", "", "x-shader/x-fragment"),
        ("logo.svg", "", "image/svg+xml"),
        ("logo", "  <svg width='3'></svg>", "image/svg+xml"),
        (
            "logo",
            "<?xml version='1'?><svg width='3'></svg>",
            "image/svg+xml",
        ),
        (
            "glow",
            "void mainImage(out vec4 c, in vec2 p) {}",
            "x-shader/x-fragment",
        ),
        (
            "glow",
            "half4 main(float2 p) { return half4(1); }",
            "x-shader/x-fragment",
        ),
        ("dots", "rect(0, 0, 1, 1)", "text/javascript"),
    ] {
        assert_eq!(mime_of(name, text), mime, "{name} {text}");
    }
}

#[test]
fn the_way_to_another_file_moves_with_both() {
    let way = |from: &str, to: &str| relative(FilePath::new(from), FilePath::new(to));
    assert_eq!(way("/a/b", "/a/b/kit.zob"), "kit.zob");
    assert_eq!(way("/a/b", "/a/kit/ui.zob"), "../kit/ui.zob");
    assert_eq!(way("/a/b/c", "/a/ui.zob"), "../../ui.zob");
    // Nothing is shared but the disk.
    assert_eq!(way("/a/b", "/c/ui.zob"), "/c/ui.zob");
}

#[test]
fn what_the_prelude_never_asks_for_is_refused() {
    let (office, design, agent) = office(&[screen()]);
    let around = office.desk.surroundings(&design);
    let views = office.desk.views(&design).branch();
    let doc = design.now().doc;
    let mut hands = Hands::new(
        &agent,
        &doc,
        views,
        &around,
        office.at(""),
        Selection::default(),
    );
    assert_eq!(
        hands.call("explode", vec![]),
        Err("`explode` can't be used here".to_owned())
    );
    assert_eq!(
        hands.call("insert", vec![json!("Card"), json!(3)]),
        Err("expected an object, not `3`".to_owned())
    );
    assert_eq!(
        hands.call(
            "move",
            vec![json!("Rent"), json!(null), json!({"near": "Card"})]
        ),
        Err("a place is {before: layer} or {after: layer}".to_owned())
    );
    assert!(
        hands
            .call("movePage", vec![json!("page0001"), json!({"near": 1})])
            .is_err()
    );
    let work = hands.finish().unwrap();
    assert!(work.delta.is_empty());
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 128,
        rng_seed: proptest::test_runner::RngSeed::Fixed(20_261_224),
        ..ProptestConfig::default()
    })]

    /// The way from a folder to a file always leads there.
    #[test]
    fn a_way_leads_to_the_file(
        from in proptest::collection::vec("[ab]", 1..5),
        to in proptest::collection::vec("[ab]", 1..5),
    ) {
        let folder = PathBuf::from("/").join(from.join("/"));
        let file = PathBuf::from("/").join(to.join("/")).join("ui.zob");
        let way = relative(&folder, &file);
        let mut at = folder;
        for part in FilePath::new(&way).components() {
            match part {
                Component::ParentDir => prop_assert!(at.pop()),
                Component::RootDir => at = PathBuf::from("/"),
                part => at.push(part),
            }
        }
        prop_assert_eq!(at, file);
    }

    /// Edits to a text do what the same ones do one by one.
    #[test]
    fn a_text_is_edited_as_asked(text in "[ab ]{0,12}", find in "[ab]{1,2}", new in "[abc]{0,3}") {
        let count = text.matches(&find).count();
        let edit = |all: bool| edited(&text, &json!([{"find": find, "replace": new, "all": all}]));
        prop_assert_eq!(edit(true).is_ok(), count > 0);
        prop_assert_eq!(edit(false).is_ok(), count == 1);
        if let Ok(done) = edit(true) {
            prop_assert_eq!(done, text.replace(&find, &new));
        }
        prop_assert_eq!(edited(&text, &json!([])), Ok(text));
    }
}
