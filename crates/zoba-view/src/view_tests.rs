//
//  Zoba
//  view_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for views, and what they take over from the one before.

use std::{
    sync::{Mutex, mpsc},
    thread,
};

use proptest::prelude::*;
use serde_json::json;
use zoba_doc::{
    At,
    testing::{design, edits, map, path, play},
};
use zoba_draw::{FontSource, Fonts, Stock, Supply};

use super::*;
use crate::testing::{added, changed, page, screen, studio, view};

fn id(text: &str) -> Id {
    text.parse().unwrap()
}

#[test]
fn only_what_changed_is_laid_out_again() {
    let views = Views::new(&studio());
    let doc = design(&[screen("screen01", 0.0), screen("screen02", 300.0)]);
    let first = views.of(&doc);
    assert!(!first.is_ready(id("screen01")));
    let before = first.page(page());
    assert!(first.is_ready(id("screen01")) && first.is_ready(id("n0ne0001")));
    assert!(
        Arc::ptr_eq(&first, &views.of(&doc.clone())),
        "nothing changed"
    );
    let moved = changed(&doc, |draft| {
        draft.update(&path("carden02"), &map(&json!({"x": 30})))
    });
    let second = views.of(&moved);
    assert!(second.is_ready(id("screen01")));
    assert!(!second.is_ready(id("screen02")));
    let after = second.page(page());
    assert!(Arc::ptr_eq(&before[0], &after[0]));
    assert!(!Arc::ptr_eq(&before[1], &after[1]));
    let card = after[1].find(&path("carden02")).unwrap();
    assert_eq!(card.bounds().x, 330.0);
    assert_eq!(second.doc(), &moved);
}

#[test]
fn a_component_or_variable_matters_wherever_it_is_used() {
    let views = Views::new(&studio());
    let mut doc = changed(&design(&[]), |draft| {
        draft.set_vars(&map(&json!({"ink": "#17231F"}))).map(drop)
    });
    for layer in [
        json!({"id": "card0001", "type": "frame", "component": true, "w": 50, "h": 50,
               "fill": "$ink"}),
        json!({"id": "screen01", "type": "frame", "x": 100, "children": [
            {"id": "useca001", "type": "use", "of": "card0001"},
        ]}),
        screen("screen02", 300.0),
    ] {
        doc = added(&doc, &layer);
    }
    let all = [id("card0001"), id("screen01"), id("screen02")];
    drop(views.of(&doc).tops(&all));
    let wider = changed(&doc, |draft| {
        draft.update(&path("card0001"), &map(&json!({"w": 80})))
    });
    let view = views.of(&wider);
    assert_eq!(all.map(|top| view.is_ready(top)), [false, false, true]);
    let used = view.holder(&path("useca001")).unwrap();
    assert_eq!(used.find(&path("useca001")).unwrap().bounds().w, 80.0);
    drop(view.tops(&all));
    let lighter = changed(&wider, |draft| {
        draft.set_vars(&map(&json!({"ink": "#999999"}))).map(drop)
    });
    let view = views.of(&lighter);
    assert_eq!(all.map(|top| view.is_ready(top)), [false, false, true]);
    assert!(view.holder(&path("n0ne0001")).is_none());
}

#[test]
fn what_is_hidden_is_left_out() {
    let views = Views::new(&studio());
    let doc = design(&[
        json!({"id": "hidden01", "type": "rect", "w": 5, "h": 5, "hidden": true}),
        screen("screen01", 0.0),
    ]);
    let first = views.of(&doc);
    assert_eq!(first.page(page()).len(), 1);
    assert!(first.top(id("hidden01")).is_none());
    let more = added(
        &doc,
        &json!({"id": "rect0001", "type": "rect", "w": 5, "h": 5}),
    );
    let second = views.of(&more);
    assert!(second.is_ready(id("hidden01")), "it is known to be hidden");
    let shown = changed(&more, |draft| {
        draft.update(&path("hidden01"), &map(&json!({"hidden": null})))
    });
    assert_eq!(views.of(&shown).page(page()).len(), 3);
}

#[test]
fn a_branch_goes_its_own_way() {
    let views = Views::new(&studio());
    let doc = design(&[screen("screen01", 0.0)]);
    let first = views.of(&doc);
    drop(first.page(page()));
    let branch = views.branch();
    let draft = added(&doc, &screen("screen02", 300.0));
    let tried = branch.of(&draft);
    assert!(tried.is_ready(id("screen01")) && !tried.is_ready(id("screen02")));
    assert_eq!(tried.page(page()).len(), 2);
    assert!(Arc::ptr_eq(&views.of(&doc), &first));
}

