//
//  Zoba
//  page_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for turning whole pages, and parts of them, into layers.

use serde_json::{Value as Json, json};
use zoba_web::Site;

use crate::testing::{Opened, SMALL, gallery, kids, open, opened, turned_of, words};

/// Checks that pages look as they did once they are layers, with the most of
/// each that may be clearly different. That is the edges of letters, which
/// everybody draws a little differently, and nothing else.
macro_rules! gallery {
    ($($name:ident: $most:literal;)*) => {
        mod looks {
            $(
                #[test]
                fn $name() {
                    let name = stringify!($name);
                    super::gallery(name, |own| own.is_like(name, $most));
                }
            )*
        }
    };
}

gallery! {
    added: 0.007;
    arrows: 0.014;
    back: 0.021;
    back2: 0.012;
    below: 0.004;
    beside: 0.055;
    borders: 0.004;
    breaks: 0.026;
    broken: 0.047;
    bullets: 0.035;
    canvas: 0.002;
    column: 0.002;
    custom: 0.004;
    cuts: 0.002;
    dress: 0.013;
    edges: 0.006;
    fields: 0.008;
    filters: 0.009;
    flow: 0.018;
    folds: 0.016;
    free: 0.004;
    gradients: 0.002;
    glyphs: 0.011;
    grid: 0.012;
    hero: 0.025;
    hidden: 0.004;
    icons: 0.001;
    inline: 0.016;
    layouts: 0.013;
    letters: 0.035;
    masks: 0.004;
    moving: 0.155;
    nested: 0.021;
    over: 0.004;
    pictures: 0.004;
    row: 0.002;
    scaled: 0.004;
    setting: 0.044;
    shadows: 0.002;
    shifted: 0.022;
    sides: 0.044;
    signs: 0.002;
    slots: 0.007;
    small: 0.027;
    standin: 0.028;
    table: 0.012;
    tiles: 0.003;
    tricks: 0.003;
    turned: 0.012;
    words: 0.034;
    wrap: 0.012;
}

#[test]
fn an_article_is_read_from_its_top() {
    gallery("article", |own| {
        assert!(own.layers.is_same);
        // Its lines are a little higher than on the page, all in all by some
        // units. Nothing beside it, and nothing above it, moves because of that.
        let hangs = own.all(&|own| own["align"] == "end" || own["justify"] == "end");
        assert_eq!(hangs, Vec::<&Json>::new());
        let is_high = |own: &Json| own["h"].as_f64().is_some_and(|own| own > 40.0);
        assert_eq!(own.all(&is_high), Vec::<&Json>::new());
        let above = |name: &str| own.at(name)["padding"][0].as_f64();
        assert_eq!((above("Contents"), above("Look")), (Some(46.0), Some(10.0)));
    });
}

/// A page with a card in the middle of something dark.
fn dark() -> Opened {
    opened(
        "<div style='background:#101820;color:#fff;padding:40px'>
           <p id=words style='margin:0'>Only some words</p>
           <article id=card style='width:200px;padding:16px;background:#fff;color:#111;border-radius:12px'>
             <h3 style='margin:0'>A card</h3><p style='margin:0'>With two lines</p></article>
           <div id=bare style='padding:8px;width:120px'><p style='margin:0'>In a box</p><p style='margin:0'>of its own</p></div>
           <img id=picture src=/photo.png width=60 height=40 alt='A photo'>
           <i id=nothing></i></div>",
    )
}

#[test]
fn something_on_a_page_comes_alone() {
    let own = dark();
    let card = turned_of(&own.page, Some("#card")).unwrap();
    let layer = &card.layers.layer;
    assert_eq!(
        (&layer["name"], &layer["w"]),
        (&json!("A card"), &json!(232))
    );
    assert_eq!(
        (&layer["fill"], &layer["radius"]),
        (&json!("#FFFFFF"), &json!(12))
    );
    assert_eq!(card.names(), ["A card", "A card", "With two lines"]);
    assert!(
        card.layers.is_same && card.apart() < 0.08,
        "{}",
        card.apart()
    );
    // It is found by its words too.
    let again = turned_of(&own.page, Some("With two lines")).unwrap();
    assert_eq!(words(&kids(&again.layers.layer)[0]), "With two lines");
}

#[test]
fn something_without_a_ground_gets_the_one_behind_it() {
    let own = dark();
    let bare = turned_of(&own.page, Some("#bare")).unwrap().layers.layer;
    assert_eq!(
        (&bare["fill"], &bare["padding"]),
        (&json!("#101820"), &json!(8))
    );
    // Words and pictures aren't frames, and what is put into a design is.
    let text = turned_of(&own.page, Some("#words")).unwrap().layers.layer;
    assert_eq!(
        (&text["type"], &text["fill"]),
        (&json!("frame"), &json!("#101820"))
    );
    assert_eq!(kids(&text)[0]["fill"], "#FFFFFF");
    let picture = turned_of(&own.page, Some("#picture")).unwrap();
    assert_eq!((picture.own.width, picture.own.height), (120, 80));
    assert_eq!(kids(&picture.layers.layer)[0]["fill"]["paint"], "image");
    assert_eq!(picture.layers.assets.len(), 1);
}

#[test]
fn it_says_so_when_there_is_nothing_to_show() {
    let own = dark();
    let why = |what: &str| turned_of(&own.page, Some(what)).err().unwrap().to_string();
    assert_eq!(why("#nobody"), "nothing on the page fits `#nobody`");
    assert_eq!(
        why("#nothing"),
        "`#nothing` shows nothing that could become a layer"
    );
    // And puts the page back even then.
    let marks = own
        .page
        .run("document.querySelectorAll('[data-zoba]').length");
    assert_eq!(marks.unwrap(), 0);
}

#[test]
fn a_page_is_as_wide_as_what_is_on_it() {
    let site = Site::new(&[(
        "/",
        "<!doctype html><body style='margin:0'><div style='width:900px;height:20px;background:#C8562F'></div>",
    )]);
    let wide = turned_of(&open(site, SMALL).page, None).unwrap();
    let layer = &wide.layers.layer;
    assert_eq!((&layer["name"], &layer["w"]), (&json!("Page"), &json!(900)));
    assert_eq!(wide.layers.title, "");
    assert!(wide.apart() < 0.001);
    // Nobody gets to see what sticks out of a page that can't be moved.
    for held in ["html{overflow-x:clip}", "body{overflow-x:hidden}"] {
        let page = opened(&format!(
            "<style>{held}</style><div style='width:900px;height:20px;background:#C8562F'></div>"
        ));
        let own = turned_of(&page.page, None).unwrap();
        assert_eq!(own.layers.layer["w"], 640, "{held}");
        assert!(own.apart() < 0.001, "{held}");
    }
}
