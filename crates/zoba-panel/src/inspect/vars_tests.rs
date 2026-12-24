//
//  Zoba
//  vars_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use proptest::prelude::*;
use zoba_doc::testing::map;

use super::*;
use crate::{
    inspect::{Did, Swatch},
    testing::{Table, line},
};

const KINDS: [&str; 4] = ["ink", "gap", "font", "round"];

/// A design in light and dark, with a variable of each type.
fn table() -> Table {
    let mut table = Table::new(&[
        json!({"id": "card0001", "type": "frame", "fill": "$ink", "gap": "$gap", "children": [
            {"id": "text0001", "type": "text", "text": {"var": "font"}, "fill": "$soft"}]}),
        json!({"id": "card0002", "type": "rect", "fill": "$ink"}),
    ]);
    table.edit(|draft| {
        draft.set_axes(&map(&json!({"mode": ["light", "dark"]})))?;
        draft.set_vars(&map(&json!({
            "ink": {"light": "#111111", "dark": "#EEEEEE", "about": "All text"},
            "soft": "$ink",
            "paper": "#FFFFFF",
            "gap": 8,
            "font": "Inter",
            "round": true,
        })))
    });
    table
}

fn var(table: &Table, name: &str) -> Json {
    Json::Object(table.doc.var(name).unwrap().to_json())
}

fn all_lines(table: &mut Table) -> Vec<String> {
    let panel = table.panel();
    let own = panel.section("variables").unwrap();
    own.cells.iter().map(line).collect()
}

#[test]
fn every_type_is_a_line() {
    let mut table = table();
    assert_eq!(
        all_lines(&mut table),
        [
            "ink #111111",
            "soft $ink (#111111)",
            "paper #FFFFFF",
            "gap 8",
            "font Inter",
            "round [x]",
        ]
    );
    let ink = table.cell("var.ink");
    assert_eq!(ink.note.as_deref(), Some("All text"));
    let field = ink.field().unwrap();
    assert!(field.swatch.as_ref().is_some_and(|own| own.0.len() == 1));
    assert!(table.typed("var.gap", "+4"));
    assert_eq!(var(&table, "gap")["value"], 12);
    assert!(table.answer("var.gap", &Did::By(-2.0)));
    assert_eq!(var(&table, "gap")["value"], 10);
    assert!(!table.typed("var.gap", "wide"));
    assert!(!table.typed("var.gap", ""));
    assert!(table.typed("var.font", "Fraunces"));
    assert_eq!(var(&table, "font")["value"], "Fraunces");
    assert!(table.typed("var.font", ""));
    assert_eq!(var(&table, "font")["value"], "");
    assert!(table.answer("var.round", &Did::Switched(false)));
    assert_eq!(var(&table, "round")["value"], false);
    assert_eq!(table.said("var.round"), "round [ ]");
    assert!(table.typed("var.round", "On"));
    assert!(!table.typed("var.round", "perhaps"));
    assert_eq!(var(&table, "round")["value"], true);
    // What is off goes on being a switch, and what follows one is words.
    table.edit(|draft| draft.set_vars(&map(&json!({"sharp": "$round"}))));
    assert_eq!(table.said("var.sharp"), "sharp $round (On)");
    assert_eq!(
        table.made,
        [
            "Changed the variable gap",
            "Changed the variable gap",
            "Changed the variable font",
            "Changed the variable font",
            "Changed the variable round",
            "Changed the variable round",
        ]
    );
}

#[test]
fn a_variable_follows_only_what_does_not_follow_it() {
    let mut table = table();
    assert_eq!(table.follows("var.ink"), ["paper"]);
    assert_eq!(table.follows("var.paper"), ["ink", "soft"]);
    assert!(!table.typed("var.ink", "$soft"));
    assert!(table.typed("var.paper", "$soft"));
    assert_eq!(table.said("var.paper"), "paper $soft (#111111)");
    assert!(table.answer("var.paper", &Did::Unfollow));
    assert_eq!(var(&table, "paper")["value"], "#111111");
    // Words with a sign in front are only words when nothing is called that.
    let price = json!({"price": {"type": "text", "value": "$4"}});
    table.edit(|draft| draft.set_vars(&map(&price)));
    assert_eq!(table.said("var.price"), "price $4");
    assert!(table.typed("var.price", "$font"));
    assert_eq!(var(&table, "price")["value"], json!({"var": "font"}));
    assert!(table.typed("var.price", "$5"));
    assert_eq!(var(&table, "price")["value"], "$5");
}

