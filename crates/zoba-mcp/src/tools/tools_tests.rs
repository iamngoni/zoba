//
//  Zoba
//  tools_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for the tools, used the way agents use them.

use std::fs;

use serde_json::{Value as Json, json};
use zoba_doc::testing::path;
use zoba_engine::{Author, Selection, View};
use zoba_file::JsonMap;

use super::*;
use crate::testing::{Asks as _, HOME, Office, button, office, png, screen};

#[test]
fn every_tool_says_what_it_takes() {
    let mut names: Vec<&str> = Vec::new();
    for tool in Tool::ALL {
        assert!(!names.contains(&tool.name));
        names.push(tool.name);
        assert!(tool.about.len() > 80 && !tool.title.is_empty(), "{tool:?}");
        // Some programs that run agents cut descriptions off.
        assert!(tool.about.len() < 8_000, "{tool:?}");
        let takes: Json = serde_json::from_str(tool.takes).unwrap();
        assert_eq!(takes["type"], "object", "{tool:?}");
        let properties = takes["properties"].as_object().unwrap();
        let required = takes["required"].as_array().cloned().unwrap_or_default();
        for name in &required {
            assert!(
                properties.contains_key(name.as_str().unwrap()),
                "{tool:?} {name}"
            );
        }
        if matches!(tool.run, Run::OnDesign(_)) {
            assert!(required.contains(&json!("file")), "{tool:?}");
        }
        for (name, about) in properties {
            let is_known = about.get("description").is_some() || about.get("enum").is_some();
            assert!(is_known, "{tool:?} {name}");
        }
    }
}

#[test]
fn every_argument_a_tool_names_is_one_it_takes() {
    // With what each action needs, nothing is left over.
    let (office, _, agent) = office(&[screen()]);
    fs::write(
        office.at("app.pen"),
        json!({"version": "2.28", "children": []}).to_string(),
    )
    .unwrap();
    agent.told(
        "asset",
        json!({"file": HOME, "action": "write", "name": "a.js", "text": "return []"}),
    );
    for (tool, args) in [
        (
            "files",
            json!({"action": "new", "file": "new.zob", "name": "New"}),
        ),
        ("files", json!({"action": "list"})),
        ("selection", json!({"file": HOME})),
        (
            "read",
            json!({"file": HOME, "layers": ["Home"], "find": "Rent", "depth": 1, "inside": true, "values": true, "version": 0}),
        ),
        (
            "edit",
            json!({"file": HOME, "code": "1", "what": "Nothing", "check": false}),
        ),
        (
            "screenshot",
            json!({"file": HOME, "version": 0, "layers": ["Home"], "size": "overview",
            "area": {"x": 1, "y": 1, "w": 5, "h": 5}, "margin": 1, "alone": false, "together": false,
            "background": "#FFFFFF", "scale": 1}),
        ),
        ("check", json!({"file": HOME, "layers": ["Home"]})),
        (
            "asset",
            json!({"file": HOME, "action": "write", "name": "b.js", "text": "return []"}),
        ),
        (
            "comments",
            json!({"file": HOME, "action": "add", "layer": "Home", "text": "Hi", "x": 1, "y": 2}),
        ),
        (
            "comments",
            json!({"file": HOME, "action": "list", "resolved": true}),
        ),
        (
            "history",
            json!({"file": HOME, "action": "undo", "steps": 1, "whose": "Claude"}),
        ),
        ("history", json!({"file": HOME, "before": 9, "count": 3})),
        ("import", json!({"from": "app.pen", "to": "app2.zob"})),
        (
            "export",
            json!({"file": HOME, "version": 0, "layers": ["Home"], "to": "a/", "format": "png",
            "scale": 1, "quality": 50, "background": "#FFFFFF", "shadows": true}),
        ),
    ] {
        let said = agent.told(tool, args.clone());
        assert!(
            !said.contains("so that did nothing"),
            "{tool} {args}: {said}"
        );
    }
}

fn plain(office: &Office, text: &str) -> String {
    Office::plain(&office.folder, text)
}

#[test]
fn designs_are_listed_where_they_can_be_found() {
    let office = Office::new();
    let agent = office.agent("Claude");
    assert_eq!(
        agent.told("files", json!({})),
        "There are no designs yet. `files` with `action: \"new\"` makes one"
    );
    let home = office.add(HOME, &[screen()]);
    let other = office.add("other.zob", &[]);
    office.desk.engine().close(&other, &Author::User).unwrap();
    fs::create_dir_all(office.at("site/node_modules")).unwrap();
    fs::create_dir_all(office.at(".git")).unwrap();
    for name in [
        "site/app.pen",
        "site/node_modules/kit.zob",
        ".git/old.zob",
        "site/notes.txt",
    ] {
        fs::write(office.at(name), "").unwrap();
    }
    office.desk.engine().set_front(Some(&home));
    let codex = office.agent("Codex");
    codex.told(
        "edit",
        json!({"file": HOME, "code": "update('Rent', {size: 20})", "what": "Bigger rent"}),
    );
    let said = plain(&office, &agent.told("files", json!({})));
    assert_eq!(
        said.replace('\\', "/"),
        "Open:\n\
         - /project/home.zob \"Test\", 5 layers. The user is looking at it. Codex is working on frame \"Home\" (screen01): Bigger rent\n\
         In /project:\n\
         - other.zob\n\
         - site/app.pen, made with Pen. `import` makes a .zob of it\n\
         Open before:\n\
         - /project/other.zob \"Test\""
    );
    // An agent that works nowhere in particular still sees the rest.
    let nowhere = crate::Agent::new(&office.desk, "Codex", None);
    assert!(
        !nowhere
            .told("files", json!({"action": "list"}))
            .contains("other.zob\n- site")
    );
}

