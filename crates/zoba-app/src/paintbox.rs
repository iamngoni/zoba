//
//  Zoba
//  paintbox.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The box that opens beside a colour or a coat of paint, in which somebody
//! mixes it: which kind it is, its colours, and the pictures and shaders it
//! can be made of.

mod ramps;
mod shelf;
mod tints;

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
    sync::Arc,
};

use gpui_kit::{
    AnyElement, App, AppContext as _, Bounds, Context, Entity, EventEmitter, FocusHandle,
    Focusable, InteractiveElement as _, IntoElement, KeyDownEvent, Modifiers, ParentElement as _,
    Pixels, Point, Render, RenderImage, Role, SharedString, StatefulInteractiveElement as _,
    Styled as _, Subscription, Window, div, point, prelude::FluentBuilder as _, px,
    transparent_black,
};
use jiff::tz::TimeZone;
use zoba_file::{AssetId, Color};
use zoba_hand::Hand;
use zoba_panel::{
    inspect::{Cell as PanelCell, Change, Did, Panel, Pot, Shade, Sort, used},
    tint::Tint,
};

use crate::{
    board::Board,
    cells::{Cells, Source, Wish},
    look::{Look, SIDE},
    ui::{
        Spot,
        floats::{Floating, Floats, Leave, Place},
        follow::{Dragged, follow},
        frame, icon, known,
        swatch::patch,
        tip::tip,
    },
};

/// How wide everything in it is.
const WIDE: f32 = 240.0;
/// How large the picture of each kind of paint is.
const CHIP: f32 = 22.0;
/// How far the pointer goes before a mark on a gradient goes with it.
const STILL: f32 = 2.0;
/// How many colours of the page are offered.
const MOST: usize = 20;

/// The cells that take a colour, and say where it is along a gradient.
const TINT: &str = "paint.tint";
const ALONG: &str = "paint.along";

/// Finds the cell that a box is about, whenever that is looked at again.
pub type Finder = Rc<dyn Fn(&mut Hand) -> Option<PanelCell>>;

/// Says that something couldn't be done, and why.
#[derive(Clone, Debug)]
pub struct Wrong(pub String);

/// What somebody drags.
enum Drag {
    /// The place in the field of colours.
    Field,
    /// Where on the circle of colours it is.
    Hue,
    /// How solid it is.
    Solid,
    /// The place of a colour along the gradient: how far beside its middle it
    /// was pressed, and where. It stays there until the pointer has moved.
    Along { off: Pixels, from: Option<Pixels> },
    /// The same for a new one, and the paint without it.
    New(Box<Pot>),
}

/// What there was when the cells were last looked at.
#[derive(Default)]
struct Found {
    /// The coat of paint, unless it is about one colour.
    pot: Option<Pot>,
    /// Its colours.
    shades: Vec<Shade>,
}

/// Where the things are that are dragged.
#[derive(Debug, Default)]
struct Spots {
    all: Spot,
    field: Spot,
    hue: Spot,
    solid: Spot,
    ramp: Spot,
}

/// The box.
pub struct Paintbox {
    find: Finder,
    board: Entity<Board>,
    floats: Entity<Floats>,
    cells: Entity<Cells>,
    found: Rc<RefCell<Found>>,
    /// Which of the colours is selected.
    stop: Rc<Cell<usize>>,
    /// That colour, the way somebody picks it.
    tint: Tint,
    /// The kind of paint whose pictures or shaders are shown to choose from,
    /// while it is still another one.
    wanted: Option<Sort>,
    drag: Option<Drag>,
    spots: Spots,
    /// The colours that are used most on the page.
    used: Vec<Color>,
    /// What the pictures and shaders of the design look like. There is
    /// nothing for those that aren't drawn yet, or can't be.
    faces: HashMap<AssetId, Option<Arc<RenderImage>>>,
    /// Whether it can be taken hold of on the canvas.
    is_held: bool,
    focus: FocusHandle,
    _watches: Vec<Subscription>,
}

impl EventEmitter<Leave> for Paintbox {}

impl Floating for Paintbox {}
impl EventEmitter<Wrong> for Paintbox {}

impl std::fmt::Debug for Paintbox {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Paintbox")
            .field("tint", &self.tint)
            .field("stop", &self.stop)
            .finish_non_exhaustive()
    }
}

