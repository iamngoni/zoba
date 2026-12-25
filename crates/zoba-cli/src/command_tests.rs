//
//  Zoba
//  command_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for reading what was typed.

use clap::CommandFactory as _;

use super::*;

fn typed(line: &str) -> Command {
    let words = std::iter::once("zoba").chain(line.split(' '));
    Cli::try_parse_from(words).expect("a command").command
}

#[test]
fn commands_make_sense_to_the_library_that_reads_them() {
    Cli::command().debug_assert();
}

#[test]
fn agents_and_people_type_different_things() {
    assert!(matches!(typed("mcp"), Command::Mcp));
    assert!(matches!(typed("update"), Command::Update { check: false }));
    assert!(matches!(
        typed("update --check"),
        Command::Update { check: true }
    ));
    assert!(matches!(
        typed("serve --idle 5"),
        Command::Serve { idle: Some(5) }
    ));
    let Command::Export {
        what, to, scale, ..
    } = typed("export home.zob Home Pay -t out/ --scale 1,2,3")
    else {
        panic!("it is an export");
    };
    assert_eq!(what.file, PathBuf::from("home.zob"));
    assert_eq!(what.layers, ["Home", "Pay"]);
    assert_eq!((to, scale), (PathBuf::from("out/"), vec![1.0, 2.0, 3.0]));
    let Command::Screenshot { output, .. } = typed("screenshot home.zob") else {
        panic!("it is a picture");
    };
    assert_eq!(output, PathBuf::from("screenshot.png"));
    assert!(Cli::try_parse_from(["zoba", "paint"]).is_err());
}
