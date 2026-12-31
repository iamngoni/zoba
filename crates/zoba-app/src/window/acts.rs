//
//  Zoba
//  acts.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What everything in the menus and on the keyboard does.

use gpui_kit::{
    AppContext as _, Context, Div, InteractiveElement as _, Stateful, Window,
    prelude::FluentBuilder as _,
};
use zoba_engine::Author;
use zoba_hand::{Act, Spot};

use super::Shell;
use crate::{board::Board, exporter::Source, keys, ui::floats::Place};

impl Shell {
    /// Hears everything from the menus.
    pub(super) fn hear_actions(own: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        own.on_action(cx.listener(|shell, keys::Do(act), _, cx| shell.act(*act, cx)))
            .on_action(cx.listener(|shell, keys::DoFromMenu(act), _, cx| shell.act(*act, cx)))
            .on_action(cx.listener(|shell, keys::Take(kind), window, cx| {
                shell.take(*kind, window, cx);
            }))
            .on_action(cx.listener(|shell, keys::TakeFromMenu(kind), window, cx| {
                shell.take(*kind, window, cx);
            }))
            .on_action(cx.listener(|shell, _: &keys::Undo, _, cx| {
                if shell.board().is_some() {
                    shell.with_board(cx, Board::undo);
                } else {
                    shell.bring_back(cx);
                }
            }))
            .on_action(cx.listener(|shell, _: &keys::Redo, _, cx| {
                shell.with_board(cx, Board::redo);
            }))
            .on_action(cx.listener(|shell, _: &keys::FindLayer, window, cx| {
                if shell.board().is_none() {
                    let home = shell.home.clone();
                    home.update(cx, |home, cx| home.begin_to_find(window, cx));
                    return;
                }
                shell.has_panels = true;
                shell
                    .layers
                    .update(cx, |layers, cx| layers.begin_to_find(window, cx));
                cx.notify();
            }))
            .on_action(cx.listener(|shell, _: &keys::Rename, window, cx| {
                let first = shell.board().and_then(|board| {
                    let hand = board.read(cx).hand();
                    hand.picked().first().cloned()
                });
                if let Some(path) = first {
                    shell
                        .layers
                        .update(cx, |layers, cx| layers.begin_to_name(&path, window, cx));
                }
            }))
            .on_action(cx.listener(|shell, _: &keys::Play, window, cx| shell.play(window, cx)))
            .on_action(cx.listener(|shell, _: &keys::Panels, _, cx| {
                shell.has_panels = !shell.has_panels;
                cx.notify();
            }))
            .on_action(cx.listener(|shell, _: &keys::Home, window, cx| {
                shell.turn_home(window, cx);
            }))
            .on_action(cx.listener(|shell, _: &keys::NextTab, window, cx| {
                shell.turn_by(1, window, cx);
            }))
            .on_action(cx.listener(|shell, _: &keys::PreviousTab, window, cx| {
                shell.turn_by(-1, window, cx);
            }))
            .on_action(cx.listener(|shell, _: &keys::CloseDesign, window, cx| {
                // The start screen goes from in front of a design, too.
                match (shell.front, shell.left()) {
                    (Some(at), _) => shell.close(at, window, cx),
                    (None, Some(at)) => shell.turn_to(at, window, cx),
                    (None, None) => window.remove_window(),
                }
            }))
            .on_action(cx.listener(|shell, _: &keys::Save, _, cx| shell.save(cx)))
            .on_action(|_: &keys::Minimize, window, _| window.minimize_window())
            .map(|own| Self::hear_files(own, cx))
            .map(|own| Self::hear_clipboard(own, cx))
    }

    /// What is about files, and about Zoba itself.
    fn hear_files(own: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        own.on_action(cx.listener(|shell, _: &keys::NewDesign, window, cx| {
            shell.new_design(window, cx);
        }))
        .on_action(cx.listener(|shell, _: &keys::OpenDesign, window, cx| {
            shell.choose_files(window, cx);
        }))
        .on_action(cx.listener(|shell, _: &keys::Import, window, cx| {
            shell.choose_files(window, cx);
        }))
        .on_action(cx.listener(|shell, _: &keys::ImportPage, window, cx| {
            shell.open_import(window, cx);
        }))
        .on_action(cx.listener(|shell, _: &keys::PlacePicture, window, cx| {
            shell.choose_pictures(window, cx);
        }))
        .on_action(cx.listener(|shell, _: &keys::Icons, window, cx| {
            shell.open_icons(window, cx);
        }))
        .on_action(cx.listener(|shell, _: &keys::Components, window, cx| {
            shell.open_parts(window, cx);
        }))
        .on_action(
            cx.listener(|shell, _: &keys::ComponentsFromMenu, window, cx| {
                shell.open_parts(window, cx);
            }),
        )
        .on_action(cx.listener(|shell, _: &keys::MoveDesign, window, cx| {
            shell.move_design(window, cx);
        }))
        .on_action(cx.listener(|shell, _: &keys::CopyDesign, window, cx| {
            shell.copy_design(window, cx);
        }))
        .on_action(cx.listener(|shell, _: &keys::ShowFile, _, cx| {
            if let Some(board) = shell.board() {
                let path = board.read(cx).design().path();
                cx.reveal_path(&path);
            }
        }))
        .on_action(cx.listener(|shell, _: &keys::Settings, window, cx| {
            shell.open_settings(window, cx);
        }))
        .on_action(cx.listener(|shell, _: &keys::CheckForUpdates, window, cx| {
            shell.check_for_updates(window, cx);
        }))
        .on_action(cx.listener(|shell, _: &keys::WhatsNew, window, cx| {
            shell.open_news(window, cx);
        }))
        .on_action(cx.listener(|shell, _: &keys::Variables, window, cx| {
            shell.open_variables(window, cx);
        }))
        .on_action(cx.listener(|shell, _: &keys::Export, window, cx| {
            let place = Place::UnderRight(shell.strip.export.bounds());
            shell.open_export(place, window, cx);
        }))
        .on_action(cx.listener(|shell, _: &keys::Palette, window, cx| {
            shell.open_palette(window, cx);
        }))
        .on_action(cx.listener(|shell, _: &keys::History, window, cx| {
            shell.open_history(None, window, cx);
        }))
    }

