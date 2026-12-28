//
//  Zoba
//  shots.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Pictures of the window, drawn without a screen. They are written to a
//! folder when `ZOBA_SHOTS` names one, so that somebody can look at them.

use std::{path::PathBuf, sync::Arc, time::Duration};

use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Bounds, ElementId, Entity, HeadlessAppContext,
    Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, Role,
    TestAppContext, VisualTestContext, Window, WindowAppearance, point, px, size,
    test::{ElementSnapshot, TestQueryExt as _, TestWindowExt as _},
};
use image::RgbaImage;
use serde_json::{Value as Json, json};
use zoba_doc::{Document, NewComment, testing::path};
use zoba_draw::Fonts;
use zoba_engine::{Design, Edit};
use zoba_file::{Id, Reply};
use zoba_hand::{Hand, YOU};

use crate::{
    assets::Shelf,
    board::Board,
    keys,
    look::{self, Wanted},
    settings,
    testing::{Room, claude, rect},
    ui::swatch::Swatches,
    window::{Drawn, Shell},
};

/// A window that nobody sees.
pub(crate) struct Shot {
    pub cx: HeadlessAppContext,
    pub window: AnyWindowHandle,
    pub shell: Entity<Shell>,
    pub room: Room,
}

/// Everything the window needs before it opens.
pub(crate) fn prepare(room: &Room, wanted: Wanted, cx: &mut App) {
    gpui_kit::init(cx);
    crate::ui::init(cx);
    keys::init(cx);
    look::wear(wanted, WindowAppearance::Light, cx);
    cx.set_global(Swatches::new(room.desk.studio().stock()));
}

/// A window that can be asked for files, which a [`Shot`] can't.
pub(crate) fn asked(room: &Room, cx: &mut TestAppContext) -> (Entity<Shell>, VisualTestContext) {
    cx.update(|cx| {
        prepare(room, Wanted::Dark, cx);
        settings::open(room.folder.join("settings.json"), cx);
    });
    let desk = room.desk.clone();
    let mut shell = None;
    let window = cx.add_window(|window, cx| {
        let own = cx.new(|cx| Shell::new(&desk, Drawn::Blind, window, cx));
        shell = Some(own.clone());
        gpui_kit::component::Root::new(own, window, cx)
    });
    let own = VisualTestContext::from_window(window.into(), cx);
    (shell.unwrap(), own)
}

impl Shot {
    /// A window to take pictures of.
    pub fn new(wanted: Wanted, size: (f32, f32)) -> Self {
        Self::drawn(Drawn::Still, wanted, size)
    }

    /// A window to use, whose canvas stays empty.
    pub fn blind() -> Self {
        Self::drawn(Drawn::Blind, Wanted::Dark, (1280.0, 900.0))
    }

    /// The same with a design in it.
    pub fn with_design(layers: &[Json]) -> Self {
        let mut own = Self::blind();
        own.open("home.zob", layers);
        own
    }

    /// The start screen, after somebody had these designs open one after the
    /// other.
    pub fn at_home(names: &[&str]) -> Self {
        let mut own = Self::blind();
        for name in names {
            own.room.clock.advance(60_000);
            own.open(name, &[rect("one00000", 0.0, 0.0, 300.0, 200.0)]);
            own.press("cmd-w");
        }
        own
    }

    fn drawn(drawn: Drawn, wanted: Wanted, (w, h): (f32, f32)) -> Self {
        let room = Room::new();
        let mut cx = HeadlessAppContext::with_platform(
            crate::testing::text_system(),
            Arc::new(Shelf::new(Fonts::default())),
            crate::testing::renderer,
        );
        cx.update(|cx| prepare(&room, wanted, cx));
        let desk = room.desk.clone();
        let mut shell = None;
        let window = cx
            .open_window(size(px(w), px(h)), |window, cx| {
                let own = cx.new(|cx| Shell::new(&desk, drawn, window, cx));
                shell = Some(own.clone());
                // Everything in the kit needs its root.
                cx.new(|cx| gpui_kit::component::Root::new(own, window, cx))
            })
            .unwrap();
        let shell = shell.unwrap();
        Self {
            window: window.into(),
            cx,
            shell,
            room,
        }
    }

