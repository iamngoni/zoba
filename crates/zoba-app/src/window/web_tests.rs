//
//  Zoba
//  web_tests.rs
//
//  Created by Ngonidzashe Mangudya on 26/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use serde_json::json;
use zoba_mcp::name_of;
use zoba_web::Site;

use super::*;
use crate::{
    importer::Choice,
    look::Wanted,
    shots::Shot,
    testing::{COMMAND, rect},
};

const PAGE: &str = "<!doctype html><meta name=viewport content='width=device-width'>
    <title>Rent</title><style>body{margin:0;font:16px/24px Arial}
    header{background:#1D3B33;color:#fff;padding:40px}p{margin:24px 40px}</style>
    <header><h1>Rent, sorted.</h1></header><p>Everybody pays their part.</p>
    <div style='height:3000px;background:#DFF2EC'></div>";

fn order(from: &str, on: &[On]) -> Order {
    Order {
        from: from.to_owned(),
        choice: Choice {
            on: on.to_vec(),
            is_dark: false,
        },
    }
}

/// Asks for a page, and does something else before it comes.
fn ask(
    shot: &mut Shot,
    order: &Order,
    then: impl FnOnce(&mut Shell, &mut Window, &mut Context<Shell>),
) {
    shot.with(|shell, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.import_page(order, window, cx);
            then(shell, window, cx);
        });
    });
    shot.settle();
}

fn bring(shot: &mut Shot, order: &Order) {
    ask(shot, order, |_, _, _| {});
}

fn titles(shot: &mut Shot) -> Vec<String> {
    shot.with(|shell, _, cx| shell.read(cx).titles(cx))
}

fn front(shot: &mut Shot) -> Option<usize> {
    shot.with(|shell, _, cx| shell.read(cx).front())
}

/// The names of what is on the page, the lowest first.
fn names(shot: &mut Shot) -> Vec<String> {
    let doc = shot.doc();
    let page = doc.pages()[0].id;
    let tops = doc.children(&page.into()).iter();
    let layers = tops.filter_map(|id| doc.layer(*id));
    let names = layers.map(|own| doc.title(own).unwrap_or_default().into_owned());
    names.collect()
}

#[test]
fn a_page_from_the_start_screen_becomes_a_design() {
    let site = Site::new(&[("/", PAGE)]);
    let mut shot = Shot::new(Wanted::Dark, (1440.0, 900.0));
    let name = name_of(&site.at("/"));
    bring(&mut shot, &order(&site.at("/"), &[On::Desktop]));
    assert_eq!(titles(&mut shot), [format!("{name}.zob")]);
    let file = shot.room.desk.engine().places().designs.clone();
    assert!(file.join(format!("{name}.zob")).is_file());
    assert_eq!(names(&mut shot), std::slice::from_ref(&name));
    assert_eq!(shot.label("message"), format!("{name} is in."));
    assert!(!shot.has("message/offer"));
    shot.take("import-done");
    // It is selected, and seen from its top.
    assert_eq!(shot.picked().len(), 1);
    let seen = shot.board();
    let seen = shot.with(|_, _, cx| seen.read(cx).seen());
    assert!(seen.y < 0.0 && seen.y > -200.0, "{seen:?}");
    assert!(seen.x < 0.0 && seen.right() > 1440.0, "{seen:?}");
    // A second one has a name of its own.
    shot.with(|shell, window, cx| {
        shell.update(cx, |shell, cx| shell.turn_home(window, cx));
    });
    bring(&mut shot, &order(&site.at("/"), &[On::Phone]));
    assert_eq!(
        titles(&mut shot),
        [format!("{name}.zob"), format!("{name} 2.zob")]
    );
    assert_eq!(front(&mut shot), Some(1));
}

