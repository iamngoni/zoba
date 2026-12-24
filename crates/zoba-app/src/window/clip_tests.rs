//
//  Zoba
//  clip_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use std::fs;

use gpui_kit::{point, px};
use serde_json::json;

use super::*;
use crate::{
    shots::{Shot, dueo},
    testing::{Room, png, rect},
};

fn clipboard(shot: &mut Shot) -> ClipboardItem {
    shot.with(|_, _, cx| cx.read_from_clipboard()).unwrap()
}

fn give(shot: &mut Shot, item: ClipboardItem) {
    shot.with(|_, _, cx| cx.write_to_clipboard(item));
}

fn count(shot: &mut Shot) -> usize {
    let board = shot.board();
    shot.with(|_, _, cx| board.read(cx).doc().layer_count())
}

/// Where a layer is on the page.
fn place(shot: &mut Shot, layer: &str) -> [f64; 4] {
    let keys = shot.keys(layer);
    ["x", "y", "w", "h"].map(|key| keys[key].as_f64().unwrap_or_default())
}

#[test]
fn layers_are_copied_and_pasted() {
    let mut shot = Shot::with_design(&[
        rect("one00000", 0.0, 0.0, 50.0, 50.0),
        json!({"id": "words000", "type": "text", "text": "Rent", "x": 100, "y": 0}),
    ]);
    shot.pick(&["words000"]);
    shot.press("cmd-c");
    // Other programs get the words.
    assert_eq!(clipboard(&mut shot).text().as_deref(), Some("Rent"));
    shot.press("cmd-v");
    assert_eq!(count(&mut shot), 3);
    let new = shot.picked().remove(0);
    assert_eq!(shot.keys(&new)["text"], "Rent");
    shot.press("cmd-x");
    assert_eq!(count(&mut shot), 2);
    // In the place of something else.
    shot.pick(&["one00000"]);
    shot.press("cmd-shift-r");
    assert_eq!(count(&mut shot), 2);
    // And in another design.
    shot.open("other.zob", &[]);
    shot.press("cmd-v");
    assert_eq!(count(&mut shot), 1);
    // Without a selection there is nothing to copy.
    shot.pick(&[]);
    give(&mut shot, ClipboardItem::new_string("Due".to_owned()));
    shot.press("cmd-c");
    assert_eq!(clipboard(&mut shot).text().as_deref(), Some("Due"));
}

#[test]
fn words_and_pictures_from_other_programs_are_pasted() {
    let mut shot = Shot::with_design(&[]);
    give(
        &mut shot,
        ClipboardItem::new_string("Due Friday".to_owned()),
    );
    shot.press("cmd-v");
    let new = shot.picked().remove(0);
    assert_eq!(shot.keys(&new)["text"], "Due Friday");
    // While somebody types, they go into the text.
    shot.press("enter");
    shot.press("cmd-v");
    shot.press("escape");
    let text = shot.keys(&new)["text"].as_str().unwrap().to_owned();
    assert_eq!(text, "Due Friday");
    // A drawing is one, whatever it is called.
    let drawing = r#"<svg viewBox="0 0 40 20"><path d="M0 0H40L20 20Z"/></svg>"#;
    give(&mut shot, ClipboardItem::new_string(drawing.to_owned()));
    shot.pick(&[]);
    shot.press("cmd-v");
    shot.settle();
    let new = shot.picked().remove(0);
    assert_eq!(shot.keys(&new)["name"], "Drawing");
    assert_eq!(place(&mut shot, &new)[2..], [40.0, 20.0]);
    let inside = shot.doc().children(&new.parse().unwrap())[0].to_string();
    assert_eq!(shot.keys(&inside)["type"], "path");
    let image = Image::from_bytes(ImageFormat::Png, png(60, 30));
    give(&mut shot, ClipboardItem::new_image(&image));
    shot.pick(&[]);
    shot.press("cmd-v");
    shot.settle();
    let new = shot.picked().remove(0);
    assert_eq!(shot.keys(&new)["name"], "Picture");
    assert_eq!(place(&mut shot, &new)[2..], [60.0, 30.0]);
    assert!(is_drawing(" <?xml version=\"1.0\"?><svg></svg>\n"));
    assert!(!is_drawing("<svg") && !is_drawing("Use <svg></svg>"));
}

#[test]
fn a_drawing_with_very_many_layers_stays_a_picture() {
    let room = Room::new();
    let dots = |many: usize| {
        let dots = (0..many).map(|x| format!("<circle cx='{x}' cy='5' r='.4'/>"));
        let dots: String = dots.collect();
        format!("<svg viewBox='0 0 9000 10'><title>Dots</title>{dots}</svg>")
    };
    let read = |many: usize| Given::Bytes(dots(many).into_bytes()).read(&room.desk, 900.0);
    let few = read(20).unwrap();
    assert_eq!(
        (&*few.name, few.kind(), few.size),
        ("Dots", "frame", (900.0, 1.0))
    );
    let many = read(MOST_LAYERS + 1).unwrap();
    assert_eq!(
        (&*many.name, many.kind(), many.size),
        ("Picture", "rect", (900.0, 1.0))
    );
    let wrong = Given::Bytes(b"<svg><g></svg>".to_vec()).read(&room.desk, 900.0);
    assert!(
        wrong
            .unwrap_err()
            .starts_with("the picture can't be used: the SVG can't be read")
    );
}

