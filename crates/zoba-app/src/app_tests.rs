//
//  Zoba
//  app_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use std::{fs, sync::Arc};

use gpui_kit::{HeadlessAppContext, WindowAppearance};
use zoba_draw::Fonts;

use super::*;
use crate::{
    assets::Shelf,
    testing::{Room, change, claude, rect},
    ui::swatch::Swatches,
};

/// Zoba without a screen.
struct Run {
    cx: HeadlessAppContext,
    room: Room,
    tell: UnboundedSender<News>,
}

impl Run {
    fn new() -> Self {
        let room = Room::new();
        let mut cx = HeadlessAppContext::with_platform(
            crate::testing::text_system(),
            Arc::new(Shelf::new(Fonts::default())),
            gpui_kit::platform::current_headless_renderer,
        );
        let (tell, told) = news();
        let (desk, own) = (room.desk.clone(), tell.clone());
        cx.update(|cx| {
            gpui_kit::init(cx);
            crate::ui::init(cx);
            crate::keys::init(cx);
            look::wear(look::Wanted::Dark, WindowAppearance::Light, cx);
            cx.set_global(Swatches::new(desk.studio().stock()));
            settings::open(desk.engine().places().data.join("settings.json"), cx);
            start(&desk, None, Drawn::Blind, (own, told), cx);
        });
        Self { cx, room, tell }
    }

    fn settle(&mut self) {
        // What was put off is done at the end of an update, and this is one.
        let own = self.cx.update(|cx| cx.to_async());
        own.update(|_| {});
        for _ in 0..3 {
            self.cx.run_until_parked();
            self.cx.advance_clock(Duration::from_millis(500));
        }
        self.cx.run_until_parked();
    }

    fn tell(&mut self, news: News) {
        self.tell.unbounded_send(news).unwrap();
        self.settle();
    }

    fn window(&mut self) -> Option<AnyWindowHandle> {
        self.cx.update(|cx| match &cx.global::<Zoba>().place {
            Place::Open(handle, _) => Some(*handle),
            _ => None,
        })
    }

    /// The names of the tabs, and which one is in front.
    fn tabs(&mut self) -> (Vec<String>, Option<usize>) {
        self.cx.update(|cx| match &cx.global::<Zoba>().place {
            Place::Open(_, shell) => {
                let shell = shell.read(cx);
                (shell.titles(cx), shell.front())
            }
            _ => (Vec::new(), None),
        })
    }

    fn close(&mut self) {
        let window = self.window().unwrap();
        self.cx
            .update_window(window, |_, window, cx| {
                let shell = match &cx.global::<Zoba>().place {
                    Place::Open(_, shell) => shell.clone(),
                    _ => unreachable!(),
                };
                shell.update(cx, Shell::leave);
                cx.global_mut::<Zoba>().place = Place::Closed;
                window.remove_window();
            })
            .unwrap();
        self.settle();
    }
}

#[test]
fn files_open_the_window() {
    let mut run = Run::new();
    assert!(run.window().is_none());
    run.room.add("first.zob", &[]);
    run.room.add("second.zob", &[]);
    let paths = ["first.zob", "second.zob"].map(|name| run.room.folder.join(name));
    run.tell(News::Open(paths.to_vec()));
    let both = vec!["first.zob".to_owned(), "second.zob".to_owned()];
    assert_eq!(run.tabs(), (both, Some(1)));
    // One that is there already is only shown.
    run.tell(News::Open(vec![paths[0].clone()]));
    assert_eq!(run.tabs().1, Some(0));
}

#[test]
fn the_window_comes_back_as_it_was() {
    let mut run = Run::new();
    for name in ["first.zob", "second.zob", "third.zob"] {
        run.room.add(name, &[]);
        let path = run.room.folder.join(name);
        run.tell(News::Open(vec![path]));
    }
    run.cx.update(|cx| {
        with_window(cx, |shell, window, cx| shell.turn_to(1, window, cx));
    });
    run.settle();
    run.close();
    assert!(run.window().is_none());
    // One of them went away meanwhile.
    fs::remove_file(run.room.folder.join("third.zob")).unwrap();
    run.tell(News::Show);
    let both = vec!["first.zob".to_owned(), "second.zob".to_owned()];
    assert_eq!(run.tabs(), (both, Some(1)));
    // Files that are opened come after those, and in front.
    run.close();
    run.room.add("fourth.zob", &[]);
    let path = run.room.folder.join("fourth.zob");
    run.cx.update(|cx| open(true, vec![path], cx));
    run.settle();
    assert_eq!((run.tabs().0.len(), run.tabs().1), (3, Some(2)));
}