#[test]
fn a_design_is_made_saved_and_closed() {
    let office = Office::new();
    let agent = office.agent("Claude");
    let said = agent.told(
        "files",
        json!({"action": "new", "file": "app/bills", "name": "Bills"}),
    );
    let page = office.desk.engine().designs()[0].now().doc.pages()[0].clone();
    assert_eq!(
        plain(&office, &said),
        format!(
            "Made /project/app/bills.zob. Its page is \"{}\" ({})",
            page.name, page.id
        )
    );
    let why = agent.refused("files", json!({"action": "new", "file": "app/bills.zob"}));
    assert!(why.starts_with("there is already a file at "), "{why}");
    agent.told("edit", json!({"file": "app/bills.zob", "code": "insert({type: 'text', name: 'Rent', text: 'Rent'})"}));
    let on_disk = || fs::read_to_string(office.at("app/bills.zob")).unwrap();
    assert!(!on_disk().contains("Rent"));
    let said = agent.told("files", json!({"action": "save", "file": "bills"}));
    assert_eq!(plain(&office, &said), "/project/app/bills.zob is saved.");
    assert!(on_disk().contains("Rent"));
    let said = agent.told("files", json!({"file": "app/bills.zob"}));
    assert!(said.starts_with("\"Bills\" in "), "{said}");
    let said = agent.told("files", json!({"action": "close", "file": "app/bills.zob"}));
    assert_eq!(
        plain(&office, &said),
        "Closed /project/app/bills.zob. Everything in it is saved."
    );
    assert!(office.desk.engine().designs().is_empty());
    assert_eq!(
        agent.refused("files", json!({"action": "open"})),
        "`file` is missing: the path of a .zob file"
    );
    assert_eq!(
        agent.refused("files", json!({"action": "burn", "file": HOME})),
        "`action` is list, open, new, save or close, not `burn`"
    );
}

#[test]
fn what_the_user_sees_is_told() {
    let (office, design, agent) = office(&[screen()]);
    assert!(
        agent
            .told("selection", json!({}))
            .starts_with("The user has no design in front of them.")
    );
    office.desk.engine().set_front(Some(&design));
    let said = agent.told("selection", json!({}));
    assert_eq!(
        plain(&office, &said),
        "/project/home.zob \"Test\"\nNothing is selected"
    );
    design.select(Selection {
        page: Some("page0001".parse().unwrap()),
        layers: vec![path("rent0001"), path("card0001"), path("gone0001")],
        view: Some(View {
            x: 10.4,
            y: -0.2,
            w: 800.0,
            h: 600.0,
            zoom: 0.5,
        }),
    });
    let codex = office.agent("Codex");
    codex.told(
        "edit",
        json!({"file": HOME, "code": "addPage('Next')", "what": "A page"}),
    );
    let said = agent.told("selection", json!({}));
    let lines: Vec<&str> = said.lines().collect();
    assert_eq!(lines[1], "On page \"Page 1\" (page0001)");
    assert_eq!(lines[2], "In view: 800×600 at 10,0, at 50%");
    assert_eq!(lines[3], "Selected:");
    assert!(
        lines[4].starts_with("{\"id\":\"rent0001\"") && lines[4].contains("  // at 12,12 size "),
        "{said}"
    );
    assert!(lines[5].ends_with(", 2 layers in it, not shown"), "{said}");
    assert_eq!(lines[6], "Codex is working in it: A page");
    let named = agent.told("selection", json!({"file": HOME}));
    assert!(named.contains("Selected:"), "{named}");
}

#[test]
fn a_selection_can_be_very_big() {
    let layers: Vec<Json> = (0..70)
        .map(|at| json!({"id": format!("tile00{at:02}"), "type": "rect", "x": at * 20, "w": 10, "h": 10}))
        .collect();
    let (_office, design, agent) = office(&layers);
    design.select(Selection {
        page: None,
        layers: (0..70).map(|at| path(&format!("tile00{at:02}"))).collect(),
        view: None,
    });
    let said = agent.told("selection", json!({"file": HOME}));
    assert!(said.ends_with("… and 10 more"), "{said}");
}

#[test]
fn an_overview_has_what_there_is_to_know() {
    let (office, _, agent) = office(&[screen(), button()[0].clone(), button()[1].clone()]);
    agent.run(
        "setVariables({ink: {value: '#17231F', about: 'For text'}, paper: {light: '#FFFFFF', dark: '#111111'}});
         update('Button', {about: 'The only button'});
         const set = insert({type: 'frame', name: 'Chip', variants: {tone: ['calm', 'loud']}, layout: 'row', gap: 8, children: [
           {type: 'frame', name: 'Calm', component: true, variant: {tone: 'calm'}, w: 20, h: 20},
           {type: 'frame', name: 'Loud', component: true, variant: {tone: 'loud'}, w: 20, h: 20}]});
         addPage('Ideas')",
    );
    agent.told(
        "comments",
        json!({"file": HOME, "action": "add", "layer": "Rent", "text": "Why?"}),
    );
    let said = plain(&office, &agent.told("read", json!({"file": HOME})));
    for line in [
        "\"Test\" in /project/home.zob, 11 layers",
        "Themes:\n- mode: light, dark",
        "Variables (2):\n- ink: #17231F, For text\n- paper: #FFFFFF, in mode dark #111111",
        "- frame \"Button\" (button01), takes label, The only button",
        "variants tone: calm|loud",
        "Page \"Page 1\" (page0001), 4 layers\n- frame \"Home\" (screen01) at 0,0 size 300×400",
        "Page \"Ideas\" (",
        "1 comment waiting for an answer. `comments` shows them",
    ] {
        assert!(said.contains(line), "{line}\nin\n{said}");
    }
}