impl Focusable for Paintbox {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

/// Finds a cell of the panel for what is selected, or for the page when that
/// is nothing.
#[must_use]
pub fn in_panel(name: &Arc<str>) -> Finder {
    let name = Arc::clone(name);
    Rc::new(move |hand| {
        let letters = hand.text_style();
        let panel = Panel::of(hand, letters);
        // Nobody sees here when something was.
        let panel = panel.unwrap_or_else(|| Panel::of_page(hand, 0, &TimeZone::UTC));
        panel.cell(&name).cloned()
    })
}

/// Says when a press beside something floating leaves it there.
type Keep = Rc<dyn Fn(Point<Pixels>, &App) -> bool>;

/// Opens a box for a cell, or closes it when that is open. Its right side is
/// at `edge`, and it starts as far down as the square that was pressed.
#[expect(clippy::too_many_arguments, reason = "it is all there is to it")]
pub fn open(
    name: &str,
    find: Finder,
    edge: Pixels,
    pressed: Bounds<Pixels>,
    board: &Entity<Board>,
    floats: &Entity<Floats>,
    keep: Option<Keep>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<Paintbox> {
    let key = SharedString::from(format!("box/{name}"));
    let view = cx.new(|cx| Paintbox::new(find, board, floats, window, cx));
    let place = Place::LeftOf(Bounds {
        origin: point(edge, pressed.origin.y),
        ..pressed
    });
    let is_open = floats.update(cx, |floats, cx| {
        floats.show_while(key.clone(), place, &view, keep, window, cx);
        floats.has(&key)
    });
    if is_open {
        view.update(cx, Paintbox::hold);
    }
    view
}

/// What the cells in a box are made of. It notes what it finds on the way.
fn source(find: Finder, stop: Rc<Cell<usize>>, found: Rc<RefCell<Found>>) -> Source {
    Rc::new(move |hand, _| {
        *found.borrow_mut() = Found::default();
        let cell = find(hand)?;
        let Some(pot) = cell.pot() else {
            let dab = cell.dab()?;
            found.borrow_mut().shades = vec![dab.shade];
            return Some(dab.panel);
        };
        let shades = pot.shades();
        // Somebody may have selected another one on the canvas.
        if is_held(hand, &pot)
            && let Some(own) = hand.stop()
        {
            stop.set(own);
        }
        stop.set(stop.get().min(shades.len().max(1) - 1));
        let panel = pot.panel(stop.get());
        *found.borrow_mut() = Found {
            pot: Some(pot),
            shades,
        };
        Some(panel)
    })
}

/// Whether a coat is what is being changed on the canvas.
fn is_held(hand: &Hand, pot: &Pot) -> bool {
    hand.coat()
        .is_some_and(|coat| Some(coat) == pot.coat().as_ref())
}

/// How far across something a point is, from 0 to 1.
fn across(spot: &Spot, at: Point<Pixels>) -> f64 {
    let own = spot.bounds();
    f64::from((at.x - own.left()) / own.size.width.max(px(1.0))).clamp(0.0, 1.0)
}

/// The same from the top down.
fn down(spot: &Spot, at: Point<Pixels>) -> f64 {
    let own = spot.bounds();
    f64::from((at.y - own.top()) / own.size.height.max(px(1.0))).clamp(0.0, 1.0)
}

/// In whole hundredths, which are easier to read.
fn neat(share: f64) -> f64 {
    (share * 100.0).round() / 100.0
}

impl Paintbox {
    fn new(
        find: Finder,
        board: &Entity<Board>,
        floats: &Entity<Floats>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        let (stop, found): (Rc<Cell<usize>>, Rc<RefCell<Found>>) = Default::default();
        let source = source(Rc::clone(&find), Rc::clone(&stop), Rc::clone(&found));
        let cells = cx.new(|cx| Cells::new(source, floats.clone(), focus.clone(), window, cx));
        cells.update(cx, |cells, cx| cells.show(Some(board.clone()), cx));
        let watches = vec![
            cx.observe(board, |own, _, cx| own.refresh(cx)),
            cx.observe(&cells, |_, _, cx| cx.notify()),
            cx.subscribe_in(&cells, window, |own, _, wish: &Wish, window, cx| {
                if let Wish::Color(name, at) = wish {
                    own.open_inner(name, *at, window, cx);
                }
            }),
            cx.on_release(Self::let_go),
        ];
        let used = board.update(cx, |board, _| board.look(|hand| used(hand, MOST)));
        let mut own = Self {
            find,
            board: board.clone(),
            floats: floats.clone(),
            cells,
            found,
            stop,
            tint: Tint::from(Color::BLACK),
            wanted: None,
            drag: None,
            spots: Spots::default(),
            used,
            faces: HashMap::new(),
            is_held: false,
            focus,
            _watches: watches,
        };
        own.take_in(cx);
        own
    }

    /// Looks at the design again.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        self.cells.update(cx, Cells::refresh);
        self.take_in(cx);
    }

    /// Takes in what the cells have found.
    fn take_in(&mut self, cx: &mut Context<Self>) {
        if self.cells.read(cx).panel().is_none() {
            // What it was about isn't there any more, or not selected.
            cx.emit(Leave);
            return;
        }
        if let Some(shade) = self.found.borrow().shades.get(self.stop.get()) {
            self.tint = self.tint.after(shade.color);
        }
        let (is_held, has_knobs) = match &self.found.borrow().pot {
            Some(pot) => (
                is_held(self.board.read(cx).hand(), pot),
                !matches!(pot.sort(), Sort::Solid | Sort::Shader),
            ),
            None => (false, false),
        };
        if self.is_held && !is_held {
            self.is_held = false;
            if has_knobs {
                // Somebody on the canvas is done with it.
                cx.emit(Leave);
            }
        }
        if let Some(sort) = self.shelf() {
            self.draw_faces(sort, cx);
        }
        cx.notify();
    }

    fn pot(&self) -> Option<Pot> {
        self.found.borrow().pot.clone()
    }

    /// The kind whose pictures or shaders are shown to choose from.
    fn shelf(&self) -> Option<Sort> {
        let own = || self.found.borrow().pot.as_ref().map(Pot::sort);
        self.wanted.or_else(own).filter(|sort| !sort.has_colors())
    }

    /// Lets somebody take hold of the paint on the canvas too.
    fn hold(&mut self, cx: &mut Context<Self>) {
        let Some(coat) = self.pot().and_then(|pot| pot.coat()) else {
            return;
        };
        let stop = self.stop.get();
        self.is_held = self.board.update(cx, |board, cx| {
            // Whoever types goes on with that.
            !board.hand().is_typing()
                && board.with(cx, |hand| {
                    let is_new = hand.coat() != Some(&coat);
                    if is_new && hand.edit_coat(coat) {
                        hand.pick_stop(stop);
                    }
                    hand.coat().is_some()
                })
        });
    }

    /// The box is gone, and so is what one could take hold of on the canvas.
    fn let_go(&mut self, cx: &mut App) {
        let pot = self.pot();
        let is_dragged = self.drag.is_some();
        self.board.update(cx, |board, cx| {
            let holds = pot.is_some_and(|pot| is_held(board.hand(), &pot));
            if holds || is_dragged {
                board.with(cx, |hand| {
                    hand.keep_tried();
                    hand.stop_coat();
                });
            }
        });
    }

    fn make(&mut self, change: Option<Change>, cx: &mut Context<Self>) {
        if let Some(change) = change {
            self.board
                .update(cx, |board, cx| board.with(cx, |hand| change.make(hand)));
        }
        self.refresh(cx);
    }

    /// Makes another kind of paint of it. Pictures and shaders have to be
    /// chosen first.
    fn turn_into(&mut self, sort: Sort, cx: &mut Context<Self>) {
        self.cells.update(cx, Cells::finish);
        let Some(pot) = self.pot() else { return };
        self.wanted = (!sort.has_colors() && pot.sort() != sort).then_some(sort);
        if self.wanted.is_none() && pot.sort() != sort {
            self.make(pot.turn_into(sort, self.stop.get()), cx);
            self.hold(cx);
        }
        self.take_in(cx);
    }

    /// Selects one of the colours.
    fn pick(&mut self, stop: usize, cx: &mut Context<Self>) {
        self.cells.update(cx, Cells::finish);
        self.stop.set(stop);
        self.pick_on_canvas(cx);
        self.refresh(cx);
    }

    fn pick_on_canvas(&self, cx: &mut Context<Self>) {
        if self.is_held {
            let stop = self.stop.get();
            self.board
                .update(cx, |board, cx| board.with(cx, |hand| hand.pick_stop(stop)));
        }
    }

    /// Takes the selected colour out of a gradient.
    fn remove(&mut self, cx: &mut Context<Self>) {
        self.cells.update(cx, Cells::finish);
        let stop = self.stop.get();
        if let Some(change) = self.pot().and_then(|pot| pot.remove_stop(stop)) {
            self.make(Some(change), cx);
            self.pick(stop.saturating_sub(1), cx);
        }
    }

    /// Lets a gradient go the other way round.
    fn reverse(&mut self, cx: &mut Context<Self>) {
        self.cells.update(cx, Cells::finish);
        let Some(pot) = self.pot() else { return };
        let last = pot.shades().len().max(1) - 1;
        self.make(pot.reverse(), cx);
        // The same colour stays selected.
        self.pick(last.saturating_sub(self.stop.get()), cx);
    }

    /// Selects the next colour along the line, or the one before.
    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let mut order: Vec<(f64, usize)> = {
            let found = self.found.borrow();
            let own = found.shades.iter().enumerate();
            own.map(|(at, shade)| (shade.at.0, at)).collect()
        };
        if self.pot().is_some_and(|pot| pot.sort().is_gradient()) {
            order.sort_by(|one, other| one.0.total_cmp(&other.0));
        }
        let now = order.iter().position(|(_, at)| *at == self.stop.get());
        let count = order.len().max(1);
        let next = now.unwrap_or(0).checked_add_signed(by);
        let next = next.unwrap_or(count - 1) % count;
        if let Some((_, stop)) = order.get(next) {
            self.pick(*stop, cx);
        }
    }

