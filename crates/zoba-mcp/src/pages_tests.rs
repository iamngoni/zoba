//
//  Zoba
//  pages_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for the web pages that are open.

use serde_json::{Value as Json, json};
use zoba_file::Device;
use zoba_web::Site;

use super::*;
use crate::{
    Reply,
    testing::{Asks, HOME, office, pictures},
};

const LONG: Duration = Duration::from_secs(30);

/// A page in one colour, which gets another one when it is clicked, and which
/// is dark for whoever prefers that.
fn colored(color: &str) -> String {
    format!(
        "<!doctype html><title>{color}</title><style>body{{margin:0;height:900px;background:{color}}}\
         @media (prefers-color-scheme: dark){{body{{background:#101010}}}}</style>\
         <body onclick=\"document.body.style.background='#00ff00'\">"
    )
}

fn site() -> Site {
    Site::new(&[("/", &colored("#ff0000")), ("/two", &colored("#0000ff"))])
}

fn web(url: &str) -> Json {
    json!({"id": "web00001", "type": "web", "name": "Site", "url": url, "x": 0, "y": 0, "w": 200,
           "h": 100})
}

/// The colour in the middle of the first picture.
fn middle(reply: &Reply) -> String {
    let own = &pictures(reply)[0];
    own.at(own.w / 2, own.h / 2)
}

fn wanted(address: &str) -> Wanted {
    Wanted {
        address: address.to_owned(),
        screen: screen((200.0, 100.0), Device::Desktop, false).unwrap(),
        scroll: (0.0, 0.0),
    }
}

fn soon() -> Instant {
    Instant::now() + LONG
}

#[test]
fn a_web_layer_shows_its_page_as_it_is() {
    let site = site();
    let (office, design, agent) = office(&[web(&site.at("/"))]);
    let look = || agent.ask("screenshot", json!({"file": HOME, "layers": ["Site"]}));
    let first = look();
    assert_eq!(middle(&first), "#FF0000", "{}", first.words());
    assert_eq!(format!("{:?}", office.desk.pages()), "Pages(1)");
    // Everybody has the same page, and it stays the way it was left.
    let path: Path = "web00001".parse().unwrap();
    let whose = Whose::Layer(design.clone(), path.clone());
    let own = wanted(&site.at("/"));
    let visit = office.desk.pages().visit(&whose, Some(&own), soon());
    let visit = visit.unwrap();
    visit
        .click_at((50.0, 50.0), zoba_web::Button::Left, 1)
        .unwrap();
    drop(visit);
    assert_eq!(middle(&look()), "#00FF00");
    assert_eq!(
        site.asked()
            .iter()
            .filter(|own| own.starts_with("GET / "))
            .count(),
        1
    );
    // It follows its layer.
    agent.run(&format!(
        "update('web00001', {{url: '{}'}})",
        site.at("/two")
    ));
    assert_eq!(middle(&look()), "#0000FF");
    agent.run("update('web00001', {w: 300, zoom: 0.5, scroll: [0, 40]})");
    assert_eq!(middle(&look()), "#0000FF");
    let visit = office.desk.pages().visit(&whose, None, soon()).unwrap();
    let sizes = visit.run("[innerWidth, innerHeight, scrollY]").unwrap();
    assert_eq!(sizes, json!([600, 200, 40]));
    drop(visit);
    // It is gone with the design.
    let who = [agent.author().clone(), Author::User];
    for who in &who {
        office.desk.engine().close(&design, who).unwrap();
    }
    assert_eq!(format!("{:?}", office.desk.pages()), "Pages(0)");
}