    /// Somebody turns to the window. Only then does a field hear that they
    /// have gone elsewhere in it.
    pub fn come_to_front(&mut self) {
        self.with(|_, window, _| window.activate_window());
    }

    /// Does something with the window.
    pub fn with<R>(&mut self, work: impl FnOnce(&Entity<Shell>, &mut Window, &mut App) -> R) -> R {
        let shell = self.shell.clone();
        let done = self
            .cx
            .update_window(self.window, |_, window, cx| work(&shell, window, cx))
            .unwrap();
        self.settle();
        done
    }

    /// Opens a design in the window.
    pub fn open(&mut self, name: &str, layers: &[Json]) -> Design {
        let design = self.room.add(name, layers);
        let own = design.clone();
        self.with(|shell, window, cx| {
            shell.update(cx, |shell, cx| shell.show(own, window, cx));
        });
        design
    }

    /// Uses the window the way somebody does.
    pub fn window<R>(&mut self, work: impl FnOnce(&mut Window, &mut App) -> R) -> R {
        self.with(|_, window, cx| {
            window.render_frame(cx);
            work(window, cx)
        })
    }

    /// Whether this is in what covers the rest of the window.
    fn is_over(&mut self, id: &ElementId) -> bool {
        // No time goes by for this: what the window says doesn't stay long.
        let look = |_, window: &mut Window, cx: &mut App| {
            window.render_frame(cx);
            let is_covered = window.try_find("shade").is_some();
            is_covered && window.within("shade").try_find(id.clone()).is_some()
        };
        self.cx.update_window(self.window, look).unwrap()
    }

    pub fn click(&mut self, id: impl Into<ElementId>) {
        self.click_with(id, Modifiers::default());
    }

    pub fn click_with(&mut self, id: impl Into<ElementId>, keys: Modifiers) {
        let id = id.into();
        let is_over = self.is_over(&id);
        self.window(|window, cx| {
            if is_over {
                let mut over = window.within("shade");
                over.click_with_modifiers(id, keys, cx);
            } else {
                window.click_with_modifiers(id, keys, cx);
            }
        });
    }

    pub fn click_twice(&mut self, id: impl Into<ElementId>) {
        let at = self.place(id).center();
        for count in [1, 2] {
            self.press_at(at, Modifiers::default(), count);
            self.release_at(at, Modifiers::default(), count);
        }
    }

    pub fn click_right(&mut self, id: impl Into<ElementId>) {
        let id = id.into();
        let is_over = self.is_over(&id);
        self.window(|window, cx| {
            if is_over {
                window.within("shade").right_click(id, cx);
            } else {
                window.right_click(id, cx);
            }
        });
    }

    pub fn hover(&mut self, id: impl Into<ElementId>) {
        let id = id.into();
        let is_over = self.is_over(&id);
        self.window(|window, cx| {
            if is_over {
                window.within("shade").hover(id, cx);
            } else {
                window.hover(id, cx);
            }
        });
    }

    /// What the menu that is open offers, from top to bottom.
    pub fn offers(&mut self) -> Vec<String> {
        let all = self.window(|window, _| window.find_all_by_role(Role::MenuItem));
        let words = all.iter().filter_map(ElementSnapshot::label);
        words.map(ToOwned::to_owned).collect()
    }

    /// The names of the designs on the start screen, the first one first.
    pub fn cards(&mut self) -> Vec<String> {
        let mut all = Vec::new();
        while self.has(("recent", all.len())) {
            all.push(self.label(("recent", all.len())));
        }
        all
    }

    /// One of them.
    pub fn card(&mut self, name: &str) -> ElementId {
        let all = self.cards();
        let at = all.iter().position(|own| own == name);
        let at = at.unwrap_or_else(|| panic!("{name} isn't one of {all:?}"));
        ("recent", at).into()
    }

