//
//  Zoba
//  tools.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The strip of tools under the tabs.

use gpui_kit::{
    AnyElement, Context, IntoElement as _, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, component::menu::PopupMenuItem, div,
    prelude::FluentBuilder as _, px,
};
use zoba_hand::{Act, Shape, Tool};

use super::{Shell, picks};
use crate::{
    keys::{Components, Do, Export, Icons, Kind, PlacePicture, Play, Take, key_of, shown},
    look::Look,
    ui::{
        Spot,
        floats::{Place, open_menu},
        press::{self, Lit},
    },
};

/// The tools with a button of their own. The others are in the menus and on
/// the keyboard, and take the place of the one they are like.
const SHOWN: [Kind; 7] = [
    Kind::Move,
    Kind::Draw(Shape::Frame),
    Kind::Draw(Shape::Rect),
    Kind::Draw(Shape::Ellipse),
    Kind::Draw(Shape::Line),
    Kind::Pen,
    Kind::Draw(Shape::Text),
];

/// What can be done with several shapes, in as few words as it takes.
const SHAPES: [(Act, &str); 3] = [
    (Act::Union, "Union"),
    (Act::Subtract, "Subtract"),
    (Act::Intersect, "Intersect"),
];

/// The button a tool is shown on.
const fn like(kind: Kind) -> Kind {
    match kind {
        Kind::Hand => Kind::Move,
        Kind::Draw(Shape::Polygon) => Kind::Draw(Shape::Ellipse),
        Kind::Draw(Shape::Note | Shape::Web) => Kind::Draw(Shape::Rect),
        Kind::Pencil => Kind::Pen,
        own => own,
    }
}