#[test]
fn what_is_changed_in_the_dark_is_for_the_dark() {
    let mut table = table();
    table.see_in(&[("mode", "dark")]);
    assert_eq!(table.said("var.ink"), "ink #EEEEEE");
    // It has nothing of its own for the dark yet.
    assert_eq!(table.said("var.paper"), "paper ~ (#FFFFFF)");
    assert!(table.typed("var.paper", "#0B0F0D"));
    assert_eq!(var(&table, "paper")["value"], "#FFFFFF");
    assert_eq!(
        var(&table, "paper")["when"],
        json!([{"mode": "dark", "value": "#0B0F0D"}])
    );
    assert_eq!(table.made, ["Changed the variable paper for dark"]);
    assert_eq!(table.said("var.paper"), "paper #0B0F0D");
    // Numbers are the same in the dark, as long as none is something else.
    assert!(table.typed("var.gap", "12"));
    assert_eq!(var(&table, "gap")["value"], 12);
    let vars = json!({"line": {"light": 1, "dark": 2}});
    table.edit(|draft| draft.set_vars(&map(&vars)));
    assert!(table.typed("var.gap", "16"));
    assert_eq!(var(&table, "gap")["value"], 12);
    assert_eq!(
        var(&table, "gap")["when"],
        json!([{"mode": "dark", "value": 16}])
    );
    // Nothing goes back to what it is in the light.
    assert!(table.typed("var.gap", ""));
    assert_eq!(var(&table, "gap").get("when"), None);
}

#[test]
fn a_variable_has_a_name_and_goes() {
    let mut table = table();
    let links = table.cell("var.ink").links();
    assert!(links.can_rename && links.can_describe && links.can_find && !links.can_name);
    assert!(!table.cell("var.paper").links().can_find);
    assert!(table.answer("var.ink", &Did::Found));
    let picked: Vec<String> = table
        .hand
        .picked()
        .iter()
        .map(ToString::to_string)
        .collect();
    assert_eq!(picked, ["card0001", "card0002"]);
    table.pick(&[]);
    assert!(table.answer("var.ink", &Did::Renamed(" $text ".into())));
    assert_eq!(var(&table, "soft")["value"], "$text");
    assert_eq!(table.keys("card0002")["fill"], "$text");
    assert!(!table.answer("var.text", &Did::Renamed("text".into())));
    assert!(!table.answer("var.text", &Did::Renamed("  ".into())));
    assert!(table.answer("var.text", &Did::Renamed("gap".into())));
    assert_eq!(table.refused.len(), 1);
    assert!(table.answer("var.text", &Did::Described("Titles".into())));
    assert_eq!(table.cell("var.text").note.as_deref(), Some("Titles"));
    assert!(table.answer("var.text", &Did::Described(" ".into())));
    assert_eq!(table.cell("var.text").note, None);
    assert!(table.answer("var.gap", &Did::Moved(1)));
    assert!(all_lines(&mut table)[2].starts_with("gap"));
    assert!(!table.answer("var.text", &Did::Moved(1)));
    assert!(!table.answer("var.round", &Did::Moved(-1)));
    assert!(table.answer("var.text", &Did::Removed));
    assert_eq!(table.keys("card0002")["fill"], "#111111");
    assert_eq!(table.made.last().unwrap(), "Removed the variable text");
}

#[test]
fn variables_are_added() {
    let mut table = Table::new(&[]);
    for title in ["Colour", "Colour", "Number", "Words", "Switch"] {
        table.add("variables", title);
    }
    assert_eq!(
        all_lines(&mut table),
        [
            "colour #8A8F98",
            "colour-2 #8A8F98",
            "number 8",
            "words Words",
            "switch [x]",
        ]
    );
    // Its name is typed next.
    let panel = table.panel();
    let adds = &panel.section("variables").unwrap().adds;
    assert_eq!(adds[0].then.as_deref(), Some("var.colour-3:name"));
}