    /// A button goes down on something that can be dragged.
    fn grab(&mut self, drag: Drag, at: Point<Pixels>, cx: &mut Context<Self>) {
        self.cells.update(cx, Cells::finish);
        self.drag = Some(drag);
        self.drag_to(at, cx);
    }

    /// The mark of the selected colour is pressed.
    fn grasp(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let line = self.spots.ramp.bounds();
        let found = self.found.borrow();
        let along = found
            .shades
            .get(self.stop.get())
            .map_or(0.0, |own| own.at.0);
        let middle = line.left() + line.size.width * tints::share(along);
        self.drag = Some(Drag::Along {
            off: at.x - middle,
            from: Some(at.x),
        });
        drop(found);
        cx.notify();
    }

    fn drag_to(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        if let Some(Drag::Along { from, .. }) = &mut self.drag
            && let Some(own) = *from
        {
            if (at.x - own).abs() < px(STILL) {
                return;
            }
            *from = None;
        }
        match &self.drag {
            Some(Drag::Field) => {
                self.tint.strong = across(&self.spots.field, at);
                self.tint.bright = 1.0 - down(&self.spots.field, at);
                self.dye(cx);
            }
            Some(Drag::Hue) => {
                self.tint.hue = across(&self.spots.hue, at) * 360.0;
                self.dye(cx);
            }
            Some(Drag::Solid) => {
                self.tint.solid = neat(across(&self.spots.solid, at));
                self.dye(cx);
            }
            Some(Drag::Along { off, .. }) => {
                let at = point(at.x - *off, at.y);
                let along = neat(across(&self.spots.ramp, at)) * 100.0;
                let words = format!("{}%", along.round());
                self.try_out(ALONG, &Did::Typed(words), cx);
            }
            Some(Drag::New(pot)) => {
                if let Some((change, stop)) = pot.add_stop(neat(across(&self.spots.ramp, at))) {
                    self.stop.set(stop);
                    self.board.update(cx, |board, cx| {
                        board.with(cx, |hand| change.try_out(hand));
                    });
                    self.pick_on_canvas(cx);
                    self.refresh(cx);
                }
            }
            None => {}
        }
        cx.notify();
    }

