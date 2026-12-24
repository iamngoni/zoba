//
//  Zoba
//  finding.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The palette in the window, and what comes of choosing something there.

use gpui_kit::{AppContext as _, Context, Window};

use super::Shell;
use crate::{
    palette::{Chosen, Does, Palette},
    ui::floats::Place,
};

impl Shell {
    /// Lets somebody find anything, or closes that.
    pub(super) fn open_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Whatever is chosen is for what is selected on the canvas.
        self.go_home(window, cx);
        let board = self.board().cloned();
        let view = cx.new(|cx| Palette::new(&self.desk, board.as_ref(), window, cx));
        cx.subscribe_in(&view, window, |_, _, chosen: &Chosen, window, cx| {
            Self::chosen(chosen.clone(), window, cx);
        })
        .detach();
        self.floats.update(cx, |floats, cx| {
            floats.show("palette", Place::Top, &view, window, cx);
        });
    }

    /// Does what was chosen, once the palette has gone: the keyboard is back
    /// where it was then.
    fn chosen(chosen: Chosen, window: &mut Window, cx: &mut Context<Self>) {
        cx.defer_in(window, move |shell, window, cx| match chosen.does() {
            Does::Act(action) => window.dispatch_action(action.boxed_clone(), cx),
            Does::Layer(path) => {
                shell.layers.update(cx, |layers, cx| layers.go_to(path, cx));
            }
            Does::Page(page) => {
                if let Some(board) = shell.board() {
                    board.update(cx, |board, cx| board.turn_to(*page, cx));
                }
            }
            Does::Design(path) => shell.open_design(path.clone(), window, cx),
        });
    }
}
