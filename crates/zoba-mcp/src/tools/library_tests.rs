//
//  Zoba
//  library_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for what comes with Zoba, used the way agents use it: everything a
//! guide shows is done, and everything ready-made is drawn.

use serde_json::json;
use zoba_library::{Guide, Look, Ready, Sort};

use crate::{
    reply::MOST,
    testing::{Asks as _, HOME, office, pictures},
};

/// The pieces of code in a guide in one language.
fn code<'a>(text: &'a str, language: &str) -> Vec<&'a str> {
    let start = format!("```{language}\n");
    let blocks = text.split(&start).skip(1);
    blocks
        .map(|rest| rest.split("\n```").next().unwrap())
        .collect()
}

/// What Zoba found wrong, but for fonts, which nobody loads in tests, and what
/// comes of having others.
fn complaints(said: &str) -> Vec<&str> {
    let Some((_, wrong)) = said.split_once("looks wrong now:\n") else {
        return Vec::new();
    };
    let lines: Vec<&str> = wrong
        .lines()
        .take_while(|line| line.starts_with("- "))
        .collect();
    let is_font = |line: &str| line.contains("isn't on this Mac or among Google's");
    let named = |line: &str| line.split('`').nth(1).map(str::to_owned);
    let without: Vec<_> = lines
        .iter()
        .filter(|line| is_font(line))
        .map(|line| named(line))
        .collect();
    let left = lines.into_iter();
    left.filter(|line| !is_font(line) && !without.contains(&named(line)))
        .collect()
}

#[test]
fn everything_guides_show_works() {
    let mut count = 0;
    for guide in Guide::all() {
        // Later examples of a guide go on from earlier ones.
        let (_office, _design, agent) = office(&[]);
        for code in code(guide.text, "js") {
            let said = agent.told("edit", json!({"file": HOME, "code": code}));
            let wrong = complaints(&said);
            assert!(wrong.is_empty(), "{}: {wrong:#?}", guide.name);
            assert!(!said.contains("Take note"), "{}: {said}", guide.name);
            count += 1;
        }
    }
    assert!(count >= 20, "only {count}");
}

#[test]
fn everything_ready_made_draws_something() {
    for look in [None, Some("light"), Some("dark")] {
        let (_office, _design, agent) = office(&[]);
        if let Some(mode) = look {
            agent.run(&format!(
                "useStyle('ledger'); insert({{type: 'frame', name: 'All', w: 2400, h: 1600,
                    theme: {{mode: '{mode}'}}, fill: '$ground', clip: true}})"
            ));
        } else {
            agent.run("insert({type: 'frame', name: 'All', w: 2400, h: 1600, fill: '#D9E4DD'})");
        }
        let pieces = Ready::all().iter().enumerate().map(|(at, ready)| {
            let place = format!(
                "name: '{0}', x: {1}, y: {2}, w: 160, h: 160",
                ready.name,
                20 + at % 13 * 180,
                20 + at / 13 * 180
            );
            let asset = format!("asset: 'zoba:{}'", ready.name);
            // Each where it belongs: over a photograph, over what is behind it,
            // or on something that has a look of its own.
            let own = match ready.sort {
                Sort::Script => format!("type: 'script', {asset}"),
                Sort::Effect => format!(
                    "type: 'ellipse', fill: ['#C8562F'], effects: [{{effect: 'shader', {asset}}}]"
                ),
                Sort::Photo => format!(
                    "type: 'rect', fill: ['linear-gradient(35deg, #17231F, #F2A65A)', \
                     {{paint: 'shader', {asset}}}]"
                ),
                _ => format!("type: 'rect', radius: 24, fill: {{paint: 'shader', {asset}}}"),
            };
            format!("insert('All', {{{place}, {own}}});\n")
        });
        let said = agent.run(&pieces.collect::<String>());
        assert_eq!(complaints(&said), Vec::<&str>::new());
        let shot = json!({"file": HOME, "layers": ["All"], "scale": 0.5});
        let all = &pictures(&agent.ask("screenshot", shot))[0];
        for (at, ready) in Ready::all().iter().enumerate() {
            let (left, top) = (10 + at % 13 * 90, 10 + at / 13 * 90);
            let mut seen: Vec<String> = (0..80 * 80)
                .step_by(7)
                .map(|n| all.at(left + n % 80, top + n / 80))
                .collect();
            seen.sort();
            seen.dedup();
            assert!(
                seen.len() > 1,
                "{} is all one colour ({look:?})",
                ready.name
            );
        }
    }
}