    fn dragged(&mut self, what: Dragged, _: &mut Window, cx: &mut Context<Self>) {
        match what {
            Dragged::To(at, _) => self.drag_to(at, cx),
            Dragged::Done => {
                self.drag = None;
                self.cells.update(cx, Cells::keep);
                self.refresh(cx);
            }
        }
    }

    /// Shows the design with the colour that is being picked.
    fn dye(&mut self, cx: &mut Context<Self>) {
        let color = Color::from(self.tint);
        self.try_out(TINT, &Did::Dyed(color), cx);
    }

    fn try_out(&mut self, cell: &str, did: &Did, cx: &mut Context<Self>) {
        self.cells
            .update(cx, |cells, cx| cells.try_out(cell, did, cx));
        self.take_in(cx);
    }

    /// Takes a colour at once.
    fn answer(&mut self, did: &Did, cx: &mut Context<Self>) {
        self.cells.update(cx, |cells, cx| {
            cells.finish(cx);
            cells.answer(TINT, did, cx);
        });
        self.take_in(cx);
    }

    fn key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let is_typing = self.cells.read(cx).is_typing(cx);
        let Modifiers {
            shift,
            platform,
            control,
            alt,
            ..
        } = event.keystroke.modifiers;
        let sort = self.pot().map(|pot| pot.sort());
        if is_typing || platform || control || alt {
            return;
        }
        let far = if shift { 10.0 } else { 1.0 };
        match (event.keystroke.key.as_str(), sort) {
            ("backspace" | "delete", Some(sort)) if sort.is_gradient() => self.remove(cx),
            ("left", Some(sort)) if sort.is_gradient() => self.nudge(-far, cx),
            ("right", Some(sort)) if sort.is_gradient() => self.nudge(far, cx),
            ("tab", Some(sort)) if sort.has_colors() && sort != Sort::Solid => {
                self.step(if shift { -1 } else { 1 }, cx);
            }
            _ => return,
        }
        cx.stop_propagation();
    }

    /// Moves the selected colour along the gradient, in hundredths.
    fn nudge(&mut self, by: f64, cx: &mut Context<Self>) {
        self.cells
            .update(cx, |cells, cx| cells.answer(ALONG, &Did::By(by), cx));
        self.take_in(cx);
    }

    /// Opens a box for a colour that is in this one, such as a shader's.
    fn open_inner(
        &mut self,
        name: &Arc<str>,
        at: Bounds<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (find, stop) = (Rc::clone(&self.find), Rc::clone(&self.stop));
        let own = Arc::clone(name);
        let find: Finder = Rc::new(move |hand| {
            let panel = find(hand)?.pot()?.panel(stop.get());
            panel.cell(&own).cloned()
        });
        let edge = self.spots.all.bounds().left();
        let (board, floats) = (self.board.clone(), self.floats.clone());
        // It is still being changed itself.
        let name = Arc::clone(name);
        window.defer(cx, move |window, cx| {
            open(&name, find, edge, at, &board, &floats, None, window, cx);
        });
    }

    fn draw_sorts(
        &self,
        pot: &Pot,
        look: &'static Look,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let now = self.wanted.unwrap_or(pot.sort());
        let chips = Sort::ALL.map(|sort| {
            let is_now = sort == now;
            let seen = pot.like(sort).0;
            let face = if seen.is_empty() {
                let name = if sort == Sort::Image {
                    "image"
                } else {
                    "sparkles"
                };
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(CHIP))
                    .rounded(px(5.0))
                    .bg(look.raise)
                    .text_color(look.mute)
                    .child(icon(name, 13.0))
                    .into_any_element()
            } else {
                patch(&seen, (CHIP, CHIP), 5.0, cx)
            };
            let line = if is_now {
                look.pick
            } else {
                transparent_black()
            };
            known(SharedString::from(format!("sort/{}", sort.title())))
                .role(Role::Tab)
                .aria_label(sort.title())
                .aria_selected(is_now)
                .p(px(2.0))
                .rounded(px(9.0))
                .border_2()
                .border_color(line)
                .tooltip(tip(sort.title(), None))
                .child(face)
                .on_click(cx.listener(move |own, _, _, cx| own.turn_into(sort, cx)))
        });
        div()
            .flex()
            .flex_none()
            .justify_between()
            .px(px(SIDE - 4.0))
            .pb(px(8.0))
            .children(chips)
    }
}

