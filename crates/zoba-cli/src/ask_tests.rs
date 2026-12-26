//
//  Zoba
//  ask_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for turning commands into uses of tools, and answers into words.

use clap::Parser as _;
use proptest::{prelude::*, test_runner::RngSeed};
use tempfile::tempdir;

use super::*;
use crate::command::Cli;

fn used(line: &str) -> Use {
    let words = std::iter::once("zoba").chain(line.split(' '));
    let command = Cli::try_parse_from(words).expect("a command").command;
    wanted(command).expect("it makes sense").expect("a tool")
}

/// The tool a line uses, with what it takes.
fn takes(line: &str) -> (String, Json) {
    let used = used(line);
    (used.tool, Json::Object(used.args))
}

#[test]
fn every_command_is_a_use_of_a_tool() {
    let here = std::env::current_dir().unwrap();
    let at = |name: &str| here.join(name).display().to_string();
    let home = at("home.zob");
    for (line, tool, args) in [
        (
            "new home --name Bills",
            "files",
            json!({"action": "new", "file": at("home"), "name": "Bills"}),
        ),
        ("import a.pen", "import", json!({"from": at("a.pen")})),
        (
            "import a.pen b.zob",
            "import",
            json!({"from": at("a.pen"), "to": at("b.zob")}),
        ),
        (
            "import stripe.com",
            "import",
            json!({"from": "https://stripe.com", "to": at("stripe.com.zob")}),
        ),
        (
            "import localhost:3000/bills b.zob --part #total --device phone --width 380 --dark",
            "import",
            json!({"from": "http://localhost:3000/bills", "to": at("b.zob"), "part": "#total",
                   "device": "phone", "w": 380.0, "dark": true}),
        ),
        (
            "export home.zob Home -t out/ --format png --scale 1,2 --theme dark",
            "export",
            json!({"file": home, "layers": ["Home"], "to": at("out/"), "format": "png",
                   "scale": [1.0, 2.0], "theme": "dark"}),
        ),
        (
            "export home.zob Home -t home.pdf --theme mode=dark,density=cosy",
            "export",
            json!({"file": home, "layers": ["Home"], "to": at("home.pdf"),
                   "theme": {"mode": "dark", "density": "cosy"}}),
        ),
        ("read home.zob", "read", json!({"file": home})),
        (
            "read home.zob Home --depth 2 --find Rent",
            "read",
            json!({"file": home, "layers": ["Home"], "depth": 2, "find": "Rent"}),
        ),
        (
            "screenshot home.zob Home --size 900",
            "screenshot",
            json!({"file": home, "layers": ["Home"], "size": 900}),
        ),
        (
            "screenshot home.zob --size detail",
            "screenshot",
            json!({"file": home, "size": "detail"}),
        ),
        ("check home.zob", "check", json!({"file": home})),
        ("history home.zob", "history", json!({"file": home})),
        ("tool files", "files", json!({})),
        (
            r#"tool comments {"file":"/a.zob"}"#,
            "comments",
            json!({"file": "/a.zob"}),
        ),
    ] {
        assert_eq!(takes(line), (tool.to_owned(), args), "{line}");
        assert!(Tool::ALL.iter().any(|own| own.name == tool), "{tool}");
    }
}

#[test]
fn a_script_comes_from_a_file() {
    let folder = tempdir().unwrap();
    let script = folder.path().join("make.js");
    fs::write(&script, "print(1)").unwrap();
    let (tool, args) = takes(&format!("edit home.zob {}", script.display()));
    assert_eq!((tool.as_str(), &args["code"]), ("edit", &json!("print(1)")));
    let gone = folder.path().join("gone.js");
    let line = ["zoba", "edit", "home.zob", gone.to_str().unwrap()];
    let command = Cli::try_parse_from(line).unwrap().command;
    let why = wanted(command).unwrap_err();
    assert!(why.contains("gone.js"), "{why}");
}

#[test]
fn what_makes_no_sense_is_said() {
    let refused = |words: &[&str]| {
        let words = [&["zoba"], words].concat();
        wanted(Cli::try_parse_from(words).unwrap().command).unwrap_err()
    };
    let why = refused(&["tool", "files", "{action"]);
    assert!(why.starts_with("what the tool takes isn't JSON"), "{why}");
    let why = refused(&["tool", "files", "[1]"]);
    assert_eq!(why, "what a tool takes is an object, not [1]");
    assert!(refused(&["mcp"]).contains("isn't about a tool"));
    let all = Cli::try_parse_from(["zoba", "tool"]).unwrap().command;
    assert_eq!(wanted(all).unwrap(), None);
}

#[test]
fn pictures_become_files() {
    let folder = tempdir().unwrap();
    let picture = |mime: &str| Said::Picture {
        data: STANDARD.encode("a picture"),
        mime: mime.to_owned(),
    };
    let to = folder.path().join("home.png");
    let one = Answer {
        parts: vec![Said::Text("Home".to_owned()), picture("image/png")],
        is_error: false,
    };
    let said = tell(&one, Some(&to)).unwrap();
    assert_eq!(said, format!("Home\nWrote {}", to.display()));
    assert_eq!(fs::read(&to).unwrap(), b"a picture");
    assert_eq!(tell(&one, None).unwrap(), "Home");
    let two = Answer {
        parts: vec![picture("image/png"), picture("image/jpeg")],
        is_error: false,
    };
    tell(&two, Some(&to)).unwrap();
    assert!(folder.path().join("home-1.png").is_file());
    assert!(folder.path().join("home-2.jpg").is_file());
    let broken = Answer {
        parts: vec![Said::Picture {
            data: "§".to_owned(),
            mime: "image/png".to_owned(),
        }],
        is_error: false,
    };
    assert!(tell(&broken, Some(&to)).is_err());
}

#[test]
fn a_file_is_called_what_it_is() {
    let named = |path: &str, mime: &str| {
        let path = numbered(Path::new(path), mime, None);
        path.display().to_string().replace('\\', "/")
    };
    assert_eq!(named("a/home.png", "image/png"), "a/home.png");
    assert_eq!(named("home.PNG", "image/png"), "home.PNG");
    assert_eq!(named("home.jpeg", "image/jpeg"), "home.jpeg");
    assert_eq!(named("home.png", "image/jpeg"), "home.jpg");
    assert_eq!(named("home", "image/webp"), "home.webp");
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 128,
        rng_seed: RngSeed::Fixed(24),
        ..ProptestConfig::default()
    })]

    /// A theme is either a name or what each axis is, never half of both.
    #[test]
    fn a_theme_is_read_one_way(axes in prop::collection::btree_map("[a-z]{1,6}", "[a-z0-9]{1,6}", 1..4)) {
        let text: Vec<_> = axes.iter().map(|(axis, value)| format!("{axis}={value}")).collect();
        let theme = |text: String| seen_in(&Theme { theme: Some(text) });
        prop_assert_eq!(theme(text.join(",")), json!(axes));
        let plain = axes.values().cloned().collect::<Vec<_>>().join(",");
        prop_assert_eq!(theme(plain.clone()), json!(plain));
        let half = format!("{plain},{}", text[0]);
        prop_assert_eq!(theme(half.clone()), json!(half));
    }
}