/// The table, a line for each variable.
fn rows(table: &Table, words: &str) -> Vec<String> {
    let panel = Panel::of_variables(&table.hand, words);
    let own = &panel.sections[0];
    let Form::Table(titles) = &own.form else {
        panic!("a table");
    };
    let rows = own.cells.chunks(titles.len()).map(|row| {
        let values = row[1..].iter().map(line);
        let name = std::iter::once(row[0].label.to_string());
        name.chain(values).collect::<Vec<_>>().join(" | ")
    });
    std::iter::once(titles.join(" | ")).chain(rows).collect()
}

fn answer(table: &mut Table, id: &str, did: &Did) {
    let panel = Panel::of_variables(&table.hand, "");
    let cell = panel.cell(id).unwrap_or_else(|| panic!("no {id}"));
    cell.write(did).unwrap().make(&mut table.hand);
    table.take_in();
}

#[test]
fn the_table_has_a_column_for_each_theme() {
    let mut table = table();
    assert_eq!(
        rows(&table, ""),
        [
            " | light | dark",
            "ink | #111111 | #EEEEEE",
            "soft | $ink (#111111) | ~ (#EEEEEE)",
            "paper | #FFFFFF | ~ (#FFFFFF)",
            "gap | 8 | ~ (8)",
            "font | Inter | ~ (Inter)",
            "round | [x] | ~[x]",
        ]
    );
    let typed = |words: &str| Did::Typed(words.to_owned());
    answer(&mut table, "var.gap@dark", &typed("12"));
    answer(&mut table, "var.gap@light", &typed("10"));
    answer(&mut table, "var.round@dark", &Did::Switched(false));
    answer(&mut table, "var.paper", &Did::Renamed("sheet".into()));
    let now = rows(&table, "");
    assert_eq!(now[3], "sheet | #FFFFFF | ~ (#FFFFFF)");
    assert_eq!(now[4], "gap | 10 | 12");
    assert_eq!(now[6], "round | [x] | [ ]");
    // What it is in the dark can be the same as in the light again.
    let panel = Panel::of_variables(&table.hand, "");
    let same = |id: &str| panel.cell(id).unwrap().links().same_as;
    assert_eq!(same("var.gap@dark").as_deref(), Some("light"));
    assert_eq!(same("var.gap@light"), None);
    assert_eq!(same("var.sheet@dark"), None);
    answer(&mut table, "var.gap@dark", &Did::Reset);
    assert_eq!(rows(&table, "")[4], "gap | 10 | ~ (10)");
    // The names have nothing to type or to follow.
    let name = panel.cell("var.gap").unwrap();
    assert!(!name.can_follow() && name.dab().is_none() && name.can_go);
    assert!(name.field().is_some_and(|field| field.is_off));
    // The themes are under it.
    let themes = &panel.sections[1];
    assert_eq!((&*themes.title, themes.cells.len()), ("Themes", 1));
    assert!(panel.cell("var.ink@dark").unwrap().dab().is_some());
}

#[test]
fn the_table_finds_variables() {
    let table = table();
    let found = |words: &str| {
        let rows = rows(&table, words);
        let names = rows[1..].iter().filter_map(|row| row.split(" | ").next());
        names.map(ToOwned::to_owned).collect::<Vec<_>>()
    };
    assert_eq!(found("pap"), ["paper"]);
    assert_eq!(found("inter"), ["font"]);
    assert_eq!(found("all text"), ["ink"]);
    assert_eq!(found("nothing"), [""; 0]);
}