#[test]
fn what_agents_begin_with_is_shown_on_the_start_screen() {
    let mut run = Run::new();
    run.tell(News::Show);
    assert_eq!(run.tabs(), (Vec::new(), None));
    let engine = run.room.desk.engine().clone();
    let path = run.room.folder.join("drawn.zob");
    let design = engine.create(&path, None, &claude()).unwrap();
    run.settle();
    assert_eq!(run.tabs().0, ["drawn.zob"]);
    // It stays when the agent goes.
    engine.close(&design, &claude()).unwrap();
    run.settle();
    assert_eq!(engine.designs(), [design]);
    // The next one doesn't take its place.
    let path = run.room.folder.join("other.zob");
    engine.create(&path, None, &claude()).unwrap();
    run.settle();
    assert_eq!(run.tabs().0, ["drawn.zob"]);
}

#[test]
fn a_design_is_shown_once_when_who_made_it_left_at_once() {
    for is_opened in [false, true] {
        let mut run = Run::new();
        run.tell(News::Show);
        let engine = run.room.desk.engine().clone();
        let path = run.room.folder.join("drawn.zob");
        let gone = engine.create(&path, None, &claude()).unwrap();
        // The window hears of it only after this.
        engine.close(&gone, &claude()).unwrap();
        assert_eq!(engine.designs(), []);
        if is_opened {
            run.tell(News::Open(vec![path.clone()]));
        }
        run.settle();
        assert_eq!(run.tabs(), (vec!["drawn.zob".to_owned()], Some(0)));
        let shown = run.cx.update(|cx| {
            let Place::Open(_, shell) = &cx.global::<Zoba>().place else {
                unreachable!()
            };
            shell.read(cx).board().unwrap().read(cx).design().clone()
        });
        assert_ne!(shown, gone);
        assert_eq!(engine.designs(), [shown]);
        run.tell(News::Open(vec![path]));
        assert_eq!(run.tabs().0.len(), 1);
    }
}

#[test]
fn what_is_new_waits_until_somebody_sees_the_window() {
    let mut run = Run::new();
    let ran = |run: &mut Run| run.cx.update(|cx| settings::of(cx).updates.ran);
    let has_news = |run: &mut Run| {
        run.cx.update(|cx| {
            let Place::Open(_, shell) = &cx.global::<Zoba>().place else {
                unreachable!()
            };
            shell.read(cx).has_news(cx)
        })
    };
    run.cx.update(|cx| {
        settings::change(cx, |kept| kept.updates.ran = Some("0.0.1".to_owned()));
        // An agent starts it.
        open(false, Vec::new(), cx);
        updates::greet(false, cx);
    });
    run.settle();
    assert!(!has_news(&mut run));
    assert_eq!(ran(&mut run).as_deref(), Some("0.0.1"));
    // Somebody comes to see what it did.
    run.cx
        .update(|cx| with_window(cx, |_, window, _| window.activate_window()));
    run.settle();
    assert!(has_news(&mut run));
    let own = zoba_update::Version::OWN.to_string();
    assert_eq!(ran(&mut run), Some(own));
}

#[test]
fn what_happens_reaches_the_window() {
    let mut run = Run::new();
    let design = run
        .room
        .add("home.zob", &[rect("one00000", 0.0, 0.0, 50.0, 50.0)]);
    run.tell(News::Open(vec![design.path()]));
    change(
        &design,
        &claude(),
        "one00000",
        &serde_json::json!({"x": 70}),
    );
    run.settle();
    let x = run.cx.update(|cx| {
        let Place::Open(_, shell) = &cx.global::<Zoba>().place else {
            unreachable!()
        };
        let board = shell.read(cx).board().unwrap().read(cx);
        let id = zoba_doc::testing::id("one00000");
        board.hand().view().top(id).unwrap().node.rect.x
    });
    assert!((x - 70.0).abs() < 1e-9);
    // Time and fonts go on by themselves.
    run.tell(News::Fonts);
    run.cx.advance_clock(TICK);
    run.settle();
}

#[test]
fn actions_work_without_a_window() {
    let mut run = Run::new();
    run.cx.update(|cx| cx.dispatch_action(&NewDesign));
    run.settle();
    assert_eq!(run.tabs().0, ["Untitled.zob"]);
    let engine = run.room.desk.engine().clone();
    assert_eq!(engine.designs().len(), 1);
    run.cx.update(leave);
    assert_eq!(engine.designs(), []);
    let kept = settings::Settings::read(&engine.places().data.join("settings.json"));
    assert_eq!(kept.open, [engine.places().designs.join("Untitled.zob")]);
}

#[test]
fn it_opens_where_it_was_if_that_can_be_seen() {
    let mut run = Run::new();
    let mut place = |own: [f32; 4]| {
        run.cx.update(|cx| {
            settings::change(cx, |kept| kept.window = Some(own));
            let own = bounds(cx);
            [own.origin.x, own.origin.y, own.size.width, own.size.height].map(f32::from)
        })
    };
    assert_eq!(
        place([50.0, 60.0, 1000.0, 700.0]),
        [50.0, 60.0, 1000.0, 700.0]
    );
    // On a screen that isn't there any more.
    let [x, _, w, h] = place([9000.0, 60.0, 1000.0, 700.0]);
    assert!(x < 9000.0);
    assert_eq!((w, h), SIZE);
}
