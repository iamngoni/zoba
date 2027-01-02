//
//  Zoba
//  splits_tests.rs
//
//  Created by Ngonidzashe Mangudya on 02/01/2027.
//  Copyright (c) 2026 Codecraft Solutions.
//

use gpui_kit::{AppContext as _, Modifiers, point, px};
use zoba_engine::Event;

use crate::{
    settings,
    shots::{Shot, dueo, have_claude_work},
    testing::rect,
    ui::split::{LEFT, Panels, RIGHT},
};

#[test]
fn left_and_right_panels_are_dragged_and_reset() {
    let mut shot = Shot::with_design(&[rect("one00000", 0.0, 0.0, 50.0, 50.0)]);
    let before = shot.canvas();
    assert!((f32::from(before.left()) - LEFT).abs() < 1.0);
    // Drag the left divider 80px to the right.
    let at = shot.place("split/left").center();
    shot.drag(at, at + point(px(80.0), px(0.0)), Modifiers::default());
    let after = shot.canvas();
    assert!((f32::from(after.left()) - (LEFT + 80.0)).abs() < 1.5);
    assert!(
        (f32::from(after.right()) - f32::from(before.right())).abs() < 1.5,
        "right panel stays where it was"
    );
    // Double-click resets the left divider.
    shot.click_twice("split/left");
    let reset = shot.canvas();
    assert!((f32::from(reset.left()) - LEFT).abs() < 1.5);
    // Drag the right divider 60px to the left to widen the inspector.
    let at = shot.place("split/right").center();
    shot.drag(at, at - point(px(60.0), px(0.0)), Modifiers::default());
    let wider = shot.canvas();
    assert!((f32::from(before.right()) - f32::from(wider.right()) - 60.0).abs() < 1.5);
    // Double-click resets the right divider.
    shot.click_twice("split/right");
    let reset = shot.canvas();
    assert!((f32::from(reset.right()) - f32::from(before.right())).abs() < 1.5);
    // Width of right panel matches default.
    let window_w = shot.window(|window, _| f32::from(crate::ui::frame(window).size.width));
    assert!((window_w - f32::from(reset.right()) - RIGHT).abs() < 1.5);
}

#[test]
fn pages_and_agents_dividers_are_dragged_and_reset() {
    let mut shot = Shot::with_design(&[rect("one00000", 0.0, 0.0, 50.0, 50.0)]);
    // Add enough pages so the list overflows its default max height.
    for _ in 0..9 {
        shot.click("add/page");
    }
    let pages_before = shot.place("split/pages").center();
    // Drag pages divider down by 90px to reveal more pages.
    shot.drag(
        pages_before,
        pages_before + point(px(0.0), px(90.0)),
        Modifiers::default(),
    );
    let pages_down = shot.place("split/pages").center();
    assert!((f32::from(pages_down.y - pages_before.y) - 90.0).abs() < 1.5);
    // Drag pages divider up by 150px to shrink the pages list.
    shot.drag(
        pages_down,
        pages_down - point(px(0.0), px(150.0)),
        Modifiers::default(),
    );
    let pages_up = shot.place("split/pages").center();
    assert!((f32::from(pages_down.y - pages_up.y) - 150.0).abs() < 1.5);
    // Double-click resets pages back to its automatic height.
    shot.click_twice("split/pages");
    let pages_reset = shot.place("split/pages").center();
    assert!((f32::from(pages_reset.y - pages_before.y)).abs() < 1.5);

    // Drag agents divider up by 100px to make agents taller.
    let agents_before = shot.place("split/agents").center();
    shot.drag(
        agents_before,
        agents_before - point(px(0.0), px(100.0)),
        Modifiers::default(),
    );
    let agents_up = shot.place("split/agents").center();
    assert!((f32::from(agents_before.y - agents_up.y) - 100.0).abs() < 1.5);
    // Double-click resets agents back to its automatic height.
    shot.click_twice("split/agents");
    let agents_reset = shot.place("split/agents").center();
    assert!((f32::from(agents_reset.y - agents_before.y)).abs() < 1.5);
}

#[test]
fn panel_sizes_are_kept_in_settings() {
    let mut shot = Shot::with_design(&[rect("one00000", 0.0, 0.0, 50.0, 50.0)]);
    let path = shot.room.folder.join("settings.json");
    shot.with(|_, _, cx| settings::open(path.clone(), cx));
    let at = shot.place("split/left").center();
    shot.drag(at, at + point(px(50.0), px(0.0)), Modifiers::default());
    let pages = shot.place("split/pages").center();
    shot.drag(
        pages,
        pages + point(px(0.0), px(40.0)),
        Modifiers::default(),
    );
    let kept = shot.with(|_, _, cx| settings::of(cx).panels);
    assert_eq!(kept.left, Some(LEFT + 50.0));
    assert!(kept.pages.is_some());
}

#[test]
fn agents_section_resizes_with_active_agents_and_saved_sizes_restore() {
    let mut shot = Shot::blind();
    let design = shot.open("dueo.zob", &dueo());
    have_claude_work(&design);
    shot.with(|shell, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.hear(&Event::Working(design.clone()), window, cx);
        });
    });
    let before = shot.place("split/agents").center();
    shot.drag(
        before,
        before - point(px(0.0), px(60.0)),
        Modifiers::default(),
    );
    let after = shot.place("split/agents").center();
    assert!((f32::from(before.y - after.y) - 60.0).abs() < 1.5);
    shot.click_twice("split/agents");
    let reset = shot.place("split/agents").center();
    assert!((f32::from(reset.y - before.y)).abs() < 1.5);

    // Saved sizes are applied when a new window opens.
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("settings.json");
    let saved = settings::Settings {
        panels: Panels {
            left: Some(330.0),
            right: Some(340.0),
            pages: Some(180.0),
            agents: Some(150.0),
            history: Some(400.0),
        },
        ..settings::Settings::default()
    };
    saved.write(&path).unwrap();
    let mut restored = Shot::blind();
    restored.with(|_, _, cx| settings::open(path.clone(), cx));
    let desk = restored.room.desk.clone();
    let shell = restored.with(|_, window, cx| {
        cx.new(|cx| crate::window::Shell::new(&desk, crate::window::Drawn::Blind, window, cx))
    });
    let (left, right) = restored.with(|_, window, cx| shell.read(cx).panel_widths(window));
    let (pages, agents) = restored.with(|_, window, cx| shell.read(cx).column_heights(window));
    assert_eq!((left, right), (330.0, 340.0));
    assert_eq!((pages, agents), (Some(180.0), Some(150.0)));
}
