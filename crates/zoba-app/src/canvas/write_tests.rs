//
//  Zoba
//  write_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use super::*;

#[test]
fn keys_do_in_a_text_what_they_do_in_the_macs_own_fields() {
    for (key, wanted) in [
        ("left", Some(Typed::Step(Step::Left, false))),
        ("shift-right", Some(Typed::Step(Step::Right, true))),
        ("alt-left", Some(Typed::Step(Step::WordLeft, false))),
        ("alt-shift-right", Some(Typed::Step(Step::WordRight, true))),
        ("cmd-left", Some(Typed::Step(Step::LineStart, false))),
        ("cmd-right", Some(Typed::Step(Step::LineEnd, false))),
        ("cmd-up", Some(Typed::Step(Step::Start, false))),
        ("cmd-shift-down", Some(Typed::Step(Step::End, true))),
        ("up", Some(Typed::Step(Step::Up, false))),
        ("down", Some(Typed::Step(Step::Down, false))),
        ("home", Some(Typed::Step(Step::LineStart, false))),
        ("end", Some(Typed::Step(Step::LineEnd, false))),
        ("backspace", Some(Typed::RubOut(Step::Left))),
        ("alt-backspace", Some(Typed::RubOut(Step::WordLeft))),
        ("cmd-backspace", Some(Typed::RubOut(Step::LineStart))),
        ("delete", Some(Typed::RubOut(Step::Right))),
        ("alt-delete", Some(Typed::RubOut(Step::WordRight))),
        ("cmd-delete", Some(Typed::RubOut(Step::LineEnd))),
        ("enter", Some(Typed::Break)),
        ("shift-enter", Some(Typed::Break)),
        ("cmd-enter", None),
        ("ctrl-a", Some(Typed::Step(Step::LineStart, false))),
        ("ctrl-e", Some(Typed::Step(Step::LineEnd, false))),
        ("ctrl-k", Some(Typed::RubOut(Step::LineEnd))),
        ("ctrl-h", Some(Typed::RubOut(Step::Left))),
        ("ctrl-d", Some(Typed::RubOut(Step::Right))),
        ("a", None),
        ("cmd-b", None),
        ("escape", None),
        ("tab", None),
    ] {
        assert_eq!(typed(&Keystroke::parse(key).unwrap()), wanted, "{key}");
    }
}