    /// What is about the clipboard.
    fn hear_clipboard(own: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        own.on_action(cx.listener(|shell, _: &keys::Copy, _, cx| shell.copy(false, cx)))
            .on_action(cx.listener(|shell, _: &keys::Cut, _, cx| shell.copy(true, cx)))
            .on_action(cx.listener(|shell, _: &keys::Paste, window, cx| {
                shell.paste(Spot::Usual, window, cx);
            }))
            .on_action(cx.listener(|shell, _: &keys::PasteOver, window, cx| {
                shell.paste(Spot::Over, window, cx);
            }))
            .on_action(cx.listener(|shell, _: &keys::PasteInstead, window, cx| {
                shell.paste(Spot::Instead, window, cx);
            }))
            .on_action(cx.listener(|shell, _: &keys::CopyLook, _, cx| shell.copy_look(cx)))
            .on_action(cx.listener(|shell, _: &keys::PasteLook, _, cx| shell.paste_look(cx)))
            .on_action(cx.listener(|shell, _: &keys::CopyPicture, _, cx| shell.copy_picture(cx)))
            .on_action(cx.listener(|shell, _: &keys::CopyStyles, _, cx| {
                shell.copy_code("CSS", Source::styles, cx);
            }))
            .on_action(cx.listener(|shell, _: &keys::CopyDrawing, _, cx| {
                shell.copy_code("SVG", Source::drawing, cx);
            }))
            .on_action(
                cx.listener(|shell, _: &keys::CopyReference, _, cx| shell.copy_reference(cx)),
            )
    }

    fn with_board(
        &self,
        cx: &mut Context<Self>,
        work: impl FnOnce(&mut Board, &mut Context<Board>),
    ) {
        if let Some(board) = self.board() {
            board.update(cx, work);
        }
    }

    /// Does one of the things in the hand's list.
    fn act(&self, act: Act, cx: &mut Context<Self>) {
        self.canvas.update(cx, |canvas, cx| canvas.act(act, cx));
    }

    /// Takes a tool.
    fn take(&mut self, kind: keys::Kind, window: &mut Window, cx: &mut Context<Self>) {
        self.with_board(cx, |board, cx| {
            board.with(cx, |hand| hand.take(kind.tool()));
        });
        self.go_home(window, cx);
    }

    fn turn_by(&mut self, by: isize, window: &mut Window, cx: &mut Context<Self>) {
        let count = self.boards.len();
        let next = match self.front {
            Some(_) if count < 2 => return,
            Some(at) => (at + count).saturating_add_signed(by) % count,
            // The start screen comes before the first and after the last.
            None if by > 0 => 0,
            None => count.saturating_sub(1),
        };
        self.turn_to(next, window, cx);
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        let Some(board) = self.board().cloned() else {
            return;
        };
        board.update(cx, |board, cx| {
            board.with(cx, zoba_hand::Hand::keep_tried);
        });
        let design = board.read(cx).design().clone();
        // Writing a big file takes a moment.
        cx.spawn(async move |shell, cx| {
            let saved = cx.background_spawn(async move { design.save() }).await;
            let told = shell.update(cx, |shell, cx| {
                if let Err(trouble) = saved {
                    shell.say(format!("This wasn't saved: {trouble}."), true, cx);
                }
                cx.notify();
            });
            told.ok();
        })
        .detach();
    }

    /// Closes a tab. The design is saved first.
    pub fn close(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.close_tab(at, window, cx);
    }

    /// The same. Says whether it is closed: a design that can't be saved stays
    /// open, and then the window says so.
    pub(super) fn close_tab(
        &mut self,
        at: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some((board, _)) = self.boards.get(at) else {
            return false;
        };
        let board = board.clone();
        board.update(cx, |board, cx| {
            board.with(cx, zoba_hand::Hand::keep_tried);
        });
        let design = board.read(cx).design().clone();
        if let Err(trouble) = self.desk.engine().close(&design, &Author::User) {
            self.say(format!("This stays open. {trouble}."), true, cx);
            return false;
        }
        self.cover(&board, true, cx);
        self.covered.remove(&board.entity_id());
        drop(self.boards.remove(at));
        self.layers
            .update(cx, |layers, _| layers.forget(board.entity_id()));
        // Whoever closes one at the start screen stays there.
        let next = self.front.map(|front| {
            if front > at || front == self.boards.len() {
                front.saturating_sub(1)
            } else {
                front
            }
        });
        self.turn(next, window, cx);
        true
    }
}