#[test]
fn themes_that_count_together_are_a_column() {
    let mut table = table();
    table.edit(|draft| {
        draft.set_axes(&map(&json!({"size": ["md", "lg", "xl", "gone"]})))?;
        let when = json!([{"size": "lg", "mode": "dark", "value": 20}, {"size": "md", "value": 9},
            {"size": "gone", "value": 7}, {"size": "gone", "mode": "dark", "value": 3}]);
        draft.set_vars(&map(&json!({"gap": {"value": 8, "when": when}})))?;
        // What is said for a theme that has gone isn't shown any more.
        draft.set_axes(&map(&json!({"size": ["md", "lg", "xl"]})))
    });
    let titles = rows(&table, "gap");
    assert_eq!(
        titles,
        [
            " | light, md | dark | lg | xl | dark, lg",
            // What is said for the first by its name is what counts there.
            "gap | 9 | ~ (9) | ~ (8) | ~ (8) | 20",
        ]
    );
    let typed = Did::Typed("10".to_owned());
    answer(&mut table, "var.gap@light, md", &typed);
    assert_eq!(
        var(&table, "gap")["when"][1],
        json!({"size": "md", "value": 10})
    );
    assert_eq!(var(&table, "gap")["value"], 8);
    // Without any theme there is one column.
    let mut plain = Table::new(&[]);
    plain.add("variables", "Number");
    assert_eq!(rows(&plain, ""), [" | Value", "number | 8"]);
}

#[test]
fn a_change_in_two_themes_at_once_is_for_the_one_that_matters() {
    let mut table = table();
    table.edit(|draft| {
        draft.set_axes(&map(&json!({"size": ["md", "lg"]})))?;
        draft.set_vars(&map(&json!({"line": {"md": 1, "lg": 2}})))
    });
    table.see_in(&[("mode", "dark"), ("size", "lg")]);
    assert!(table.typed("var.paper", "#000000"));
    assert!(table.typed("var.gap", "16"));
    assert_eq!(
        var(&table, "paper")["when"],
        json!([{"mode": "dark", "value": "#000000"}])
    );
    assert_eq!(
        var(&table, "gap")["when"],
        json!([{"size": "lg", "value": 16}])
    );
}

#[test]
fn a_variable_from_nowhere_says_so() {
    let mut table = table();
    let mut file = table.doc.to_file(|_| true);
    for var in &mut file.vars {
        if &*var.name == "soft" {
            let line = json!({"var": "soft", "type": "color", "value": "$gone"});
            *var = Var::from_json(&map(&line)).unwrap();
        }
    }
    table = Table::with(Document::from_file(file));
    assert_eq!(table.said("var.soft"), "soft $gone (not found)");
    let field = table.cell("var.soft").field().cloned().unwrap();
    assert_eq!(field.swatch, Some(Swatch::default()));
    assert!(!table.answer("var.soft", &Did::Unfollow));
    assert!(table.typed("var.soft", "#ABCDEF"));
    assert_eq!(table.said("var.soft"), "soft #ABCDEF");
}

proptest! {
    #![proptest_config(zoba_file::testing::config(96))]

    /// What somebody types is what they see then, whatever theme they look at
    /// the design in and whatever is said for others already.
    #[test]
    fn what_is_typed_is_what_is_seen(
        said in prop::collection::vec((0..3_usize, 0..3_usize, 0..2_usize, 1..99_u8), 0..6),
        seen in (0..2_usize, 0..2_usize),
        kind in 0..2_usize,
    ) {
        let mut table = table();
        table.edit(|draft| draft.set_axes(&map(&json!({"size": ["md", "lg"]}))));
        let (modes, sizes) = (["light", "dark"], ["md", "lg"]);
        let value = |kind: usize, value: u8| match kind {
            0 => json!(format!("#{value:02}{value:02}{value:02}")),
            _ => json!(value),
        };
        for (mode, size, kind, number) in said {
            let mut theme = Theme::default();
            if let Some(mode) = modes.get(mode) {
                theme.0.insert("mode".into(), (*mode).into());
            }
            if let Some(size) = sizes.get(size) {
                theme.0.insert("size".into(), (*size).into());
            }
            let value = value(kind, number);
            table.edit(|draft| draft.set_value(KINDS[kind], &theme, Some(&value)));
        }
        table.see_in(&[("mode", modes[seen.0]), ("size", sizes[seen.1])]);
        let name = KINDS[kind];
        let words = ["#ABCDEF", "123"][kind];
        let answered = table.typed(&format!("var.{name}"), words);
        prop_assert!(answered);
        prop_assert_eq!(table.said(&format!("var.{name}")), format!("{name} {words}"));
        prop_assert!(table.refused.is_empty());
    }
}