    /// Opens the menu of one of them and chooses something in it.
    pub fn choose_for(&mut self, name: &str, label: &str) {
        let card = self.card(name);
        self.click_right(card);
        self.choose(label);
    }

    /// What the window says right now.
    pub fn message(&mut self) -> Option<String> {
        self.has("message").then(|| self.label("message"))
    }

    /// Clicks what says this, such as something in a menu.
    pub fn choose(&mut self, label: &str) {
        let all = self.window(|window, _| window.find_all_by_label(label));
        let is_item = |own: &&ElementSnapshot| own.role() == Some(Role::MenuItem);
        let own = all.iter().find(is_item).or(all.first());
        let at = own.unwrap_or_else(|| panic!("nothing says {label}"));
        self.click_at(at.bounds().center());
    }

    pub fn click_at(&mut self, at: Point<Pixels>) {
        self.drag(at, at, Modifiers::default());
    }

    /// Presses keys, one after the other.
    pub fn press(&mut self, keys: &str) {
        for key in keys.split(' ') {
            self.window(|window, cx| window.press(&crate::keys::typed(key), cx));
        }
    }

    /// Types letters.
    pub fn write(&mut self, words: &str) {
        self.window(|window, cx| window.input(words, cx));
    }

    /// Drags from a place to another with keys held down.
    pub fn drag(&mut self, from: Point<Pixels>, to: Point<Pixels>, keys: Modifiers) {
        let moved = |position, is_down: bool| MouseMoveEvent {
            position,
            pressed_button: is_down.then_some(MouseButton::Left),
            modifiers: keys,
        };
        let way = to - from;
        let steps = if from == to {
            &[][..]
        } else {
            &[0.3, 0.7, 1.0]
        };
        self.send(moved(from, false));
        self.press_at(from, keys, 1);
        for step in steps {
            self.send(moved(from + point(way.x * *step, way.y * *step), true));
        }
        self.release_at(to, keys, 1);
    }

    fn press_at(&mut self, position: Point<Pixels>, modifiers: Modifiers, click_count: usize) {
        self.send(MouseDownEvent {
            button: MouseButton::Left,
            position,
            modifiers,
            click_count,
            first_mouse: false,
        });
    }

    fn release_at(&mut self, position: Point<Pixels>, modifiers: Modifiers, click_count: usize) {
        self.send(MouseUpEvent {
            button: MouseButton::Left,
            position,
            modifiers,
            click_count,
        });
    }

    fn send(&mut self, event: impl gpui_kit::InputEvent) {
        self.window(|window, cx| {
            window.dispatch_event(event.to_platform_input(), cx);
        });
    }

    /// What is drawn under a name, first of all in what covers the window.
    pub fn find(&mut self, id: impl Into<ElementId>) -> ElementSnapshot {
        let id = id.into();
        let is_over = self.is_over(&id);
        self.window(|window, _| {
            if is_over {
                window.within("shade").find(id)
            } else {
                window.find(id)
            }
        })
    }

    pub fn has(&mut self, id: impl Into<ElementId>) -> bool {
        self.window(|window, _| window.find_all(id).iter().any(ElementSnapshot::visible))
    }

    /// Whether something says this.
    pub fn says(&mut self, label: &str) -> bool {
        self.window(|window, _| !window.find_all_by_label(label).is_empty())
    }

    pub fn place(&mut self, id: impl Into<ElementId>) -> Bounds<Pixels> {
        self.find(id).bounds()
    }

    /// Where the canvas is.
    pub fn canvas(&mut self) -> Bounds<Pixels> {
        self.with(|shell, _, cx| shell.read(cx).canvas().read(cx).bounds())
    }

    /// A point of the canvas, in the window.
    #[expect(clippy::cast_possible_truncation, reason = "a window isn't that large")]
    pub fn on_canvas(&mut self, (x, y): (f64, f64)) -> Point<Pixels> {
        self.canvas().origin + point(px(x as f32), px(y as f32))
    }