#[test]
fn screens_go_beside_those_that_are_there() {
    let site = Site::new(&[("/", PAGE)]);
    let mut shot = Shot::with_design(&[
        json!({"id": "home1234", "type": "frame", "name": "Home", "w": 402, "h": 874,
            "fill": "#FFFFFF", "children": [rect("one00000", 0.0, 0.0, 50.0, 50.0)]}),
    ]);
    let name = name_of(&site.at("/"));
    bring(&mut shot, &order(&site.at("/"), &[On::Desktop, On::Phone]));
    assert_eq!(titles(&mut shot), ["home.zob"]);
    let own = [
        "Home".to_owned(),
        format!("{name} desktop"),
        format!("{name} phone"),
    ];
    assert_eq!(names(&mut shot), own);
    let new = shot.picked();
    assert_eq!(new.len(), 2);
    let place = |shot: &mut Shot, layer: &str| {
        let keys = shot.keys(layer);
        (keys["x"].clone(), keys["w"].clone())
    };
    assert_eq!(place(&mut shot, &new[0]), (json!(502), json!(1440)));
    assert_eq!(place(&mut shot, &new[1]), (json!(2042), json!(402)));
    // All of it is one step to take back.
    shot.press("cmd-z");
    assert_eq!(names(&mut shot), ["Home"]);
}

#[test]
fn whoever_goes_on_working_isnt_disturbed() {
    let site = Site::new(&[("/", PAGE)]);
    let mut shot = Shot::with_design(&[rect("one00000", 0.0, 0.0, 50.0, 50.0)]);
    let name = name_of(&site.at("/"));
    let wanted = order(&site.at("/"), &[On::Phone]);
    ask(&mut shot, &wanted, |shell, _, cx| {
        let board = shell.board().unwrap().clone();
        board.update(cx, |board, cx| {
            board.with(cx, |hand| {
                hand.pick(vec![zoba_doc::testing::path("one00000")]);
            });
        });
    });
    // It is there, and they see what they saw.
    assert_eq!(names(&mut shot).len(), 2);
    assert_eq!(shot.picked(), ["one00000"]);
    assert_eq!(shot.label("message"), format!("{name} is in."));
    shot.click("message/offer");
    assert_ne!(shot.picked(), ["one00000"]);
    assert_eq!(shot.picked().len(), 1);
    // The design it was for may be closed by then, and it gets its own.
    ask(&mut shot, &wanted, |shell, window, cx| {
        shell.close(0, window, cx);
        shell.new_design(window, cx);
    });
    let own = ["Untitled.zob".to_owned(), format!("{name}.zob")];
    assert_eq!(titles(&mut shot), own);
    assert_eq!(front(&mut shot), Some(0));
    shot.click("message/offer");
    assert_eq!(front(&mut shot), Some(1));
    assert_eq!(names(&mut shot), [name]);
}

#[test]
fn somebody_may_change_their_mind() {
    let site = Site::new(&[("/", PAGE)]);
    let mut shot = Shot::with_design(&[rect("one00000", 0.0, 0.0, 50.0, 50.0)]);
    let name = name_of(&site.at("/"));
    let wanted = order(&site.at("/"), &[On::Phone]);
    let mut said = String::new();
    ask(&mut shot, &wanted, |shell, _, cx| {
        said = shell.going.last().unwrap().words.to_string();
        shell.stop_going(cx);
    });
    assert_eq!(said, format!("Opening {name}…"));
    assert_eq!(names(&mut shot).len(), 1);
    assert!(!shot.has("message"));
}