impl Shell {
    pub(super) fn draw_tools(&self, look: &'static Look, cx: &mut Context<Self>) -> AnyElement {
        let board = self.board().cloned();
        let (now, can): (Option<Kind>, Vec<bool>) = board.as_ref().map_or_default(|board| {
            let hand = board.read(cx).hand();
            let can = SHAPES.iter().map(|(act, _)| hand.can(*act)).collect();
            (Kind::of(hand.tool()), can)
        });
        let is_putting = board
            .as_ref()
            .is_some_and(|board| matches!(board.read(cx).hand().tool(), Tool::Put(_)));
        let mut strip = div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(2.0))
            .h(px(42.0))
            .px(px(12.0))
            .bg(look.panel)
            .border_b_1()
            .border_color(look.line);
        for own in SHOWN {
            let is_on = now.map(like) == Some(own) && !is_putting;
            // A tool that shares this place shows its own icon while it is
            // used.
            let shown_as = if is_on { now.unwrap_or(own) } else { own };
            strip = strip.child(
                press::tool(
                    SharedString::from(format!("tool/{}", own.title())),
                    shown_as.icon(),
                    shown_as.title(),
                    shown_as.key().map(shown),
                    Lit::when(is_on),
                    cx,
                )
                .on_click(move |_, window, cx| {
                    window.dispatch_action(Box::new(Take(own)), cx);
                }),
            );
        }
        strip = strip.children(self.draw_picks(look, cx));
        let shapes = SHAPES.iter().zip(can).map(|((act, words), can)| {
            let act = *act;
            let own = press::word(SharedString::from(format!("shape/{words}")), *words, cx);
            // They take two shapes or more.
            if !can {
                return own.text_color(look.faint).opacity(0.55);
            }
            own.text_color(look.mute).on_click(move |_, window, cx| {
                window.dispatch_action(Box::new(Do(act)), cx);
            })
        });
        let line = div().w(px(1.0)).h(px(18.0)).mx(px(8.0)).bg(look.line);
        strip
            .when(board.is_some(), |own| {
                own.child(line)
                    .child(div().flex().gap(px(16.0)).children(shapes))
            })
            .child(div().flex_1())
            .children(self.draw_modes(look, cx))
            .when(board.is_some(), |own| {
                own.child(
                    press::tool("play/begin", "play", "Play", key_of(&Play), Lit::Off, cx)
                        .on_click(|_, window, cx| window.dispatch_action(Box::new(Play), cx)),
                )
                .child(
                    press::button("export", "Export", cx)
                        .relative()
                        .child(self.strip.export.mark())
                        .on_click(|_, window: &mut Window, cx| {
                            window.dispatch_action(Box::new(Export), cx);
                        }),
                )
            })
            .into_any_element()
    }

    /// What opens a list of things to put on the page.
    fn draw_picks(&self, look: &'static Look, cx: &Context<Self>) -> [AnyElement; 3] {
        let floats = self.floats.read(cx);
        let putting = self.board().and_then(|board| {
            let Tool::Put(ready) = board.read(cx).hand().tool() else {
                return None;
            };
            Some(ready.kind().to_owned())
        });
        let lit = |list: &str, kind: &str| {
            if putting.as_deref() == Some(kind) {
                Lit::On
            } else if floats.has(list) {
                Lit::Open
            } else {
                Lit::Off
            }
        };
        let picture = press::tool(
            "tool/Pictures",
            "image",
            "Pictures",
            key_of(&PlacePicture),
            Lit::Off,
            cx,
        );
        let icons = press::tool(
            "tool/Icons",
            "star",
            "Icons",
            key_of(&Icons),
            lit(picks::ICONS, "icon"),
            cx,
        );
        let parts = press::tool_in(
            look.reuse,
            "tool/Components",
            "component",
            "Components",
            key_of(&Components),
            lit(picks::PARTS, "use"),
            cx,
        );
        [
            picture
                .on_click(|_, window, cx| window.dispatch_action(Box::new(PlacePicture), cx))
                .into_any_element(),
            icons
                .relative()
                .child(self.strip.icons.mark())
                .on_click(|_, window, cx| window.dispatch_action(Box::new(Icons), cx))
                .into_any_element(),
            parts
                .relative()
                .child(self.strip.parts.mark())
                .on_click(|_, window, cx| window.dispatch_action(Box::new(Components), cx))
                .into_any_element(),
        ]
    }

    /// The themes a design has, and which of them it is looked at in.
    fn draw_modes(&self, look: &'static Look, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(board) = self.board().cloned() else {
            return Vec::new();
        };
        let (axes, theme) = {
            let board = board.read(cx);
            let view = board.hand().view();
            (board.doc().axes().to_vec(), view.theme().clone())
        };
        let mut all = Vec::new();
        for axis in axes.into_iter().take(3) {
            let now = theme.0.get(&axis.name).or(axis.values.first()).cloned();
            let Some(now) = now else { continue };
            let name = axis.name.to_string();
            let mut letters = name.chars();
            let first = letters.next().into_iter().flat_map(char::to_uppercase);
            let title: String = first.chain(letters).collect();
            let id = SharedString::from(format!("mode/{name}"));
            let (spot, board, floats) = (Spot::default(), board.clone(), self.floats.clone());
            let (mark, theme) = (spot.mark(), theme.clone());
            let button = press::button(id.clone(), format!("{title}: {now}"), cx)
                .bg(gpui_kit::transparent_black())
                .text_color(look.mute)
                .relative()
                .child(mark)
                .on_click(move |_, window, cx| {
                    let (axis, theme, now) = (axis.clone(), theme.clone(), now.clone());
                    let board = board.clone();
                    let place = Place::UnderRight(spot.bounds());
                    open_menu(&floats, id.clone(), place, window, cx, move |menu, _, _| {
                        axis.values.iter().fold(menu, |menu, value| {
                            let mut theme = theme.clone();
                            theme.0.insert(axis.name.clone(), value.clone());
                            let board = board.clone();
                            menu.item(
                                PopupMenuItem::new(value.to_string())
                                    .checked(*value == now)
                                    .on_click(move |_, _, cx| {
                                        let theme = theme.clone();
                                        board.update(cx, |board, cx| board.see_in(theme, cx));
                                    }),
                            )
                        })
                    });
                });
            all.push(button.into_any_element());
        }
        all
    }
}
