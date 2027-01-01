//
//  Zoba
//  order_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for orders and the files that come of them.

use serde_json::json;
use tempfile::TempDir;
use zoba_doc::testing::{PAGE, design, design_with};
use zoba_draw::CantExport;
use zoba_file::AssetData;

use super::*;
use crate::testing::{look_at, paths, red, screen, view};

fn to(folder: &str) -> To {
    To::Folder(folder.into())
}

fn named(files: &[Made]) -> Vec<String> {
    let names = files.iter().map(|file| file.path.display().to_string());
    names.map(|own| own.replace('\\', "/")).collect()
}

fn names(done: &Done) -> Vec<String> {
    named(&done.files)
}

#[test]
fn where_to_write_is_a_file_or_a_folder() {
    let read = |kind: Kind, written: &str| To::read(kind, written, written.into());
    let file = |path: &str| Ok(To::File(path.into()));
    let folder = |path: &str| Ok(To::Folder(path.into()));
    assert_eq!(read(Kind::Png, "a/home.PNG"), file("a/home.PNG"));
    assert_eq!(read(Kind::Jpeg, "home.jpeg"), file("home.jpeg"));
    assert_eq!(read(Kind::Png, "shots"), folder("shots"));
    assert_eq!(read(Kind::Png, "v1.2/"), folder("v1.2/"));
    for to in ["home.zob", "notes.txt", "home.pdf"] {
        assert_eq!(
            read(Kind::Png, to).unwrap_err().to_string(),
            format!("{to} doesn't end the way a .png file does")
        );
    }
    // A folder that is there is one, whatever it is called.
    let place = TempDir::new().unwrap();
    let odd = place.path().join("odd.zob");
    std::fs::create_dir(&odd).unwrap();
    let written = odd.display().to_string();
    assert_eq!(read(Kind::Png, &written), Ok(To::Folder(odd.clone())));
    assert_eq!(To::Folder(odd.clone()).folder(), odd);
    assert_eq!(To::File(odd.join("a.png")).folder(), odd);
}

#[test]
fn a_page_is_every_layer_on_it_that_shows() {
    let doc = design(&[
        screen(),
        json!({"id": "h1dden01", "type": "rect", "w": 5, "h": 5, "hidden": true}),
        json!({"id": "badge001", "type": "rect", "w": 5, "h": 5}),
    ]);
    let layers = layers_of(&doc, &paths(&[PAGE, "rent0001"]));
    assert_eq!(layers, paths(&["screen01", "badge001", "rent0001"]));
    let order = Order::new(Kind::Png, to("out"));
    let none = order.make(&look_at(&doc), &[], &Look::default());
    assert_eq!(none, Err(CantMake::Nothing));
}

#[test]
fn each_layer_gets_a_file_for_every_size() {
    let mut second = screen();
    second["id"] = json!("screen02");
    second["name"] = json!("home");
    second["children"] = json!([]);
    let view = view(&[screen(), second]);
    let layers = paths(&["screen01", "screen02"]);
    let order = Order {
        scales: vec![1.0, 1.5],
        ..Order::new(Kind::Webp, to("out"))
    };
    let done = order.make(&view, &layers, &Look::default()).unwrap();
    assert_eq!(
        names(&done),
        [
            "out/Home.webp",
            "out/Home@1.5x.webp",
            "out/home 2.webp",
            "out/home 2@1.5x.webp"
        ]
    );
    assert_eq!(
        done.files[1].what,
        "frame \"Home\" (screen01), 450×600 pixels"
    );
    assert!(done.files.iter().all(|file| file.data.starts_with(b"RIFF")));
    // An SVG has no pixels, so it is only written once.
    let svg = Order {
        kind: Kind::Svg,
        ..order.clone()
    };
    let done = svg.make(&view, &layers, &Look::default()).unwrap();
    assert_eq!(names(&done), ["out/Home.svg", "out/home 2.svg"]);
    assert!(done.files[0].data.starts_with(b"<svg "));
    let file = Order {
        to: To::File("out/a.webp".into()),
        ..order.clone()
    };
    let why = file.make(&view, &layers, &Look::default()).unwrap_err();
    assert_eq!(why.to_string(), "4 files need a folder, such as \"out/\"");
    let many = Order {
        scales: vec![1.0; 251],
        ..order
    };
    let why = many.make(&view, &layers, &Look::default()).unwrap_err();
    assert_eq!(
        why.to_string(),
        "that is 502 files, and 500 is the most at a time"
    );
}