    /// Has somebody comment on a layer or a page.
    pub fn remark(&mut self, on: &str, (x, y): (f64, f64), by: &str, words: &str) -> Id {
        let mut made = None;
        let first = Reply {
            by: by.into(),
            agent: by != YOU,
            at: "2026-12-24T09:12:00Z".into(),
            text: words.into(),
        };
        let on = on.parse().unwrap();
        self.hand(|hand| {
            hand.edit("Commented", |draft| {
                made = Some(draft.add_comment(NewComment { on, x, y, first })?);
                Ok(())
            })
        });
        made.unwrap()
    }

    /// What a field or a list has in it.
    pub fn value(&mut self, id: impl Into<ElementId>) -> String {
        self.find(id).value().unwrap_or_default().to_owned()
    }

    pub fn label(&mut self, id: impl Into<ElementId>) -> String {
        self.find(id).label().unwrap_or_default().to_owned()
    }

    /// The design that is shown.
    pub fn board(&mut self) -> Entity<Board> {
        self.with(|shell, _, cx| shell.read(cx).board().cloned().unwrap())
    }

    /// Does something with the hand in it.
    pub fn hand<R>(&mut self, work: impl FnOnce(&mut Hand) -> R) -> R {
        let board = self.board();
        self.with(|_, _, cx| {
            let mut done = None;
            board.update(cx, |board, cx| {
                board.with(cx, |hand| done = Some(work(hand)));
            });
            done.unwrap()
        })
    }

    pub fn pick(&mut self, layers: &[&str]) {
        let all = layers.iter().map(|own| path(own)).collect();
        self.hand(|hand| hand.pick(all));
    }

    /// The names of the layers that are selected.
    pub fn picked(&mut self) -> Vec<String> {
        self.hand(|hand| hand.picked().iter().map(ToString::to_string).collect())
    }

    /// What the design says about a layer.
    pub fn keys(&mut self, layer: &str) -> Json {
        let board = self.board();
        let design = self.with(|_, _, cx| board.read(cx).design().clone());
        crate::testing::keys(&design, layer)
    }

    /// The design as it is by now, without what is only tried.
    pub fn doc(&mut self) -> Document {
        let board = self.board();
        self.with(|_, _, cx| board.read(cx).design().now().doc)
    }

    /// What the design says about a variable.
    pub fn var(&mut self, name: &str) -> Json {
        let own = self.doc().var(name).map(|own| own.to_json());
        own.map_or(Json::Null, Json::Object)
    }

    /// Whether somebody types in a field of the panel on the right.
    pub fn types_in_panel(&mut self) -> bool {
        self.with(|shell, _, cx| {
            let cells = shell.read(cx).inspector().read(cx).cells().clone();
            cells.read(cx).is_typing(cx)
        })
    }

    /// Lets everything happen that is on its way.
    pub fn settle(&mut self) {
        for _ in 0..4 {
            self.cx.run_until_parked();
            self.cx
                .update_window(self.window, |_, window, cx| window.render_frame(cx))
                .unwrap();
            self.cx.advance_clock(Duration::from_millis(150));
        }
        self.cx.run_until_parked();
    }

    /// Takes a picture, and keeps it when somebody wants to see it.
    pub fn take(&mut self, name: &str) -> RgbaImage {
        self.settle();
        let image = self.cx.capture_screenshot(self.window).unwrap();
        if let Some(folder) = std::env::var_os("ZOBA_SHOTS") {
            let folder = PathBuf::from(folder);
            std::fs::create_dir_all(&folder).unwrap();
            image.save(folder.join(format!("{name}.png"))).unwrap();
        }
        image
    }
}

const INK: &str = "#17231F";
const SOFT: &str = "#64736D";
const MINT: &str = "#2F9E80";