/// A code for a phone with `zoba.design` in it, which macOS reads as that.
const CODE: [&str; 21] = [
    "#######.#.#...#######",
    "#.....#.#...#.#.....#",
    "#.###.#..#.##.#.###.#",
    "#.###.#.#.#.#.#.###.#",
    "#.###.#..###..#.###.#",
    "#.....#....##.#.....#",
    "#######.#.#.#.#######",
    "........#.###........",
    "#.##.###.####.#..#.##",
    "##..##..#..##...##..#",
    "#...#.###.##.#.#..###",
    "###.#....#.#...###.##",
    ".#.#.##..##.#.#.....#",
    "........#.##....##.#.",
    "#######.#..##..##.#..",
    "#.....#.#....#.#.####",
    "#.###.#.....#..#.##..",
    "#.###.#.##.........#.",
    "#.###.#.#.#.###..##..",
    "#.....#..#.####.##..#",
    "#######.#.######..#..",
];

/// How wide the bars of `ZOBA-417` are, and the gaps between them, with what
/// it starts and ends with and the letter that checks the others.
const BARS: &str = "2112143123111331211311231113231221322212311232213121312131132331112";

#[test]
fn codes_can_be_read_by_a_phone() {
    let (_office, _, agent) = office(&[]);
    agent.run(
        "insert({type: 'script', name: 'Code', asset: 'zoba:qr', w: 210, h: 210,
            inputs: {words: 'zoba.design', round: 0, margin: 0}});
         insert({type: 'script', name: 'Bars', asset: 'zoba:barcode', w: 246, h: 40,
            inputs: {words: 'ZOBA-417', shown: false}})",
    );
    let ask = |name: &str| {
        let shot = json!({"file": HOME, "layers": [name], "scale": 1, "background": "#FFFFFF"});
        pictures(&agent.ask("screenshot", shot)).remove(0)
    };
    let code = ask("Code");
    let is_dark = |x: usize, y: usize| code.at(x * 10 + 5, y * 10 + 5) == "#111111";
    for (y, row) in CODE.iter().enumerate() {
        let own: String = (0..CODE.len())
            .map(|x| if is_dark(x, y) { '#' } else { '.' })
            .collect();
        assert_eq!(own, *row, "row {y}");
    }
    let bars = ask("Bars");
    let row: Vec<bool> = (0..bars.w).map(|x| bars.at(x, 20) == "#111111").collect();
    let widths: String = row
        .chunk_by(|one, next| one == next)
        .map(|run| (run.len() / 2).to_string())
        .collect();
    assert_eq!(widths, BARS);
}

#[test]
fn a_brief_brings_what_is_needed_for_it() {
    let (_office, _, agent) = office(&[]);
    let brief = "A landing page for a bakery in Mbare that sells bread to shops";
    let said = agent.told("guide", json!({"brief": brief}));
    for name in ["start", "website", "drawing"] {
        let guide = Guide::named(name).unwrap();
        assert!(said.contains(guide.text), "{name}");
    }
    let (_, after) = said.split_once("\n# Looks that may fit\n").unwrap();
    assert!(after.contains("- kitchen: "), "{after}");
    // The rest is only named, without those that are there in full.
    let (_, others) = after.split_once("# Other guides").unwrap();
    assert!(others.contains("- charts: ") && !others.contains("- website: "));
    assert!(others.contains("worth reading too: "), "{others}");
    assert!(said.len() < MOST, "{}", said.len());
    // What says nothing about its looks gets none.
    let said = agent.told("guide", json!({"task": "xyzzy"}));
    assert!(said.contains("Nothing in the brief says what it should look like"));
    assert!(said.contains(Guide::named("start").unwrap().text));
}

#[test]
fn guides_are_there_by_name() {
    let (_office, _, agent) = office(&[]);
    let all = agent.told("guide", json!({}));
    for guide in Guide::all() {
        assert!(
            all.contains(&format!("- {}: {}", guide.name, guide.about)),
            "{}",
            guide.name
        );
        let own = agent.told("guide", json!({"topics": [guide.name]}));
        assert!(own.starts_with(&format!("# {}\n\n", guide.title)));
        assert!(
            own.contains(guide.text) && own.len() < MOST,
            "{}",
            own.len()
        );
    }
    // Several at once, in a list or in words, and by the names Pen has.
    let two = agent.told("guide", json!({"topics": "type, colour"}));
    let same = agent.told("guide", json!({"topic": ["type", "colour"]}));
    assert_eq!(two, same);
    let pen = agent.told("guide", json!({"topics": ["landing-page", "schema"]}));
    assert!(pen.contains(Guide::named("website").unwrap().text));
    assert!(pen.contains(Guide::named("format").unwrap().text));
    let why = agent.refused("guide", json!({"topics": ["cooking"]}));
    assert!(
        why.starts_with("there is no guide `cooking`. There are drawing, format, "),
        "{why}"
    );
}