#[test]
fn text_in_an_svg_is_shapes_or_words() {
    let view = view(&[screen()]);
    let written = |letters: Letters| {
        let order = Order {
            letters,
            ..Order::new(Kind::Svg, To::File("home.svg".into()))
        };
        let done = order.make(&view, &paths(&["screen01"]), &Look::default());
        String::from_utf8(done.unwrap().files.remove(0).data).unwrap()
    };
    assert!(!written(Letters::Outlines).contains("<text"));
    assert!(written(Letters::Words).contains("<text"));
}

#[test]
fn pages_have_their_pictures_beside_them() {
    let red = red();
    let photo = |id: &str, name: &str| {
        json!({"id": id, "type": "frame", "name": name, "w": 80, "h": 40, "children": [
            {"type": "rect", "w": 40, "h": 20,
             "fill": {"paint": "image", "asset": red.id.to_string(), "fit": "cover"}},
            {"type": "text", "text": "Hi", "font": "Georgia"}]})
    };
    let layers = [photo("screen01", "Sign in"), photo("screen02", "Sign in")];
    let view = look_at(&design_with(std::slice::from_ref(&red), &layers));
    let both = paths(&["screen01", "screen02"]);
    let make = |kind: Kind, to: To, layers: &[Path]| {
        Order::new(kind, to).make(&view, layers, &Look::default())
    };
    let done = make(Kind::Html, to("site"), &both).unwrap();
    assert_eq!(names(&done), ["site/sign-in.html", "site/sign-in-2.html"]);
    assert_eq!(named(&done.extras), [format!("site/assets/{}.png", red.id)]);
    assert_eq!(done.files[0].what, "frame \"Sign in\" (screen01)");
    assert_eq!(done.extras[0].what, "a picture");
    assert!(done.files[0].data.starts_with(b"<!doctype html>"));
    let AssetData::Bytes(bytes) = &red.data else {
        panic!("a picture has bytes");
    };
    assert_eq!(done.extras[0].data, **bytes);
    let note = "Google Fonts has no \"Georgia\", so it only shows where it is installed";
    assert_eq!(done.notes, [note]);
    // Into a file, the pictures go beside it.
    let one = make(
        Kind::Tailwind,
        To::File("web/index.html".into()),
        &both[..1],
    )
    .unwrap();
    let picture = format!("web/assets/{}.png", red.id);
    assert_eq!(names(&one), ["web/index.html"]);
    assert_eq!(named(&one.extras), [picture]);
    let rules = make(Kind::Css, to("web"), &both[..1]).unwrap();
    assert_eq!(names(&rules), ["web/sign-in.css"]);
    assert!(rules.files[0].data.starts_with(b".sign-in {"));
    let why = make(Kind::Html, To::File("web/index.html".into()), &both).unwrap_err();
    assert_eq!(why.to_string(), "2 files need a folder, such as \"web/\"");
    let gone = make(Kind::Html, to("web"), &paths(&["n0ne0001"])).unwrap_err();
    assert!(gone.to_string().starts_with("n0ne0001: "), "{gone}");
}

#[test]
fn a_pdf_holds_every_layer() {
    let view = view(&[screen()]);
    let order = |to: To| Order::new(Kind::Pdf, to);
    let made = |order: &Order, layers: &[&str]| order.make(&view, &paths(layers), &Look::default());
    let both = order(To::File("both.pdf".into()));
    let done = made(&both, &["screen01", "card0001"]).unwrap();
    assert_eq!(names(&done), ["both.pdf"]);
    assert_eq!(done.files[0].what, "2 pages");
    assert!(done.files[0].data.starts_with(b"%PDF-"));
    let done = made(&order(to("docs")), &["card0001"]).unwrap();
    assert_eq!(names(&done), ["docs/Card.pdf"]);
    assert_eq!(done.files[0].what, "frame \"Card\" (card0001)");
    let why = made(&both, &["screen01", "n0ne0001"]).unwrap_err();
    assert_eq!(
        why.to_string(),
        "n0ne0001: n0ne0001 isn't there to be drawn. It may be hidden"
    );
}