/// Words in the demo.
fn words(id: &str, name: &str, text: &str, size: f64, weight: u32, fill: &str) -> Json {
    json!({"id": id, "type": "text", "name": name, "text": text, "font": "Inter",
        "size": size, "weight": weight, "fill": fill})
}

/// A row of the demo's list of bills.
fn bill(id: &str, name: &str, icon: &str, note: &str, amount: &str) -> Json {
    json!({"id": id, "type": "use", "of": "billrow1", "name": name, "w": "fill",
        "set": {"label": name, "note": note, "amount": amount, "icon": icon}})
}

/// The design that the window's own mockup shows.
pub(crate) fn dueo() -> Vec<Json> {
    vec![bill_row(), home(), bills(), buttons()]
}

/// A column of layers that is as wide as what it is in.
fn column(id: &str, name: &str, gap: f64, children: &[Json]) -> Json {
    json!({"id": id, "type": "frame", "name": name, "layout": "column", "w": "fill",
        "gap": gap, "children": children})
}

fn bill_row() -> Json {
    let icon = json!({"id": "billicon", "type": "icon", "pack": "lucide", "icon": "house",
        "w": 17, "h": 17, "fill": MINT});
    let badge = json!({"id": "billbadg", "type": "frame", "name": "Badge", "w": 32, "h": 32,
        "radius": 10, "fill": "#DFF2EC", "layout": "row", "justify": "center",
        "align": "center", "children": [icon]});
    let text = [
        words("billname", "Name", "Rent", 13.5, 600, INK),
        words("billnote", "Note", "Due Friday", 11.5, 400, SOFT),
    ];
    let text = column("billtext", "Words", 1.0, &text);
    let cash = words("billcash", "Amount", "$450.00", 13.5, 600, INK);
    let props = json!({
        "label": {"layer": "billname", "key": "text"},
        "note": {"layer": "billnote", "key": "text"},
        "amount": {"layer": "billcash", "key": "text"},
        "icon": {"layer": "billicon", "key": "icon"},
    });
    json!({"id": "billrow1", "type": "frame", "name": "Bill row", "component": true,
        "x": 1040, "y": 0, "w": 286, "h": 56, "layout": "row", "gap": 11, "padding": [0, 13],
        "align": "center", "fill": "#FFFFFF", "radius": 14, "props": props,
        "children": [badge, text, cash]})
}

/// A screen of the demo.
fn screen(id: &str, name: &str, x: f64, children: &[Json]) -> Json {
    json!({"id": id, "type": "frame", "name": name, "x": x, "y": 0, "w": 402, "h": 844,
        "radius": 26, "clip": true, "fill": "#F4F6F3", "layout": "column",
        "padding": [36, 18], "gap": 16, "children": children})
}

fn home() -> Json {
    let paid = json!({"id": "homebar1", "type": "rect", "name": "Paid", "w": 140, "h": 6,
        "radius": 3, "fill": "#6FD3B8"});
    let bar = json!({"id": "homebar0", "type": "frame", "name": "Bar", "w": "fill", "h": 6,
        "radius": 3, "fill": "#34453F", "clip": true, "children": [paid]});
    let due = json!({"id": "homeduem", "type": "frame", "name": "Due this month",
    "layout": "column", "w": "fill", "padding": 18, "gap": 6, "radius": 18, "fill": INK,
    "children": [
        words("homestil", "Label", "Still to pay this month", 14.0, 400, "#B6C7C0"),
        words("homecash", "Amount", "$663.00", 40.0, 700, "#F3F8F5"),
        bar,
    ]});
    let head = [
        words("homehi00", "Hello", "Hi Tariro", 32.0, 700, INK),
        words("homeday0", "Day", "Wednesday 23 December", 15.0, 400, SOFT),
    ];
    let list = [
        bill("billrent", "Rent", "house", "Due Friday", "$450.00"),
        bill(
            "billelec",
            "Electricity",
            "zap",
            "Due 28 December",
            "$38.00",
        ),
        bill("billwifi", "Wi-Fi", "wifi", "Due 30 December", "$55.00"),
        bill(
            "billscho",
            "School fees",
            "graduation-cap",
            "Due 31 December",
            "$120.00",
        ),
    ];
    let children = [
        column("homehead", "Heading", 3.0, &head),
        due,
        column("homelist", "Bills list", 9.0, &list),
    ];
    screen("home1234", "Home", 0.0, &children)
}