fn drop_files(shot: &mut Shot, names: &[&str], at: (f32, f32)) {
    let paths = names.iter().map(|own| shot.room.folder.join(own)).collect();
    let position = point(px(at.0), px(at.1));
    shot.window(|window, cx| {
        use gpui_kit::{FileDropEvent, InputEvent as _, test::TestWindowExt as _};
        let entered = FileDropEvent::Entered {
            position,
            paths: ExternalPaths(paths),
        };
        window.dispatch_event(entered.to_platform_input(), cx);
        window.render_frame(cx);
        let dropped = FileDropEvent::Submit { position };
        window.dispatch_event(dropped.to_platform_input(), cx);
    });
    shot.settle();
}

#[test]
fn files_are_dropped_on_the_window() {
    let mut shot = Shot::with_design(&[rect("one00000", 0.0, 0.0, 200.0, 200.0)]);
    let folder = shot.room.folder.clone();
    fs::write(folder.join("receipt.png"), png(40, 20)).unwrap();
    fs::write(folder.join("odd.png"), "Rent").unwrap();
    drop_files(&mut shot, &["receipt.png", "odd.png"], (500.0, 400.0));
    let new = shot.picked().remove(0);
    assert_eq!(shot.keys(&new)["name"], "receipt");
    // Its middle is where it was dropped.
    let [x, y, w, h] = place(&mut shot, &new);
    let (at, camera) = shot.with(|shell, _, cx| {
        let shell = shell.read(cx);
        let board = shell.board().unwrap().read(cx);
        (
            shell.canvas().read(cx).bounds().origin,
            board.hand().camera(),
        )
    });
    let middle = camera.page((f64::from(px(500.0) - at.x), f64::from(px(400.0) - at.y)));
    let off = (x + w / 2.0 - middle.0).hypot(y + h / 2.0 - middle.1);
    assert!(off <= 1.0, "{off}");
    let told = shot.label("message");
    assert!(
        told.starts_with("The picture odd.png can't be used: "),
        "{told}"
    );
    // Designs open beside this one, wherever they are dropped.
    shot.room.add("second.zob", &[]);
    drop_files(&mut shot, &["second.zob"], (20.0, 400.0));
    assert_eq!(shot.label("tab/1"), "second.zob");
}

#[test]
fn a_look_goes_from_one_layer_to_another() {
    let mut shot = Shot::with_design(&[
        json!({"id": "one00000", "type": "rect", "w": 50, "h": 50, "fill": "#2F9E80",
            "radius": 12}),
        rect("two00000", 100.0, 0.0, 80.0, 80.0),
    ]);
    // Without one, nothing happens.
    shot.pick(&["two00000"]);
    shot.press("cmd-alt-v");
    shot.pick(&["one00000"]);
    shot.press("cmd-alt-c");
    shot.pick(&["two00000"]);
    shot.press("cmd-alt-v");
    let keys = shot.keys("two00000");
    assert_eq!(
        (&keys["fill"], &keys["radius"]),
        (&json!("#2F9E80"), &json!(12))
    );
    assert_eq!(keys["w"], 80);
}

#[test]
fn a_picture_of_layers_is_copied() {
    let mut shot = Shot::with_design(&[rect("one00000", 0.0, 0.0, 50.0, 30.0)]);
    let size = |shot: &mut Shot| {
        shot.settle();
        let item = clipboard(shot);
        let ClipboardEntry::Image(image) = &item.entries()[0] else {
            panic!("{item:?}");
        };
        let own = image::load_from_memory(&image.bytes).unwrap();
        (own.width(), own.height())
    };
    shot.pick(&["one00000"]);
    shot.press("cmd-shift-c");
    assert_eq!(size(&mut shot), (100, 60));
    assert_eq!(
        shot.label("message"),
        "Copied a picture of 100 × 60 pixels."
    );
    shot.pick(&[]);
    shot.press("cmd-shift-c");
    assert_eq!(size(&mut shot), (100, 60));
    shot.open("empty.zob", &[]);
    shot.press("cmd-shift-c");
    shot.settle();
    assert_eq!(shot.label("message"), "There is nothing on the page.");
}

#[test]
fn an_agent_is_told_what_is_meant() {
    let mut shot = Shot::blind();
    let design = shot.open("dueo.zob", &dueo());
    let copy = |shot: &mut Shot, layers: &[&str]| {
        shot.pick(layers);
        shot.with(|shell, _, cx| shell.update(cx, Shell::copy_reference));
        clipboard(shot).text().unwrap()
    };
    let file = design.path().display().to_string();
    let one = copy(&mut shot, &["billrent", "billrent/billname"]);
    let lines: Vec<&str> = one.lines().collect();
    assert_eq!(lines[0], format!("On the page Page 1 of {file}:"));
    assert_eq!(lines[1], "- use \"Rent\" (billrent), in Home / Bills list");
    assert!(lines.len() == 2 || lines[2].contains("Home / Bills list / Rent"));
    let part = copy(&mut shot, &["billrent/billname"]);
    assert!(part.contains("(billrent/billname), in Home / Bills list / Rent"));
    let page = copy(&mut shot, &[]);
    assert_eq!(page, format!("The page Page 1 (ID page0001) of {file}"));
}