#[test]
fn a_library_that_changes_matters_to_whoever_uses_it() {
    let kit = |w: u32| {
        Arc::new(design(&[
            json!({"id": "butt0n01", "type": "frame", "component": true, "w": w, "h": 20}),
        ]))
    };
    let links = |w: u32| Arc::new([("kit".into(), kit(w))].into());
    let mut doc = changed(&design(&[screen("screen01", 200.0)]), |draft| {
        draft.add_library("kit", "kit.zob").map(drop)
    });
    let views = Views::new(&studio());
    doc.link(links(40));
    doc = added(
        &doc,
        &json!({"id": "useca001", "type": "use", "of": "kit:butt0n01"}),
    );
    let width = |view: &View| view.top(id("useca001")).unwrap().node.rect.w;
    let first = views.of(&doc);
    assert_eq!(width(&first), 40.0);
    // The same designs behind them, told again.
    let same = Arc::new(doc.linked().clone());
    doc.link(same);
    assert!(Arc::ptr_eq(&views.of(&doc), &first));
    doc.link(links(90));
    assert_eq!(width(&views.of(&doc)), 90.0);
}

/// Fonts that arrive when a test says so.
struct Slow(Mutex<Vec<String>>);

impl FontSource for Slow {
    fn family(&self, name: &str) -> Supply {
        if name.starts_with("Slow") {
            self.0.lock().unwrap().push(name.to_owned());
            Supply::Coming
        } else {
            Supply::Unknown
        }
    }
}

#[test]
fn a_picture_waits_for_its_own_fonts_only() {
    let stock = Stock {
        fonts: Fonts::new(Slow(Mutex::default())),
        ..Stock::default()
    };
    let studio = Studio::with(stock.clone()).unwrap();
    let text =
        |id: &str, font: &str| json!({"id": id, "type": "text", "text": "Rent", "font": font});
    let views = Views::new(&studio);
    let doc = design(&[
        text("t1tle001", "Slow One"),
        text("t1tle002", "Slow Two"),
        text("t1tle003", "Inter"),
    ]);
    let most = Duration::from_secs(20);
    let start = Instant::now();
    drop(views.of(&doc).page(page()));
    drop(views.settled(&doc, &[id("t1tle003")], most));
    assert!(
        start.elapsed() < Duration::from_secs(5),
        "nothing to wait for"
    );
    let (ready, go) = mpsc::channel::<()>();
    let fonts = stock.fonts.clone();
    let arrives = thread::spawn(move || {
        go.recv().unwrap();
        thread::sleep(Duration::from_millis(50));
        fonts.give_up("Slow One");
    });
    ready.send(()).unwrap();
    let before = studio.laid_out();
    let view = views.settled(&doc, &[id("t1tle001")], most);
    arrives.join().unwrap();
    assert!(!stock.fonts.is_coming(["Slow One"]) && stock.fonts.is_coming(["x, Slow Two"]));
    assert!(
        studio.laid_out() > before,
        "it is set again in the font it got"
    );
    assert!(view.is_ready(id("t1tle001")));
    // One that never comes is done without.
    let view = views.settled(&doc, &[id("t1tle002")], Duration::from_millis(30));
    assert!(view.is_ready(id("t1tle002")));
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 64,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0x20C2),
        ..ProptestConfig::default()
    })]

    /// However a design was changed, what was taken over looks exactly like
    /// what is laid out from nothing.
    #[test]
    fn taking_over_never_shows_something_old(all in edits(12)) {
        let studio = studio();
        let views = Views::new(&studio);
        let mut doc = design(&[
            screen("screen01", 0.0),
            json!({"id": "c0mp0001", "type": "frame", "component": true, "x": 300, "children": [
                {"id": "label001", "type": "text", "text": "Pay"},
            ]}),
            json!({"id": "screen03", "type": "frame", "x": 600, "children": [
                {"id": "useca001", "type": "use", "of": "c0mp0001"},
            ]}),
        ]);
        for (at, edit) in all.iter().enumerate() {
            if let Some((next, _)) = play(&doc, edit, at as u64 + 500) {
                doc = next;
            }
            let fresh = Views::new(&studio).of(&doc);
            let kept = views.of(&doc);
            for page in doc.pages() {
                let nodes = |view: &View| -> Vec<_> {
                    view.page(page.id).iter().map(|laid| laid.node.clone()).collect()
                };
                prop_assert_eq!(nodes(&kept), nodes(&fresh));
            }
        }
    }
}