fn bills() -> Json {
    let chip = |at: usize, text: &str, fill: &str, ink: &str| {
        let own = words(&format!("chipt00{at}"), "Label", text, 13.0, 400, ink);
        json!({"id": format!("chip000{at}"), "type": "frame", "name": text, "layout": "row",
            "padding": [7, 13], "radius": 10, "fill": fill, "children": [own]})
    };
    let head = [
        words("billsh00", "Title", "Bills", 32.0, 700, INK),
        words("billsh01", "Count", "4 to pay, 3 paid", 15.0, 400, SOFT),
    ];
    let hint = words("billsf00", "Hint", "Search bills", 15.0, 400, SOFT);
    let find = json!({"id": "billsfnd", "type": "frame", "name": "Search", "layout": "row",
        "w": "fill", "h": 46, "radius": 12, "padding": [0, 14], "align": "center",
        "fill": "#FFFFFF", "children": [hint]});
    let chips = [
        chip(1, "To pay", MINT, "#FFFFFF"),
        chip(2, "Paid", "#FFFFFF", SOFT),
        chip(3, "Every month", "#FFFFFF", SOFT),
    ];
    let filters = json!({"id": "billschp", "type": "frame", "name": "Filters",
        "layout": "row", "gap": 7, "children": chips});
    let week = [
        words("billsw00", "Title", "This week", 14.0, 600, INK),
        bill("billren2", "Rent", "house", "Due Friday", "$450.00"),
    ];
    let children = [
        column("billsttl", "Heading", 3.0, &head),
        find,
        filters,
        column("billsthi", "This week", 9.0, &week),
    ];
    screen("bills123", "Bills", 520.0, &children)
}

fn buttons() -> Json {
    let button = |id: &str, kind: &str, text: &str, fill: &str, ink: &str| {
        let own = words(&format!("{}t", &id[..7]), "Label", text, 14.0, 600, ink);
        json!({"id": id, "type": "frame", "name": text, "component": true,
            "variant": {"kind": kind}, "layout": "row", "padding": [11, 18], "radius": 12,
            "fill": fill, "children": [own]})
    };
    let children = [
        button("buttonmn", "main", "Pay now", MINT, "#FFFFFF"),
        button("buttonsf", "soft", "Pay later", "#DFF2EC", "#1D6F59"),
        button("buttondg", "danger", "Delete bill", "#C8452F", "#FFFFFF"),
    ];
    json!({"id": "buttonst", "type": "frame", "name": "Button", "x": 0, "y": 930,
        "layout": "row", "gap": 14, "padding": 16, "radius": 14,
        "variants": {"kind": ["main", "soft", "danger"]},
        "stroke": {"paint": "#8A74D6", "width": 1.5, "dash": [6, 4]},
        "children": children})
}

/// Has an agent change something, as the mockup shows it.
pub(crate) fn have_claude_work(design: &Design) {
    let from = design.now();
    let mut draft = zoba_doc::Draft::new(&from.doc);
    draft
        .update(
            &zoba_doc::testing::path("billsh01"),
            &zoba_doc::testing::map(&json!({"text": "4 to pay, 3 already paid"})),
        )
        .unwrap();
    let doc = draft.finish().0;
    let edit = Edit {
        from,
        doc,
        what: "Counted the bills".into(),
        group: None,
        part_of: None,
    };
    design.commit(&claude(), &edit).unwrap();
    let on = vec![zoba_doc::testing::id("bills123")];
    design.work(&claude(), on, "Drawing Bills");
}
