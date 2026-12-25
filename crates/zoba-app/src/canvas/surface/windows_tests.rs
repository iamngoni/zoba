//
//  Zoba
//  windows_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for the canvas under a window.

use std::{
    sync::{
        Condvar,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
};

use skia_safe::{Canvas, gpu::DirectContext};

use super::*;
use crate::{
    canvas::surface::{Mail, Viewport},
    testing::{Hidden as Seat, one_by_one},
};

/// Paints nothing, again and again.
struct Busy<'a> {
    forgot: &'a AtomicUsize,
}

impl Painter for Busy<'_> {
    fn paint(&mut self, _: &Canvas, _: Option<&mut DirectContext>, _: Viewport) -> Next {
        Next::Again
    }

    fn forget(&mut self) {
        self.forgot.fetch_add(1, Ordering::SeqCst);
    }
}

fn shared() -> Arc<Shared> {
    let viewport = Viewport {
        width: 200,
        height: 100,
        scale: 1.0,
    };
    let mail = Mail {
        viewport: Some(viewport),
        dirty: true,
        ..Mail::default()
    };
    Arc::new(Shared {
        mail: Mutex::new(mail),
        wake: Condvar::new(),
    })
}

/// What the window was told about frames under it, and how often the painter
/// was told that its card is gone.
fn drawn(window: isize, cards: Cards, until: u64) -> (Vec<bool>, usize) {
    let shared = shared();
    let spots = Spots {
        shared: Some(Arc::clone(&shared)),
        ..Spots::default()
    };
    let forgot = AtomicUsize::new(0);
    let told = thread::scope(|scope| {
        let direct = Direct {
            window,
            cards,
            spots: spots.clone(),
        };
        let (shared, forgot) = (&shared, &forgot);
        let drawing = scope.spawn(move || {
            let mut told = Vec::new();
            let mut painter = Busy { forgot };
            direct.draw(shared, &mut painter, &mut |own| told.push(own));
            told
        });
        let since = Instant::now();
        while shared.lock().stats.frames < until {
            assert!(since.elapsed() < Duration::from_secs(60), "no frames");
            thread::sleep(Duration::from_millis(5));
            // Somebody makes the window larger meanwhile.
            spots.change(|own| own.window.0 += 9);
        }
        if until > 0 {
            shared.lock().stop = true;
            shared.wake.notify_one();
        }
        drawing.join().unwrap()
    });
    (told, forgot.load(Ordering::SeqCst))
}

#[test]
fn frames_go_under_the_window_until_nobody_wants_any() {
    let _alone = one_by_one();
    let seat = Seat::new();
    let window = seat.0.0.expose_provenance().cast_signed();
    assert_eq!(drawn(window, Cards::Played, 20), (vec![true], 1));
}

#[test]
fn without_a_card_pictures_are_made() {
    let _alone = one_by_one();
    for cards in [Cards::Played, Cards::Real] {
        assert_eq!(drawn(0, cards, 0), (vec![false], 0));
    }
}

#[test]
fn a_new_place_asks_for_a_new_frame() {
    let shared = shared();
    shared.lock().dirty = false;
    let lens = Lens(Spots {
        shared: Some(Arc::clone(&shared)),
        ..Spots::default()
    });
    lens.set_ground(Color::WHITE);
    assert!(std::mem::take(&mut shared.lock().dirty));
    lens.set_ground(Color::WHITE);
    assert!(!shared.lock().dirty);
    assert!(format!("{lens:?}").contains("ground"));
}

#[test]
fn the_pointer_can_be_hidden() {
    const { assert!(Hidden::WORKS) };
    drop(Hidden::hide());
}