#[test]
fn looking_at_something_else_leaves_the_page_alone() {
    let site = site();
    let (office, design, agent) = office(&[web(&site.at("/"))]);
    let look = |more: Json| {
        let mut args = json!({"file": HOME, "layers": ["Site"]});
        for (key, value) in more.as_object().unwrap() {
            args[key] = value.clone();
        }
        agent.ask("screenshot", args)
    };
    assert_eq!(middle(&look(json!({}))), "#FF0000");
    agent.run("setAxes({mode: ['light', 'dark']})");
    let dark = look(json!({"theme": {"mode": "dark"}}));
    assert_eq!(middle(&dark), "#101010", "{}", dark.words());
    assert_eq!(middle(&look(json!({}))), "#FF0000");
    let kinds = |pages: &Pages| -> Vec<bool> {
        let open = pages.open();
        let tabs = open.tabs.iter();
        tabs.map(|tab| matches!(tab.now().whose, Whose::Layer(..)))
            .collect()
    };
    assert_eq!(kinds(office.desk.pages()), [true, false]);
    // A page that was only looked at so far is what the layer gets that is
    // made like that.
    let code = format!(
        "const own = insert(null, {{type: 'web', url: '{}', w: 200, h: 100}}); screenshot(own); own",
        site.at("/two")
    );
    let made = agent.ask("edit", json!({"file": HOME, "code": code}));
    assert_eq!(middle(&made), "#0000FF", "{}", made.words());
    assert_eq!(kinds(office.desk.pages()), [true, false, false]);
    let all = agent.ask("screenshot", json!({"file": HOME}));
    assert!(!all.is_error);
    assert_eq!(kinds(office.desk.pages()), [true, false, true]);
    let asked = site.asked();
    assert_eq!(
        asked
            .iter()
            .filter(|own| own.starts_with("GET /two "))
            .count(),
        1
    );
    // What was there before is shown as it was.
    assert_eq!(
        design
            .now()
            .doc
            .children(&design.now().doc.pages()[0].id.into())
            .len(),
        2
    );
}

#[test]
fn a_page_that_cannot_be_shown_is_told() {
    // Nobody is at a port that was free a moment ago.
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/", port.local_addr().unwrap());
    drop(port);
    let (office, _, agent) = office(&[web(&address)]);
    let look = || agent.ask("screenshot", json!({"file": HOME, "layers": ["Site"]}));
    let start = Instant::now();
    let reply = look();
    let words = reply.words();
    assert!(
        words.contains("These web pages aren't there:\n- web \"Site\" (web00001): "),
        "{words}"
    );
    assert!(
        words.contains(&format!("{address} can't be opened: nothing answers there")),
        "{words}"
    );
    assert_eq!(pictures(&reply).len(), 1, "with its address");
    // It isn't tried again at once.
    assert_eq!(look().words(), words);
    assert!(start.elapsed() < LONG);
    let file = office.at("shot.svg").display().to_string();
    let args = json!({"file": HOME, "layers": ["Site"], "to": file});
    let told = agent.told("export", args);
    assert!(
        told.contains("A web page isn't there. web \"Site\""),
        "{told}"
    );
}

#[test]
fn pages_that_nobody_uses_are_put_away() {
    let site = site();
    let (office, design, agent) = office(&[web(&site.at("/"))]);
    let pages = office.desk.pages();
    let look = || agent.ask("screenshot", json!({"file": HOME, "layers": ["Site"]}));
    look();
    let tab = Arc::clone(&pages.open().tabs[0]);
    assert!(pages.tidy(Instant::now()));
    assert!(!tab.now().is_held);
    assert!(pages.tidy(Instant::now() + TO_REST));
    assert!(tab.now().is_held);
    // It goes on when somebody needs it.
    look();
    assert!(!tab.now().is_held);
    assert!(pages.tidy(Instant::now() + KEPT));
    assert!(tab.now().page.is_none() && tab.now().shown.is_some());
    let (path, own): (Path, _) = ("web00001".parse().unwrap(), wanted(&site.at("/")));
    assert!(pages.shown(&design, &path, &own).is_some());
    let other = wanted(&site.at("/two"));
    assert!(pages.shown(&design, &path, &other).is_none());
    assert_eq!(middle(&look()), "#FF0000");
    // Nobody can want the page of a layer that is gone.
    agent.run("remove('web00001')");
    assert!(pages.tidy(Instant::now()), "but it may come back");
    assert!(!pages.tidy(Instant::now() + KEPT));
    // One that was only looked at goes sooner, and what it looked like stays
    // for a while.
    let glance = Whose::Glance(other.clone());
    pages
        .visit(&glance, Some(&other), soon())
        .unwrap()
        .look()
        .unwrap();
    assert!(pages.tidy(Instant::now() + GLANCED));
    assert!(pages.open().tabs[0].now().page.is_none());
    assert!(pages.shown(&design, &path, &other).is_some());
    assert!(!pages.tidy(Instant::now() + KEPT));
}

