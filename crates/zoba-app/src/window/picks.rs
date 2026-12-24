//
//  Zoba
//  picks.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The lists that open from the strip of tools, and what is picked from them.

use gpui_kit::{AppContext as _, Context, Entity, EventEmitter, Focusable, Render, Window};
use zoba_hand::{Spot as Where, Tool};

use super::Shell;
use crate::{
    pick::{Carried, Icons, Parts, Picked},
    ui::{
        Spot,
        floats::{Leave, Place},
    },
};

/// The name of the list of icons among what floats.
pub(super) const ICONS: &str = "icons";
/// The name of the list of components.
pub(super) const PARTS: &str = "parts";

impl Shell {
    /// Opens the list of icons, or closes it.
    pub(super) fn open_icons(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.board().is_some() {
            let fonts = self.desk.studio().stock().fonts.clone();
            let view = cx.new(|cx| Icons::new(fonts, window, cx));
            let spot = self.strip.icons.clone();
            self.open_picks(ICONS, &spot, &view, window, cx);
        }
    }

    /// Opens the list of components, or closes it.
    pub(super) fn open_parts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(board) = self.board().cloned() {
            let view = cx.new(|cx| Parts::new(&board, window, cx));
            let spot = self.strip.parts.clone();
            self.open_picks(PARTS, &spot, &view, window, cx);
        }
    }

    fn open_picks<V>(
        &mut self,
        key: &'static str,
        spot: &Spot,
        view: &Entity<V>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) where
        V: Render + Focusable + EventEmitter<Leave> + EventEmitter<Picked>,
    {
        cx.subscribe_in(view, window, |shell, _, picked: &Picked, window, cx| {
            shell.picked(picked, window, cx);
        })
        .detach();
        let place = Place::Under(spot.bounds());
        self.floats
            .update(cx, |floats, cx| floats.show(key, place, view, window, cx));
        cx.notify();
    }

    fn picked(&mut self, picked: &Picked, window: &mut Window, cx: &mut Context<Self>) {
        let Some(board) = self.board().cloned() else {
            return;
        };
        let ready = picked.ready.clone();
        board.update(cx, |board, cx| {
            board.with(cx, |hand| {
                if picked.is_put {
                    hand.put(&ready, Where::Usual);
                } else {
                    hand.take(Tool::Put(ready));
                }
            });
        });
        self.go_home(window, cx);
    }

    /// Something was dragged from a list to the page.
    pub(super) fn put_down(
        &mut self,
        carried: &Carried,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (Some(board), Some(spot)) = (self.board().cloned(), self.spot_at_mouse(window, cx))
        else {
            return;
        };
        board.update(cx, |board, cx| {
            board.with(cx, |hand| hand.put(&carried.ready, spot));
        });
    }

    /// The point of the canvas that the mouse is at.
    pub(super) fn spot_at_mouse(&self, window: &Window, cx: &Context<Self>) -> Option<Where> {
        let (bounds, at) = (self.canvas.read(cx).bounds(), window.mouse_position());
        let is_there = self.board().is_some() && bounds.contains(&at);
        let at = at - bounds.origin;
        is_there.then(|| Where::At(f64::from(at.x), f64::from(at.y)))
    }
}

#[cfg(test)]
#[path = "picks_tests.rs"]
mod tests;