#[test]
fn what_goes_on_is_said_until_it_is_over() {
    let mut shot = Shot::with_design(&[rect("one00000", 0.0, 0.0, 50.0, 50.0)]);
    shot.with(|shell, _, cx| {
        shell.update(cx, |shell, _| {
            for (number, words) in [(1, "Opening a.dev…"), (2, "Opening b.dev…")] {
                shell.going.push(Going {
                    number,
                    words: words.into(),
                    _work: Task::ready(()),
                });
            }
        });
    });
    assert_eq!(shot.label("message"), "Opening b.dev…");
    // What is said for a moment comes first.
    shot.with(|shell, _, cx| {
        shell.update(cx, |shell, cx| {
            shell.go_on(1, "Making layers of a.dev…".to_owned(), cx);
            shell.go_on(3, "Nobody".to_owned(), cx);
            shell.say("Copied.", false, cx);
        });
    });
    assert_eq!(shot.label("message"), "Copied.");
    shot.cx.advance_clock(super::super::READ);
    shot.settle();
    shot.take("import-going");
    assert_eq!(shot.label("message"), "Opening b.dev…");
    shot.click("message/stop");
    assert_eq!(shot.label("message"), "Making layers of a.dev…");
    shot.with(|shell, _, cx| shell.update(cx, |shell, cx| shell.finish(1, cx)));
    assert!(!shot.has("message"));
}

#[test]
fn a_page_that_doesnt_come_says_why() {
    let mut shot = Shot::blind();
    // Nobody has this port once the one who had it has gone.
    let own = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let nobody = format!("localhost:{}", own.local_addr().unwrap().port());
    drop(own);
    bring(&mut shot, &order(&nobody, &On::ALL));
    assert_eq!(
        shot.label("message"),
        format!("Zoba can't open {nobody}: nothing answers there. Is its server running?")
    );
    assert_eq!(titles(&mut shot), Vec::<String>::new());
    let designs = shot.room.desk.engine().places().designs.clone();
    let made = std::fs::read_dir(designs).map_or(0, Iterator::count);
    assert_eq!(made, 0, "there is no design without anything in it");
    // Without a screen there is nothing to do.
    bring(&mut shot, &order(&nobody, &[]));
    shot.with(|shell, _, cx| assert!(shell.read(cx).going.is_empty()));
}

#[test]
fn pages_on_this_computer_open_like_any_file() {
    let mut shot = Shot::blind();
    let site = shot.room.folder.join("my site");
    std::fs::create_dir(&site).unwrap();
    std::fs::write(site.join("index.html"), PAGE).unwrap();
    shot.with(|shell, window, cx| {
        shell.update(cx, |shell, cx| {
            shell.open(vec![site.join("index.html")], window, cx);
        });
    });
    shot.settle();
    assert_eq!(titles(&mut shot), ["my site.zob"]);
    assert_eq!(names(&mut shot), ["my site"]);
}

#[test]
fn the_card_brings_a_page_in() {
    let site = Site::new(&[("/", PAGE)]);
    let mut shot = Shot::blind();
    shot.settle();
    shot.click("home/page");
    shot.write(&site.at("/"));
    shot.click_with("import/go", COMMAND);
    shot.settle();
    let name = name_of(&site.at("/"));
    assert_eq!(titles(&mut shot), [format!("{name}.zob")]);
    // The same page is only a press away the next time.
    shot.with(|shell, window, cx| {
        shell.update(cx, |shell, cx| shell.open_import(window, cx));
    });
    shot.press("enter");
    shot.settle();
    assert_eq!(names(&mut shot).len(), 2);
}

#[test]
fn it_says_what_looks_different() {
    let came = |notes: &[&str], lost: Vec<(On, CantTurn)>| Came {
        screens: Vec::new(),
        notes: notes.iter().map(|own| (*own).to_owned()).collect(),
        lost,
    };
    let font = "the font sohne isn't here: Inter stands in";
    let words = |notes: &[&str]| came(notes, Vec::new()).words("a.dev");
    assert_eq!(words(&[]), "a.dev is in.");
    assert_eq!(
        words(&[font]),
        "a.dev is in. The font sohne isn't here: Inter stands in."
    );
    assert!(words(&[font, "b"]).ends_with("And one more thing looks a little different."));
    assert!(words(&[font, "b", "c"]).ends_with("And 2 more things look a little different."));
    let gone = CantTurn::Read(CantBrowse::Gone.into());
    assert_eq!(
        came(&[], vec![(On::Phone, gone)]).words("a.dev"),
        "a.dev is in. But not as on a phone: The page has gone, because its browser ended or \
         closed it."
    );
}