#[test]
fn only_so_many_pages_are_open_at_once() {
    let browser = zoba_web::browser();
    let pages = Pages::with_room(Browser::clone(&browser), 2);
    let glance = |color: &str| {
        let own = wanted(&format!("data:text/html,<body bgcolor={color}>"));
        let visit = pages.visit(&Whose::Glance(own.clone()), Some(&own), soon());
        visit.unwrap()
    };
    let live = || {
        let open = pages.open();
        let tabs = open.tabs.iter();
        tabs.map(|tab| tab.now().page.is_some()).collect::<Vec<_>>()
    };
    drop(glance("red"));
    let used = glance("green");
    drop(glance("blue"));
    assert_eq!(live(), [false, true, true]);
    let other = glance("gray");
    assert_eq!(live(), [false, true, false, true]);
    // More are open when all of them are needed.
    drop(glance("black"));
    assert_eq!(live(), [false, true, false, true, true]);
    assert_eq!(used.screen().w, other.screen().w);
}

#[test]
fn agents_have_pages_of_their_own() {
    let site = site();
    let (office, _, agent) = office(&[]);
    let pages = office.desk.pages();
    let whose = |agent: &crate::Agent, name: &str| Whose::Agent {
        by: agent.author().clone(),
        folder: agent.folder().to_owned(),
        name: name.to_owned(),
    };
    let open = |whose: &Whose| pages.visit(whose, None, soon()).unwrap();
    let own = open(&whose(&agent, "page"));
    own.go(&site.at("/"), LONG).unwrap();
    // It is nobody's layer, so there is nothing to show.
    own.look().unwrap();
    assert_eq!(pages.count(), 0);
    let other = open(&whose(&agent, "docs"));
    assert!(*own != *other);
    drop(other);
    let page = own.page.clone();
    // Somebody else with the same name has pages of their own, for as long as
    // the first one is there.
    let second = office.agent("Claude");
    let theirs = open(&whose(&second, "page"));
    assert!(*theirs != page);
    drop((own, theirs));
    drop(agent);
    let third = office.agent("Claude");
    assert!(*open(&whose(&third, "page")) == page);
    let codex = office.agent("Codex");
    assert!(*open(&whose(&codex, "docs")) != page);
    assert_eq!(pages.open().tabs.len(), 4);
}

#[test]
fn one_at_a_time_does_something_with_a_page() {
    let tab = Arc::new(Tab::new(Whose::Glance(wanted("data:text/html,"))));
    let first = Taken::at_once(&tab).unwrap();
    assert!(Taken::at_once(&tab).is_none());
    let short = Instant::now() + Duration::from_millis(30);
    assert!(Taken::wait(&tab, short).is_none());
    thread::scope(|scope| {
        let next = scope.spawn(|| Taken::wait(&tab, soon()).is_some());
        drop(first);
        assert!(next.join().unwrap());
    });
    assert!(Taken::at_once(&tab).is_some());
}

#[test]
fn a_page_that_ended_is_opened_again() {
    let site = site();
    let (office, _, agent) = office(&[web(&site.at("/"))]);
    let look = || agent.ask("screenshot", json!({"file": HOME, "layers": ["Site"]}));
    assert_eq!(middle(&look()), "#FF0000");
    let tab = Arc::clone(&office.desk.pages().open().tabs[0]);
    let page = tab.now().page.clone().unwrap();
    page.command("Page.crash", json!({})).unwrap_err();
    assert_eq!(middle(&look()), "#FF0000");
    assert!(tab.now().page.clone().unwrap() != page);
}