#[test]
fn a_page_is_drawn_from_the_bottom_up() {
    let view = view(&[screen("screen01", 0.0), screen("screen02", 300.0)]);
    let more = changed(view.doc(), |draft| {
        let layer = json!({"id": "rect0001", "type": "rect", "w": 5, "h": 5});
        let page = path("page0001");
        draft.insert_json(&page, At::Start, &layer).map(drop)
    });
    let order: Vec<String> = Views::new(view.studio())
        .of(&more)
        .page(page())
        .iter()
        .map(|laid| laid.node.path.to_string())
        .collect();
    assert_eq!(order, ["rect0001", "screen01", "screen02"]);
}

#[test]
fn a_screen_that_moves_is_not_laid_out_again() {
    let mut turned = screen("scrnBBBB", 240.0);
    turned["rotate"] = json!(12);
    let group = json!({"id": "groupAAA", "type": "group", "x": 500, "children": [
        {"id": "dotAAAAA", "type": "ellipse", "x": -20, "y": 30, "w": 9, "h": 9},
    ]});
    let doc = design(&[screen("scrnAAAA", 0.0), turned, group]);
    let views = Views::new(&studio());
    let before = views.of(&doc);
    assert_eq!(before.page(page()).len(), 3);
    let moved = changed(&doc, |draft| {
        for id in ["scrnAAAA", "scrnBBBB", "groupAAA"] {
            let place = json!({"x": 31.5, "y": -7});
            draft.update(&path(id), place.as_object().unwrap())?;
        }
        Ok(())
    });
    let after = views.of(&moved);
    // Nobody had to lay anything out.
    let tops = moved.children(&page().into());
    assert!(tops.iter().all(|id| after.is_ready(*id)));
    let fresh = Views::new(&studio()).of(&moved);
    for (kept, laid) in after.page(page()).iter().zip(fresh.page(page())) {
        assert_eq!(kept.node, laid.node);
        let (kept, laid) = (kept.reach, laid.reach);
        assert!((kept.x - laid.x).abs() < 1e-3 && (kept.bottom() - laid.bottom()).abs() < 1e-3);
    }
}

/// A dark and a light rectangle, one of which says what it is seen in.
fn themed() -> Document {
    changed(&design(&[]), |draft| {
        draft.set_axes(&map(
            &json!({"mode": ["light", "dark"], "density": ["cosy"]}),
        ))?;
        let paper = json!({"paper": {"light": "#FFFFFF", "dark": "#111111"}});
        draft.set_vars(&map(&paper))?;
        for (id, theme) in [
            ("free0000", json!({})),
            ("fixed000", json!({"mode": "light"})),
        ] {
            let layer = json!({"id": id, "type": "rect", "w": 5, "h": 5, "fill": "$paper",
                               "theme": theme});
            draft.insert_json(&path("page0001"), At::End, &layer)?;
        }
        Ok(())
    })
}

#[test]
fn a_design_can_be_seen_in_another_theme_without_changing_it() {
    let doc = themed();
    let mut views = Views::new(&studio());
    let colors = |view: &View| -> Vec<String> {
        let tops = view.page(page());
        let fills = tops.iter().map(|laid| format!("{:?}", laid.node.fills));
        fills.collect()
    };
    let light = views.of(&doc);
    let [free, fixed] = &colors(&light)[..] else {
        panic!("two rectangles");
    };
    assert_eq!(free, fixed);
    let dark = Theme::default().with(&Theme([("mode".into(), "dark".into())].into()));
    views.see_in(dark.clone());
    let seen = views.of(&doc);
    assert_eq!(seen.theme(), &dark);
    assert_eq!(seen.doc(), &doc, "the design is the same");
    let [now, still] = &colors(&seen)[..] else {
        panic!("two rectangles");
    };
    assert_ne!(now, free);
    assert_eq!(still, fixed, "it says itself what it is seen in");
    assert!(Arc::ptr_eq(&seen, &views.branch().of(&doc)));
    // One that isn't there changes nothing.
    views.see_in(Theme(
        [
            ("mode".into(), "dusk".into()),
            ("size".into(), "big".into()),
        ]
        .into(),
    ));
    assert_eq!(colors(&views.of(&doc)), colors(&light));
    views.see_in(Theme::default());
    assert_eq!(colors(&views.of(&doc)), colors(&light));
}
