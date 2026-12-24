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
    let all: HashSet<_> = ["Claude Code", "Codex", "OpenCode", "Gemini", "Amp"]
        .map(|name| format!("{:?}", color(name)))
        .into();
    assert_eq!(all.len(), 5);
}

#[test]
fn words_can_be_read_on_every_colour() {
    let known = KNOWN.map(|(_, color)| color);
    for color in known.into_iter().chain(CROWD) {
        let ink = Busy::ink_on(color, Color::WHITE);
        assert!(color.contrast(ink) >= 3.0, "{ink} on {color}");
    }
}