#[test]
fn what_is_ready_made_is_listed_with_what_it_takes() {
    let (_office, _, agent) = office(&[]);
    let shaders = agent.told("guide", json!({"topics": ["shaders"]}));
    let scripts = agent.told("guide", json!({"topics": ["scripts"]}));
    for ready in Ready::all() {
        let is_script = ready.sort == Sort::Script;
        let start = format!("- `zoba:{}` {} Takes ", ready.name, ready.about);
        let (own, other) = if is_script {
            (&scripts, &shaders)
        } else {
            (&shaders, &scripts)
        };
        let line = own.lines().find(|line| line.starts_with(&start)).unwrap();
        for given in &ready.takes {
            assert!(line.contains(&format!("{} = ", given.name)), "{line}");
        }
        assert!(!other.contains(&start), "{}", ready.name);
    }
    let paper = agent.told("guide", json!({"topics": ["zoba:paper"]}));
    let text = Ready::named("paper").unwrap().text.trim_end();
    assert!(paper.contains(&format!("```glsl\n{text}\n```")), "{paper}");
    let lines = agent.told("guide", json!({"topics": ["zoba:lines"]}));
    assert!(lines.contains("```js\n"));
    // Whoever leaves the mark out is told about it.
    let why = agent.refused("guide", json!({"topics": ["paper"]}));
    assert!(
        why.contains("`zoba:paper` is something ready to use"),
        "{why}"
    );
    let same = agent.told(
        "asset",
        json!({"file": HOME, "action": "read", "id": "zoba:paper"}),
    );
    assert!(same.contains(text), "{same}");
}

#[test]
fn looks_are_listed_and_shown() {
    let (_office, _, agent) = office(&[]);
    let all = agent.told("style", json!({}));
    for look in Look::all() {
        assert!(all.contains(&format!("- {}: {}", look.name, look.about)));
        let own = agent.told("style", json!({"name": look.name}));
        assert!(own.starts_with(&format!("# {}\n", look.title)), "{own}");
        assert!(own.contains(&format!("useStyle(\"{}\") in `edit`", look.name)));
        assert!(own.contains(look.text_about) && own.len() < MOST);
        // Whatever it sets is said.
        for (name, _) in look.variables(None) {
            assert!(own.contains(name), "{}: {name}", look.name);
        }
    }
    let fitting = agent.told("style", json!({"brief": "a calm app for savings groups"}));
    assert!(
        fitting.starts_with("The ones that fit best:\n"),
        "{fitting}"
    );
    let (best, others) = fitting.split_once("\nThe others: ").unwrap();
    assert!((2..=6).contains(&best.lines().count()), "{best}");
    let named = Look::all().iter();
    let there = named.filter(|look| {
        let is_best = best.contains(&format!("- {}: ", look.name));
        let mut left = others.split([',', '\n']);
        is_best != left.any(|name| name.trim() == look.name)
    });
    assert_eq!(there.count(), Look::all().len(), "{fitting}");
    // As Pen asks for one.
    let tags = agent.told("style", json!({"tags": ["calm", "savings"]}));
    assert!(tags.starts_with("The ones that fit best:\n"), "{tags}");
    let none = agent.told("style", json!({"brief": "xyzzy"}));
    assert!(none.starts_with("None of them says that it is for this."));
}

#[test]
fn a_look_is_shown_around_a_colour() {
    let (_office, _, agent) = office(&[]);
    let own = agent.told("style", json!({"name": "Ledger", "accent": "#7a1535"}));
    assert!(
        own.contains("useStyle(\"ledger\", {accent: \"#7A1535\"})"),
        "{own}"
    );
    let accent = "#7A1535".parse().unwrap();
    let [light, dark] = Look::named("ledger").unwrap().tones(Some(accent));
    let line = format!("| accent | {} | {} |", light.accent, dark.accent);
    assert!(own.contains(&line), "{own}");
    let why = agent.refused("style", json!({"name": "ledger", "accent": "reddish"}));
    assert!(why.contains("`accent` takes a colour"), "{why}");
    let why = agent.refused("style", json!({"name": "legder"}));
    assert!(why.contains("Did you mean `ledger`?"), "{why}");
}

#[test]
fn what_a_script_prints_is_told_once() {
    let (_office, _, agent) = office(&[]);
    let said = agent.run(
        "own = writeAsset('own.js', `/** Own\\n * @input n: number = 2  How many */
            console.log('drawing', zoba.input.n); return [{type: 'rect', w: 5, h: 5}];`);
         insert({type: 'script', name: 'Own', asset: own, w: 50, h: 50})",
    );
    assert!(
        said.contains("Scripts printed:\n- script \"Own\"") && said.contains(": drawing 2"),
        "{said}"
    );
    // The same words again say nothing new.
    let said = agent.run("update('Own', {opacity: 0.5})");
    assert!(!said.contains("Scripts printed"), "{said}");
    let said = agent.run("update('Own', {inputs: {n: 3}})");
    assert!(said.contains(": drawing 3"), "{said}");
}