#[test]
fn where_files_go_is_known_before_they_are_made() {
    let view = view(&[screen()]);
    let look = Look::default();
    let some = [paths(&["card0001"]), paths(&["screen01", "card0001"])];
    for kind in Kind::ALL.into_iter().filter(|kind| kind.is_for_layers()) {
        for layers in &some {
            let mut order = Order::new(kind, to("out"));
            order.scales = vec![1.0, 2.0];
            let done = order.make(&view, layers, &look).unwrap();
            let places = order.places(&view, layers).unwrap();
            let made: Vec<_> = done.files.into_iter().map(|file| file.path).collect();
            assert_eq!(places, made, "{kind:?}");
        }
        let order = Order::new(kind, to("out"));
        assert_eq!(order.places(&view, &[]), Err(CantMake::Nothing));
    }
    let dart = Order::new(Kind::Dart, to("out"));
    assert_eq!(
        dart.places(&view, &some[0]),
        Err(CantMake::NotForLayers(Kind::Dart))
    );
}

#[test]
fn a_prototype_is_one_page_with_every_screen_it_leads_to() {
    let leads = |id: &str, name: &str, x: i32, to: &str| {
        json!({"id": id, "type": "frame", "name": name, "x": x, "w": 100, "h": 200, "children": [
            {"type": "rect", "w": 50, "h": 50, "go": to},
        ]})
    };
    let view = view(&[
        leads("home0001", "Home", 0, "bill0001"),
        leads("bill0001", "Bill", 200, "back"),
        json!({"id": "badge001", "type": "component", "x": 400, "w": 20, "h": 20}),
    ]);
    let order = Order::new(Kind::Prototype, to("out"));
    let layers = paths(&["home0001"]);
    let done = order.make(&view, &layers, &Look::default()).unwrap();
    assert_eq!(names(&done), ["out/Home.html"]);
    assert_eq!(done.files[0].what, "2 screens to click through");
    assert!(done.extras.is_empty());
    let text = String::from_utf8(done.files[0].data.clone()).unwrap();
    assert!(text.starts_with("<!doctype html>"), "{}", &text[..40]);
    // Every screen has to be laid out for that, and only for that.
    let all = paths(&["home0001", "bill0001", "badge001"]);
    assert_eq!(needed(view.doc(), Kind::Prototype, &layers), all);
    assert_eq!(needed(view.doc(), Kind::Html, &layers), layers);
}

#[test]
fn one_screen_alone_is_a_prototype_too() {
    let order = Order::new(Kind::Prototype, To::File("out/try.html".into()));
    let view = view(&[screen()]);
    let done = order
        .make(&view, &paths(&["screen01"]), &Look::default())
        .unwrap();
    assert_eq!(names(&done), ["out/try.html"]);
    assert_eq!(done.files[0].what, "1 screen to click through");
}

#[test]
fn what_cannot_be_drawn_is_named() {
    let view = view(&[
        screen(),
        json!({"id": "h1dden01", "type": "rect", "name": "Veil", "w": 5, "h": 5, "hidden": true}),
        json!({"id": "empty001", "type": "frame", "name": "Hole"}),
    ]);
    for kind in [Kind::Png, Kind::Svg] {
        let order = Order::new(kind, to("out"));
        let made = order.make(&view, &paths(&["screen01", "h1dden01"]), &Look::default());
        assert_eq!(
            made.unwrap_err().to_string(),
            "rect \"Veil\" (h1dden01): h1dden01 isn't there to be drawn. It may be hidden"
        );
    }
    let empty = Order::new(Kind::Png, to("out"));
    let empty = empty.make(&view, &paths(&["empty001"]), &Look::default());
    assert_eq!(
        empty,
        Err(CantMake::Layer {
            called: "frame \"Hole\" (empty001)".to_owned(),
            why: NoPicture::CantExport(CantExport::Empty),
        })
    );
    let dart = Order::new(Kind::Dart, to("out"));
    let why = dart.make(&view, &paths(&["screen01"]), &Look::default());
    assert_eq!(
        why.unwrap_err().to_string(),
        "dart is for a design's variables, not for layers"
    );
}
