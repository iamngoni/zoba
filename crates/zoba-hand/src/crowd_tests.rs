//
//  Zoba
//  crowd_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use std::collections::HashSet;

use super::*;

#[test]
fn everybody_keeps_their_colour() {
    let color = |name| Busy::color_of(name);
    assert_eq!(color("Rudo"), color("Rudo"));
    assert_eq!(color("Claude Code"), color("claude"), "the same agent");
    assert_eq!(color("codex-mcp-client"), color("Codex"));
    let all: HashSet<_> = ["Claude Code", "Codex", "OpenCode", "Gemini", "Amp", YOU]
        .map(|name| format!("{:?}", color(name)))
        .into();
    assert_eq!(all.len(), 6);
}

#[test]
fn words_in_every_colour_can_be_read() {
    let known = KNOWN.map(|(_, color)| color);
    for color in known.into_iter().chain(CROWD).chain([OWN]) {
        for paper in [Color::WHITE, Color::rgb(0x20, 0x22, 0x26), Color::BLACK] {
            let ink = Busy::words_in(color, paper);
            assert!(paper.contrast(ink) >= 4.5, "{ink} on {paper}");
            if color.contrast(paper) >= 4.5 {
                assert_eq!(ink, color);
            }
        }
    }
    // Nothing can be read well on some, so it is as good as it gets.
    let grey = Color::rgb(0x77, 0x77, 0x77);
    let ink = Busy::words_in(grey, grey);
    assert!(ink.contrast(grey) > 3.5);
}

#[test]
fn words_can_be_read_on_every_colour() {
    let known = KNOWN.map(|(_, color)| color);
    for color in known.into_iter().chain(CROWD).chain([OWN]) {
        let ink = Busy::ink_on(color, Color::WHITE);
        assert!(color.contrast(ink) >= 3.0, "{ink} on {color}");
    }
}