#[test]
fn a_big_design_is_not_told_all_at_once() {
    let (_office, _, agent) = office(&[]);
    agent.told("edit", json!({"file": HOME, "check": false, "code": "
        for (let i = 0; i < 160; i++) insert({type: 'frame', name: `S${i}`, component: true, x: i * 20, y: 0, w: 10, h: 10});
        setVariables(Object.fromEntries(Array.from({length: 160}, (_, i) => [`v${i}`, i])));
        insert({type: 'frame', name: 'Deep', x: 0, y: 100, w: 10, h: 10, children: Array.from({length: 30}, () => (
          {type: 'frame', name: 'Row', w: 5, h: 5, children: Array.from({length: 20}, () => ({type: 'rect', w: 1, h: 1}))}))});
    "}));
    let said = agent.told("read", json!({"file": HOME}));
    assert_eq!(said.matches("… and 10 more").count(), 2, "{said}");
    assert!(said.contains("… and 11 more"), "{said}");
    // It goes as deep as fits.
    let deep = agent.told("read", json!({"file": HOME, "layers": "Deep"}));
    assert_eq!(deep.lines().count(), 31, "{deep}");
    assert!(deep.contains("20 layers in it, not shown"));
    let all = agent.told("read", json!({"file": HOME, "layers": "Deep", "depth": 5}));
    assert_eq!(all.lines().count(), 401);
    assert!(all.ends_with("… 231 more layers were left out"));
    let found = agent.told("read", json!({"file": HOME, "find": {"type": "rect"}}));
    assert!(found.starts_with("600 layers fit:"), "{found}");
    assert!(found.ends_with("… and 200 more"));
}

#[test]
fn long_layers_are_read_less_deep() {
    let (_office, _, agent) = office(&[]);
    agent.told("edit", json!({"file": HOME, "check": false, "code": "
        insert({type: 'frame', name: 'Letters', w: 100, h: 100, children: Array.from({length: 20}, (_, i) => (
          {type: 'frame', name: `Letter ${i}`, w: 10, h: 10, children: Array.from({length: 10}, () => (
            {type: 'text', w: 5, text: 'Dear landlord, '.repeat(20)}))}))})"}));
    let said = agent.told("read", json!({"file": HOME, "layers": "Letters"}));
    assert_eq!(said.lines().count(), 21, "{said}");
    assert!(said.contains("10 layers in it, not shown"));
    // Whoever says how deep gets that, as far as it goes.
    let said = agent.told(
        "read",
        json!({"file": HOME, "layers": "Letters", "depth": 2}),
    );
    assert!(
        said.contains("more letters were left out. Ask for less at a time."),
        "{said}"
    );
}

#[test]
fn layers_are_read_and_found() {
    let (_office, design, agent) = office(&[screen(), button()[0].clone(), button()[1].clone()]);
    let read = |more: Json| {
        let mut args = json!({"file": HOME});
        args.as_object_mut()
            .unwrap()
            .extend(zoba_doc::testing::map(&more));
        agent.told("read", args)
    };
    let card = read(json!({"layers": "Card"}));
    assert_eq!(card.lines().count(), 3);
    assert!(
        card.lines()
            .nth(1)
            .unwrap()
            .starts_with("  {\"id\":\"rent0001\""),
        "{card}"
    );
    let inside = read(json!({"layers": ["Pay rent"], "inside": true}));
    assert!(inside.contains("\"id\":\"use00001/label001\""), "{inside}");
    let part = read(json!({"layers": ["use00001/label001"]}));
    assert!(
        part.starts_with("{\"id\":\"use00001/label001\"") && part.contains("  // at 20,10 size "),
        "{part}"
    );
    let found = read(json!({"find": "{\"type\": \"text\", \"in\": \"Card\"}"}));
    assert!(
        found.starts_with("2 layers fit:\n{\"id\":\"rent0001\""),
        "{found}"
    );
    let within = read(json!({"find": {"type": "text"}, "layers": ["Home"]}));
    assert!(within.starts_with("3 layers fit:"), "{within}");
    assert_eq!(
        read(json!({"find": {"text": "Gas"}})),
        "No layer fits `{\"text\":\"Gas\"}`."
    );
    let why = agent.refused("read", json!({"file": HOME, "layers": ["Rents"]}));
    assert!(why.contains("Rent"), "{why}");
    let before = design.now().revision;
    agent.run("update('Rent', {text: 'Gas'})");
    assert!(read(json!({"layers": "Rent"})).contains("\"text\":\"Gas\""));
    assert!(read(json!({"layers": "Rent", "version": before})).contains("\"text\":\"Rent\""));
    let why = agent.refused("read", json!({"file": HOME, "version": 999}));
    assert!(!why.is_empty());
}

#[test]
fn an_edit_says_what_it_did() {
    let (_office, design, agent) = office(&[screen()]);
    let said = agent.run(
        "print('One', 2); insert('Card', {type: 'frame', name: 'Row', children: [{type: 'text', name: 'Gas', text: 'Gas'}, {type: 'icon', icon: 'flame'}]}); return {a: 1}",
    );
    let doc = design.now().doc;
    let row = doc.layers().find(|layer| layer.name() == "Row").unwrap().id;
    let gas = doc.layers().find(|layer| layer.name() == "Gas").unwrap().id;
    let revision = design.now().revision;
    assert_eq!(
        said,
        format!(
            "One 2\n{{\"a\":1}}\nMade 3 layers. This is version {revision}.\n\
             - frame \"Row\" ({row}) in frame \"Card\" (card0001): Gas {gas}"
        )
    );
    assert_eq!(
        agent.run("print(1); 2"),
        "1",
        "whoever prints says what is worth seeing"
    );
    // The IDs of new layers are there already.
    let said = agent.run("insert('Card', [{type: 'text', text: 'a'}, {type: 'text', text: 'b'}])");
    assert!(said.starts_with("Made 2 layers."), "{said}");
    assert_eq!(
        agent.run("update('Rent', {text: 'Rent'})"),
        "Done. Nothing was changed, printed or returned."
    );
    let said = agent.run("return [1, NaN]");
    assert_eq!(said, "[1,null]\nTake note: in what it returned, [1] is NaN");
    let said = agent.run(
        "remove('Row'); update('Rent', {size: 20}); insert('Card', {type: 'rect', w: 5, h: 5})",
    );
    assert!(
        said.starts_with("Made 1 layer, changed 1, removed 3. This is version "),
        "{said}"
    );
}

#[test]
fn an_edit_is_called_after_what_it_did() {
    let (_office, design, agent) = office(&[screen()]);
    let label = |code: &str| {
        agent.run(code);
        let latest = design.history(None, 1).remove(0);
        latest.note.unwrap().what.to_string()
    };
    assert_eq!(
        label("insert('Card', {type: 'text', name: 'Gas', text: 'Gas'})"),
        "Made \"Gas\""
    );
    assert_eq!(
        label("update(['Gas', 'Rent'], {size: 20})"),
        "Changed \"Rent\" and 1 more"
    );
    assert_eq!(label("remove('Gas')"), "Removed \"Gas\"");
    assert_eq!(
        label("for (let i = 0; i < 2; i++) insert('Card', {type: 'rect', w: 5, h: 5})"),
        "Made 2 layers"
    );
    assert_eq!(
        label("setVariables({ink: '#000000'})"),
        "Changed the design"
    );
    agent.told(
        "edit",
        json!({"file": HOME, "code": "remove('Rent')", "what": "Out with the rent"}),
    );
    let latest = design.history(None, 1).remove(0);
    assert_eq!(&*latest.note.unwrap().what, "Out with the rent");
}

#[test]
fn many_new_layers_are_not_all_named() {
    let (_office, _, agent) = office(&[]);
    let said = agent.told("edit", json!({"file": HOME, "check": false, "code": "
        for (let i = 0; i < 3; i++) insert({type: 'frame', name: `Screen ${i}`, w: 10, h: 10, children:
          Array.from({length: 40}, (_, n) => ({type: 'rect', name: `R${n}`, w: 1, h: 1}))})"}));
    assert!(
        said.contains(", and 12 more\n… and more. `read` lists them"),
        "{said}"
    );
}

#[test]
fn code_is_taken_however_it_is_wrapped() {
    let (_office, _, agent) = office(&[]);
    let run = |code: &str| agent.told("edit", json!({"file": HOME, "script": code}));
    assert_eq!(run("```js\nreturn 1 + 1\n```\n"), "2");
    assert_eq!(run("```\nreturn 2\n```"), "2");
    assert!(
        agent
            .refused("edit", json!({"file": HOME}))
            .starts_with("`code` is missing: the JavaScript to run")
    );
}

#[test]
fn what_looks_wrong_is_told_once() {
    let (_office, _, agent) = office(&[screen()]);
    let said = agent.run("update('Heading', {fill: '#FAFAFA'})");
    assert!(
        said.contains(
            "\nThis looks wrong now:\n- \"Heading\" (`heading1`): its words are #FAFAFA on #FFFFFF"
        ),
        "{said}"
    );
    // It was there before, so it isn't news.
    let said = agent.run("update('Rent', {size: 18})");
    assert!(!said.contains("looks wrong"), "{said}");
    // Another one with the same trouble is.
    let said = agent.run("update('Rent', {fill: '#EEEEEE'})");
    assert!(said.contains("\"Rent\""), "{said}");
    let said = agent.told(
        "edit",
        json!({"file": HOME, "check": false, "code": "update('Fibre', {fill: '#EEEEEE'})"}),
    );
    assert!(!said.contains("looks wrong"), "{said}");
}

#[test]
fn what_may_be_meant_is_told_apart() {
    let (_office, _, agent) = office(&[screen()]);
    // The list goes on below the end of the screen, which may scroll.
    let said = agent.run("update('Home', {h: 90})");
    let doubt = "\nThis may be wrong, or meant that way:\n- ";
    assert!(said.contains(doubt), "{said}");
    assert!(!said.contains("looks wrong"), "{said}");
    let said = agent.run(
        "for (let i = 0; i < 9; i++) insert({type: 'frame', name: `S${i}`, w: 200, h: 40, clip: true, fill: '#FFFFFF',
           layout: 'column', children: [{type: 'text', name: `T${i}`, text: 'One', size: 40}]})",
    );
    assert_eq!(said.matches("\n- \"").count(), 3, "{said}");
    assert!(
        said.contains("\n… and 6 more like that. `check` lists them all"),
        "{said}"
    );
}

#[test]
fn many_mistakes_are_not_all_told() {
    let (_office, _, agent) = office(&[]);
    let said = agent.run(
        "for (let i = 0; i < 14; i++) insert({type: 'frame', name: `S${i}`, w: 200, h: 60, fill: '#FFFFFF', children: [
           {type: 'text', name: `T${i}`, x: 10, y: 10, text: 'Hi', fill: '#FFFFF' + '0123456789ABCD'[i]}]})",
    );
    assert!(
        said.contains("\n… and 4 more. `check` lists them all"),
        "{said}"
    );
}

#[test]
fn work_that_would_be_undone_is_not() {
    let (office, design, claude) = office(&[screen()]);
    let codex = office.agent("Codex");
    claude.told("read", json!({"file": HOME, "layers": "Rent"}));
    codex.run("update('Rent', {text: 'Rent, due Friday'})");
    let why = claude.fail("update('Rent', {text: 'Rent R7,500'})");
    assert!(
        why.starts_with("Nothing was changed, because it would undo this:\n- "),
        "{why}"
    );
    assert!(why.contains("Codex"), "{why}");
    assert!(
        why.contains("\nChanged by others since you last looked:\n- Codex changed text \"Rent\""),
        "{why}"
    );
    assert!(
        why.contains("`fix: {edit: 1, changes: []}` runs it again as it is"),
        "{why}"
    );
    let text = || {
        let doc = design.now().doc;
        doc.layer("rent0001".parse().unwrap()).unwrap().to_json()["text"].clone()
    };
    assert_eq!(text(), "Rent, due Friday");
    // Now it knows, and may.
    claude.told(
        "edit",
        json!({"file": HOME, "fix": {"edit": 1, "changes": []}}),
    );
    assert_eq!(text(), "Rent R7,500");
    // Changes to other things are never in the way.
    codex.run("update('Fibre', {text: 'Fibre R849'})");
    let said = claude.run("update('Heading', {text: 'Due'})");
    assert!(said.contains("Codex changed text \"Fibre\""), "{said}");
}

#[test]
fn several_agents_can_work_in_one_design_at_once() {
    let (office, design, _) = office(&[screen()]);
    std::thread::scope(|scope| {
        for name in ["Claude", "Codex", "Gemini"] {
            let agent = office.agent(name);
            scope.spawn(move || {
                for number in 0..8 {
                    let code = format!("insert('Card', {{type: 'text', name: '{name} {number}', text: '{number}'}})");
                    agent.told("edit", json!({"file": HOME, "code": code, "check": number % 4 == 0}));
                    agent.told("read", json!({"file": HOME, "layers": "Card"}));
                }
            });
        }
    });
    let doc = design.now().doc;
    assert_eq!(doc.children(&path("card0001")).len(), 2 + 24);
    for name in ["Claude", "Codex", "Gemini"] {
        let own: Vec<_> = doc
            .layers()
            .filter(|layer| layer.name().starts_with(name))
            .collect();
        assert_eq!(own.len(), 8);
    }
}

#[test]
fn a_check_finds_what_is_wrong() {
    let (_office, _, agent) = office(&[screen(), button()[0].clone()]);
    let check = |layers: Json| agent.told("check", json!({"file": HOME, "layers": layers}));
    assert_eq!(
        check(json!([])),
        "Nothing looks wrong in 2 layers. A picture still shows more than this can see."
    );
    agent.told("edit", json!({"file": HOME, "check": false, "code": "
        update('Heading', {fill: '#FAFAFA'}); update('Card', {clip: true, h: 40}); setVariables({odd: 1});
        insert('Home', {type: 'rect', name: 'Flat', w: 0, h: 5, fill: '#000000'})"}));
    let said = check(json!([]));
    assert!(said.contains("Probably wrong ("), "{said}");
    assert!(said.contains("\nMaybe ("), "{said}");
    assert!(
        said.contains("nothing follows the variable `$odd`"),
        "{said}"
    );
    // A layer inside a screen only hears about itself.
    let card = check(json!(["Card"]));
    assert!(
        card.contains("\"Card\" (`card0001`)") && !card.contains("Heading"),
        "{card}"
    );
    assert!(!card.contains("$odd"), "{card}");
    let rent = check(json!(["Fibre"]));
    assert!(!rent.contains("Heading"), "{rent}");
}

#[test]
fn what_nothing_uses_is_told_in_one_line() {
    let (_office, _, agent) = office(&[screen()]);
    let check = || agent.told("check", json!({"file": HOME}));
    agent.run("setVariables({one: 1, two: 2, three: 3})");
    let said = check();
    assert!(
        said.contains("Maybe (3):\n- nothing follows the variable `$one`\n"),
        "{said}"
    );
    agent.run("setVariables({four: 4})");
    let said = check();
    assert!(
        said.contains("Maybe (1):\n- nothing follows these 4: `$one`, `$two`, `$three`, `$four`"),
        "{said}"
    );
    agent.run("writeAsset('dots.js', 'zoba')");
    let said = check();
    assert!(
        said.contains("Maybe (2):") && said.contains("\n- nothing shows `dots-"),
        "{said}"
    );
}

#[test]
fn a_check_looks_at_every_theme() {
    let (_office, _, agent) = office(&[]);
    agent.run(
        "setAxes({mode: ['light', 'dark'], density: ['cosy', 'loose']});
         setVariables({ink: {light: '#111111', dark: '#FFFFFF'}, paper: '#FFFFFF'});
         insert({type: 'frame', name: 'Home', w: 200, h: 90, fill: '$paper', layout: 'column', padding: 20, children: [
           {type: 'text', name: 'Hello', text: 'Hello', fill: '$ink'}]})",
    );
    let check = |theme: Json| agent.told("check", json!({"file": HOME, "theme": theme}));
    let said = check(json!(null));
    assert!(
        said.contains("Only in mode dark (1):\n- \"Hello\""),
        "{said}"
    );
    assert!(said.contains("#FFFFFF on #FFFFFF"), "{said}");
    // It can be asked about one theme too.
    let dark = check(json!({"mode": "dark"}));
    assert!(dark.contains("Probably wrong (1):\n- \"Hello\""), "{dark}");
    let light = check(json!("light"));
    assert!(light.starts_with("Nothing looks wrong"), "{light}");
    let why = agent.refused("check", json!({"file": HOME, "theme": "blue"}));
    assert!(why.contains("blue"), "{why}");
    agent.run("setVariables({paper: {light: '#FFFFFF', dark: '#111111'}})");
    let said = check(json!(null));
    assert!(
        said.starts_with("Nothing looks wrong in 1 layer, also in mode dark."),
        "{said}"
    );
    agent.told("edit", json!({"file": HOME, "check": false, "code": "
        for (let i = 0; i < 20; i++) {
          setVariables({['dim' + i]: {light: '#111111', dark: '#2222' + (i + 34).toString(16)}});
          insert({type: 'frame', name: `S${i}`, w: 200, h: 60, fill: '$paper', layout: 'column', padding: 20,
            children: [{type: 'text', text: 'Hello ' + i, fill: '$dim' + i}]});
        }"}));
    let said = check(json!(null));
    assert!(
        said.contains("… and 5 more. Give `theme` to see them all"),
        "{said}"
    );
}

#[test]
fn a_check_does_not_go_on_forever() {
    let (_office, _, agent) = office(&[]);
    agent.told("edit", json!({"file": HOME, "check": false, "code": "
        for (let i = 0; i < 50; i++) insert({type: 'frame', name: `S${i}`, x: i * 300, y: 0, w: 200, h: 60, fill: '#FFFFFF', children: [
          {type: 'text', name: `T${i}`, x: 10, y: 10, text: 'Hi', fill: '#FFFF' + (i + 160).toString(16)}]})"}));
    let said = agent.told("check", json!({"file": HOME}));
    assert!(
        said.contains("… and 10 more. Give `layers` to see those of some screens"),
        "{said}"
    );
}

#[test]
fn assets_can_be_kept_without_a_snippet() {
    let (office, design, agent) = office(&[screen()]);
    let ask = |more: Json| {
        let mut args = json!({"file": HOME});
        args.as_object_mut()
            .unwrap()
            .extend(zoba_doc::testing::map(&more));
        let reply = agent.ask("asset", args);
        reply.words()
    };
    assert_eq!(
        ask(json!({})),
        "The design has no scripts, shaders or pictures"
    );
    let said = ask(json!({"name": "dots.js", "text": "return []"}));
    let id = said.split('.').next().unwrap().to_owned();
    assert_eq!(said, format!("{id}. It is kept once a layer uses it"));
    assert_eq!(
        ask(json!({})),
        format!("In the design:\n- {id}: text/javascript, 9 bytes, not used, so it won't be saved")
    );
    agent.run(&format!(
        "insert({{type: 'script', name: 'Dots', asset: '{id}', w: 9, h: 9}})"
    ));
    assert_eq!(ask(json!({"id": id})), "return []");
    let said = ask(json!({"id": id, "changes": [{"find": "[]", "replace": "[1]"}]}));
    assert!(
        said.starts_with("It is dots-") && said.ends_with(" now, in 1 layer"),
        "{said}"
    );
    let new = said["It is ".len()..].split(' ').next().unwrap().to_owned();
    assert_eq!(
        ask(json!({"id": new, "text": "return [1]"})),
        format!("{new} is that already")
    );
    assert!(ask(json!({"id": new, "text": "return [2]"})).ends_with(" now, in 1 layer"));
    let label = design.history(None, 1).remove(0).note.unwrap().what;
    assert_eq!(&*label, "Changed dots");
    agent.told(
        "export",
        json!({"file": HOME, "layers": "Home", "to": "home.png", "scale": 1}),
    );
    let said = ask(json!({"from": "home.png"}));
    assert!(
        said.starts_with("home-") && said.contains(", 300×400. It is kept once"),
        "{said}"
    );
    let why = |args: Json| {
        let reply = agent.ask("asset", {
            let mut all = json!({"file": HOME});
            all.as_object_mut()
                .unwrap()
                .extend(zoba_doc::testing::map(&args));
            all
        });
        assert!(reply.is_error, "{args}");
        reply.words()
    };
    assert_eq!(
        why(json!({"action": "write", "name": "a.js"})),
        "`text` is missing: what to keep"
    );
    assert_eq!(
        why(json!({"text": "return []"})),
        "`name` is missing: what to call it, such as dots.js"
    );
    assert_eq!(
        why(json!({"action": "edit"})),
        "`id` is missing: the asset's ID"
    );
    assert_eq!(
        why(json!({"action": "add"})),
        "`from` is missing: a picture on disk"
    );
    assert_eq!(
        why(json!({"id": "gone"})),
        "there is no asset `gone`. `asset` alone lists them"
    );
    assert_eq!(
        why(json!({"action": "burn"})),
        "`action` is list, read, write, edit or add, not `burn`"
    );
    drop(office);
}

#[test]
fn comments_are_answered() {
    let (_office, design, agent) = office(&[screen(), button()[0].clone(), button()[1].clone()]);
    let ask = |more: Json| {
        let mut args = json!({"file": HOME});
        args.as_object_mut()
            .unwrap()
            .extend(zoba_doc::testing::map(&more));
        agent.ask("comments", args).words()
    };
    assert_eq!(ask(json!({})), "No comments are open");
    assert_eq!(ask(json!({"resolved": true})), "There are no comments");
    // One that the user left.
    let by_user = |at: &str| {
        let first = zoba_file::Reply {
            by: "You".into(),
            agent: false,
            at: at.into(),
            text: "Make it bigger".into(),
        };
        let mut id = None;
        super::comments::change(&agent, &design, "Commented", |draft| {
            let new = zoba_doc::NewComment {
                on: "rent0001".parse().unwrap(),
                x: 3.0,
                y: 4.0,
                first: first.clone(),
            };
            id = Some(draft.add_comment(new)?);
            Ok(())
        })
        .unwrap();
        id.unwrap().to_string()
    };
    let id = by_user("2026-12-24T09:30:00Z");
    let said = ask(json!({}));
    assert!(
        said.starts_with(&format!(
            "{id} on text \"Rent\" (rent0001), 3 right and 4 down:\n  The user (24 Dec "
        )),
        "{said}"
    );
    assert!(said.ends_with("): Make it bigger"), "{said}");
    assert_eq!(
        ask(json!({"action": "reply", "comment": id, "text": "How big?"})),
        "Answered. 1 comment still open"
    );
    assert_eq!(
        ask(json!({"action": "resolve", "comment": id, "text": "It is 20 now"})),
        "Resolved. 0 comments still open"
    );
    assert_eq!(ask(json!({})), "No comments are open");
    let all = ask(json!({"resolved": true}));
    assert!(
        all.contains(", resolved:") && all.contains("Claude (") && all.contains("): It is 20 now"),
        "{all}"
    );
    assert_eq!(
        ask(json!({"action": "reopen", "comment": id})),
        "It is open again. 1 comment still open"
    );
    // Somebody else's words stay as they are.
    let other =
        "somebody else wrote that comment, so it isn't yours to change. Use `reply` or `resolve`";
    assert_eq!(
        ask(json!({"action": "edit", "comment": id, "text": "x"})),
        other
    );
    assert_eq!(ask(json!({"action": "remove", "comment": id})), other);
    let said = ask(json!({"action": "add", "layer": "use00001/label001", "text": "Mine"}));
    assert!(
        said.starts_with("Commented on use of \"Button\" \"Pay rent\" (use00001) (")
            || said.contains("use00001"),
        "{said}"
    );
    let own = design
        .now()
        .doc
        .comments()
        .find(|comment| &*comment.first.text == "Mine")
        .unwrap()
        .id
        .to_string();
    assert_eq!(
        ask(json!({"action": "edit", "comment": own, "text": "Mine, better"})),
        "Changed. 2 comments still open"
    );
    assert_eq!(
        ask(json!({"action": "remove", "comment": own})),
        "Removed. 1 comment still open"
    );
    assert_eq!(
        ask(json!({"action": "resolve", "comment": id})),
        "Resolved. 0 comments still open"
    );
    assert_eq!(
        ask(json!({"action": "add", "text": "x"})),
        "`layer` is missing: the layer or page to comment on"
    );
    assert_eq!(
        ask(json!({"action": "add", "layer": "Rent", "text": " "})),
        "`text` is missing: what to write"
    );
    assert_eq!(
        ask(json!({"action": "reply", "comment": "zz", "text": "x"})),
        "`zz` isn't a comment's ID"
    );
    assert_eq!(
        ask(json!({"action": "reply", "comment": "rent0001", "text": "x"})),
        "there is no comment rent0001"
    );
    assert!(ask(json!({"action": "burn"})).starts_with("`action` is list, add, reply"));
    // What another program wrote as a time is shown as it is.
    by_user("yesterday");
    assert!(ask(json!({})).contains("The user (yesterday): "));
}

#[test]
fn history_can_be_gone_through() {
    let (office, design, agent) = office(&[screen()]);
    let text = || {
        let doc = design.now().doc;
        doc.layer("rent0001".parse().unwrap()).unwrap().to_json()["text"].clone()
    };
    let ask = |more: Json| {
        let mut args = json!({"file": HOME});
        args.as_object_mut()
            .unwrap()
            .extend(zoba_doc::testing::map(&more));
        agent.ask("history", args).words()
    };
    let start = design.now().revision;
    assert_eq!(
        ask(json!({"action": "undo"})),
        "There is nothing to take back"
    );
    for word in ["One", "Two", "Three"] {
        agent.told("edit", json!({"file": HOME, "code": format!("update('Rent', {{text: '{word}'}})"), "what": word}));
    }
    assert_eq!(
        ask(json!({"action": "undo", "steps": 2})),
        format!(
            "Took back: Three. This is version {}\nTook back: Two. This is version {}",
            start + 4,
            start + 5
        )
    );
    assert_eq!(text(), "One");
    assert!(ask(json!({"action": "redo"})).starts_with("Made again: Two. This is version "));
    assert_eq!(text(), "Two");
    assert!(ask(json!({"action": "name", "name": "Good"})).ends_with(" is called \"Good\" now"));
    assert!(ask(json!({"action": "name"})).starts_with("`name` is missing"));
    let said = ask(json!({"count": 3}));
    assert!(said.starts_with("With names:\n- "), "{said}");
    assert!(said.contains("\"Good\", 15 Jan "), "{said}");
    assert!(said.contains("\nLatest first:\n- "), "{said}");
    let line = "Claude: Brought back “Two”, called \"Good\"";
    assert!(said.contains(line), "{said}");
    assert!(said.contains("` lists the ones before"), "{said}");
    let rest = ask(json!({"before": start + 2}));
    assert!(!rest.contains("Good"), "{rest}");
    let said = ask(json!({"action": "restore", "version": start}));
    assert!(
        said.starts_with(&format!(
            "The design is as it was at version {start}. This is version "
        )),
        "{said}"
    );
    assert_eq!(text(), "Rent");
    assert_eq!(
        ask(json!({"action": "restore", "version": start})),
        format!("The design is as it was at version {start} already")
    );
    assert!(ask(json!({"action": "restore"})).starts_with("`version` is missing."));
    assert!(ask(json!({"action": "restore", "version": 999})).contains("999"));
    assert!(ask(json!({"action": "burn"})).starts_with("`action` is list, undo"));
    // One change can be taken back by itself, wherever it is.
    agent.run("update('Rent', {size: 40})");
    let size = design.now().revision;
    agent.run("update('Rent', {text: 'Water'})");
    assert_eq!(
        ask(json!({"action": "undo", "version": size})),
        format!("Took back “Changed \"Rent\"”. This is version {}", size + 2)
    );
    let doc = design.now().doc;
    let rent = doc.layer("rent0001".parse().unwrap()).unwrap().to_json();
    assert_eq!((&rent["text"], rent.get("size")), (&json!("Water"), None));
    let said = ask(json!({"action": "undo", "version": size}));
    assert!(said.starts_with("Nothing changed: there is "), "{said}");
    assert!(ask(json!({"action": "undo", "version": 999})).contains("999"));
    assert_eq!(
        ask(json!({"action": "name", "name": "Big", "version": size})),
        format!("Version {size} is called \"Big\" now")
    );
    assert!(ask(json!({"count": 9})).contains("called \"Big\""));
    ask(json!({"action": "undo", "steps": 3}));
    let list = ask(json!({}));
    assert!(list.contains("Claude: Brought back “Changed "), "{list}");
    // Somebody else's work is only undone when it is asked for.
    let codex = office.agent("Codex");
    codex.told(
        "edit",
        json!({"file": HOME, "code": "update('Fibre', {text: 'Gas'})", "what": "Gas"}),
    );
    assert!(ask(json!({"action": "undo"})).starts_with("Took back: Went back to version "));
    assert_eq!(
        ask(json!({"action": "undo", "whose": "codex"}))
            .split('.')
            .next(),
        Some("Took back: Gas")
    );
    let why = ask(json!({"action": "undo", "whose": "Gemini"}));
    assert!(
        why.starts_with("nobody called \"Gemini\" changed it lately. These did: "),
        "{why}"
    );
    assert_eq!(
        ask(json!({"action": "undo", "whose": "Claude", "steps": 1}))
            .split(':')
            .next(),
        Some("Took back")
    );
}

#[test]
fn undo_keeps_what_others_changed_since() {
    let (office, design, agent) = office(&[screen()]);
    agent.run("update('Rent', {text: 'Mine', size: 30})");
    office.agent("Codex").told("files", json!({"file": HOME}));
    office
        .agent("Codex")
        .run("update('Rent', {text: 'Theirs'})");
    let said = agent.told("history", json!({"file": HOME, "action": "undo"}));
    assert!(
        said.contains("\nThis stayed, because it was changed since:\n- "),
        "{said}"
    );
    let doc = design.now().doc;
    let rent = doc.layer("rent0001".parse().unwrap()).unwrap().to_json();
    assert_eq!(rent["text"], "Theirs");
    assert!(rent.get("size").is_none());
}

#[test]
fn a_new_design_has_no_history_yet() {
    let office = Office::new();
    let agent = office.agent("Claude");
    agent.told("files", json!({"action": "new", "file": "a.zob"}));
    let said = agent.told("history", json!({"file": "a.zob"}));
    assert!(!said.is_empty());
    assert!(!said.contains("lists the ones before"), "{said}");
}

#[test]
fn a_pen_file_is_brought_in() {
    let office = Office::new();
    let agent = office.agent("Claude");
    let kit = json!({"version": "2.28", "children": [
        {"type": "frame", "id": "button", "name": "Button", "reusable": true, "width": 100, "height": 40}]});
    let app = json!({"version": "2.28", "imports": {"kit": "kit.pen"}, "children": [
        {"type": "ref", "id": "pay", "ref": "kit:button"},
        {"type": "frame", "id": "home", "name": "Home", "width": 100, "height": 100, "effect": {"type": "sparkle"}}]});
    fs::write(office.at("kit.pen"), kit.to_string()).unwrap();
    fs::write(office.at("app.pen"), app.to_string()).unwrap();
    let said = plain(&office, &agent.told("import", json!({"from": "app.pen"})));
    assert!(
        said.starts_with("Made /project/app.zob.\nIts libraries:\n- /project/kit.zob"),
        "{said}"
    );
    assert!(
        said.contains("\"app\" in /project/app.zob, 2 layers"),
        "{said}"
    );
    let said = plain(
        &office,
        &agent.told("import", json!({"from": "app.pen", "to": "again.zob"})),
    );
    assert!(
        said.contains(
            "These libraries were there already, and stay as they are:\n- /project/kit.zob"
        ),
        "{said}"
    );
    let why = agent.refused("import", json!({"from": "app.zob"}));
    assert!(
        why.contains("app.zob is a design of Zoba's already"),
        "{why}"
    );
    let why = agent.refused("import", json!({"from": ["app.pen", "kit.pen"]}));
    assert!(why.ends_with("bring in one at a time"), "{why}");
    assert!(
        agent
            .refused("import", json!({}))
            .starts_with("`from` is missing")
    );
    assert!(
        agent
            .refused("import", json!({"from": "gone.pen"}))
            .contains("gone.pen can't be read: ")
    );
}

#[test]
fn svgs_and_pictures_are_brought_in() {
    let (office, design, agent) = office(&[screen()]);
    let svg =
        "<svg width='24' height='12'><rect width='24' height='12' rx='3' fill='#1E4B3C'/></svg>";
    fs::write(office.at("wave-logo.svg"), svg).unwrap();
    fs::write(office.at("bread.png"), png(60, 30)).unwrap();
    let wide =
        json!({"from": ["wave-logo.svg", "bread.png"], "file": HOME, "into": "Card", "w": 48});
    let said = plain(&office, &agent.told("import", wide));
    assert!(said.starts_with("In /project/home.zob:\nMade "), "{said}");
    let doc = design.now().doc;
    let size = |name: &str| {
        let layer = doc.layers().find(|layer| layer.name() == name).unwrap();
        (
            layer.to_json()["type"].clone(),
            layer.to_json()["w"].clone(),
            layer.to_json()["h"].clone(),
        )
    };
    assert_eq!(size("Wave logo"), (json!("frame"), json!(48), json!(24)));
    assert_eq!(size("Bread"), (json!("rect"), json!(48), json!(24)));
    let last = design.history(None, 1).remove(0);
    assert_eq!(
        &*last.note.unwrap().what,
        "Imported wave-logo.svg and 1 more"
    );
    // Without a design, there is a new one next to the file.
    let said = plain(
        &office,
        &agent.told("import", json!({"from": "wave-logo.svg", "as": "picture"})),
    );
    assert!(said.starts_with("In /project/wave-logo.zob:"), "{said}");
    let made = agent.told("read", json!({"file": "wave-logo.zob"}));
    assert!(made.contains("rect \"Wave logo\""), "{made}");
    for (args, why) in [
        (json!({"from": "wave-logo.svg"}), "wave-logo.zob"),
        (
            json!({"from": "notes.txt"}),
            "notes.txt isn't a .pen file, HTML, an SVG or a picture",
        ),
        (
            json!({"from": "bread.png", "file": HOME, "to": "b.zob"}),
            "use `file` to put it into a design",
        ),
        (
            json!({"from": "bread.png", "file": HOME, "as": "shapes"}),
            "`as` is layers or picture, not `shapes`",
        ),
        (
            json!({"from": "bread.png", "file": HOME, "into": "Nowhere"}),
            "Nowhere",
        ),
    ] {
        let said = agent.refused("import", args.clone());
        assert!(said.contains(why), "{args}: {said}");
    }
}

#[test]
fn html_is_brought_in() {
    let (office, design, agent) = office(&[screen()]);
    let page = "<!doctype html><title>Bills</title><body style='margin:0;font:16px Arial'>\
                <h1>Bills</h1><p>Rent</p>";
    fs::write(office.at("bills.html"), page).unwrap();
    let args = json!({"from": "bills.html", "file": HOME, "device": "phone", "name": "On a phone"});
    let said = plain(&office, &agent.told("import", args));
    assert!(said.starts_with("In /project/home.zob:\nMade "), "{said}");
    // It isn't made for phones, and somebody should know.
    assert!(
        said.contains("What came out different:\n- It isn't made for phones"),
        "{said}"
    );
    let last = design.history(None, 1).remove(0);
    assert_eq!(&*last.note.unwrap().what, "Imported bills.html");
    // What an agent writes needs no file.
    let piece = "<div style='padding:20px;background:#17231F;color:#FFF;font:16px Arial'>Gas</div>";
    let args = json!({"html": piece, "file": HOME, "into": "Card", "name": "Gas"});
    let said = agent.told("import", args);
    assert!(said.contains("frame \"Gas\""), "{said}");
    let last = design.history(None, 1).remove(0);
    assert_eq!(&*last.note.unwrap().what, "Imported HTML");
    let site = zoba_web::Site::new(&[("/shop/bread.html", page), ("/", page)]);
    site.put("/bread.png", "image/png", &png(60, 30));
    let made = |from: String| {
        let said = plain(&office, &agent.told("import", json!({"from": from})));
        let (_, path) = said.split_once("/project/").unwrap();
        path.split(":\n").next().unwrap().to_owned()
    };
    let port = site.at("").rsplit(':').next().unwrap().to_owned();
    assert_eq!(
        made(site.at("/shop/bread.html?a=1.b#c")),
        format!("127.0.0.1:{port} shop bread.html.zob")
    );
    assert_eq!(made(site.at("/")), format!("127.0.0.1:{port}.zob"));
    for (args, why) in [
        (
            json!({"from": "gone.html"}),
            "gone.html can't be opened: there is no such file",
        ),
        (
            json!({"html": "<p></p>", "file": HOME}),
            "The HTML shows nothing",
        ),
        (
            json!({"html": "<p>a", "device": "watch", "file": HOME}),
            "`device` is one of",
        ),
    ] {
        let said = agent.refused("import", args.clone());
        assert!(said.contains(why), "{args}: {said}");
    }
}

#[test]
fn layers_and_versions_are_read_from_arguments() {
    let (_office, design, _) = office(&[screen()]);
    let doc = design.now().doc;
    let args = |json: Json| Args::new(json.as_object().cloned().unwrap_or_else(JsonMap::new));
    assert_eq!(
        layers(&doc, &mut args(json!({"nodeIds": ["Card"]}))),
        Ok(vec![path("card0001")])
    );
    assert_eq!(layers(&doc, &mut args(json!({}))), Ok(Vec::new()));
    assert_eq!(
        tops(
            &doc,
            &[path("rent0001"), path("card0001"), path("page0001")]
        ),
        ["screen01".parse().unwrap()]
    );
    assert_eq!(page_in_sight(&design, &doc), "page0001".parse().unwrap());
    assert_eq!(
        (count(1, "layer"), count(0, "layer"), count(2, "layer")),
        ("1 layer".into(), "0 layers".into(), "2 layers".into())
    );
    assert!(!when(0).is_empty());
    assert_eq!(when(i64::MAX), "");
}