impl Render for Paintbox {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look::of(cx);
        let pot = self.pot();
        let shelf = self.shelf();
        let mut parts: Vec<AnyElement> = Vec::new();
        if let Some(pot) = &pot {
            parts.push(self.draw_sorts(pot, look, cx).into_any_element());
        }
        if let (Some(pot), Some(sort)) = (&pot, shelf) {
            parts.push(self.draw_shelf(pot, sort, look, cx));
        } else {
            parts.extend(pot.as_ref().and_then(|pot| self.draw_ramp(pot, look, cx)));
            parts.push(self.draw_field(cx));
            parts.push(self.draw_sliders(cx));
        }
        if self.wanted.is_none() {
            parts.push(self.cells.clone().into_any_element());
        }
        if shelf.is_none() {
            parts.extend(self.draw_swatches(look, cx));
        }
        let own = cx.entity();
        known("paintbox")
            .track_focus(&self.focus)
            .relative()
            .flex()
            .flex_col()
            .w(px(WIDE + SIDE * 2.0))
            .max_h(frame(window).size.height - px(24.0))
            .overflow_y_scroll()
            .pt(px(10.0))
            .on_key_down(cx.listener(Self::key_down))
            .child(self.spots.all.mark())
            .children(parts)
            .when(self.drag.is_some(), |all| {
                all.child(follow(&own, Self::dragged))
            })
    }
}

#[cfg(test)]
#[path = "paintbox_tests.rs"]
mod tests;
