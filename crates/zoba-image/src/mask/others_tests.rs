//
//  Zoba
//  others_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for finding what stands out on Linux and Windows.

use std::sync::atomic::{AtomicUsize, Ordering};

use proptest::prelude::*;
use skia_safe::Color;
use tempfile::tempdir;
use zoba_file::testing::config;

use super::*;
use crate::{
    net::CantFetch,
    testing::{drawn, paint},
};

/// A web with one thing in it, which counts how often it is asked for.
#[derive(Debug, Default)]
struct One(Option<Vec<u8>>, AtomicUsize);

impl Net for One {
    fn get(&self, address: &str, _: u64) -> Result<Vec<u8>, CantFetch> {
        self.1.fetch_add(1, Ordering::Relaxed);
        let own = self.0.clone();
        own.ok_or_else(|| CantFetch::Unreachable(address.to_owned(), "no network".to_owned()))
    }
}

#[test]
fn it_is_fetched_once_and_only_when_it_is_the_right_one() {
    let kept = tempdir().unwrap();
    let path = kept.path().join("models/own.onnx");
    let sum: [u8; 32] = Sha256::digest(b"the one").into();
    let ask = |net: &One| model(&path, net, sum).map_err(|why| why.to_string());
    let none = ask(&One::default()).unwrap_err();
    assert!(
        none.contains("26 MB") && none.contains("no network"),
        "{none}"
    );
    let other = ask(&One(Some(b"another".to_vec()), AtomicUsize::new(0)));
    assert!(other.unwrap_err().contains("something else"));
    assert!(!path.exists());
    let net = One(Some(b"the one".to_vec()), AtomicUsize::new(0));
    for _ in 0..2 {
        assert_eq!(ask(&net).unwrap(), b"the one");
    }
    assert_eq!(net.1.load(Ordering::Relaxed), 1);
    // What somebody has broken is fetched again.
    fs::write(&path, "the o").unwrap();
    assert_eq!(ask(&net).unwrap(), b"the one");
    assert_eq!(net.1.load(Ordering::Relaxed), 2);
    // It works where nothing can be kept.
    let taken = path.join("under/a/file");
    assert_eq!(model(&taken, &net, sum).unwrap(), b"the one");
}

#[test]
fn it_is_kept_where_things_can_be_deleted() {
    let own = folder(Some(PathBuf::from("/scratch"))).unwrap();
    assert_eq!(own, Path::new("/scratch/.cache/zoba/models"));
    let usual = if cfg!(windows) {
        "Zoba/models"
    } else {
        "zoba/models"
    };
    assert!(folder(None).unwrap().ends_with(usual));
}

/// A field of a message, the way such files are written: its number, and
/// bytes.
fn field(number: u8, bytes: &[u8]) -> Vec<u8> {
    let long = u8::try_from(bytes.len()).unwrap();
    // Lengths from 128 on take two bytes.
    let long = if long < 128 {
        vec![long]
    } else {
        vec![long, 1]
    };
    [&[number << 3 | 2][..], &long, bytes].concat()
}

/// A field with a number in it.
fn number(field: u8, value: u8) -> Vec<u8> {
    vec![field << 3, value]
}

/// A network that says how bright a picture is: the largest of its colours.
fn bright() -> Vec<u8> {
    let axes = [field(1, b"axes"), number(8, 1)];
    // The kind of an attribute has the number 20, which takes two bytes.
    let axes = [&axes[0][..], &axes[1], &[0xA0, 1, 7]].concat();
    let keep = [&field(1, b"keepdims")[..], &number(3, 1), &[0xA0, 1, 2]].concat();
    let node = [
        field(1, b"in"),
        field(2, b"out"),
        field(4, b"ReduceMax"),
        field(5, &axes),
        field(5, &keep),
    ]
    .concat();
    let end = |name: &[u8]| field(1, name);
    let graph = [
        field(1, &node),
        field(2, b"bright"),
        field(11, &end(b"in")),
        field(12, &end(b"out")),
    ]
    .concat();
    let version = number(2, 13);
    [number(1, 8), field(7, &graph), field(8, &version)].concat()
}

#[test]
fn what_the_network_says_is_as_large_as_the_picture() {
    let picture = drawn((300, 200), Color::BLACK, |canvas| {
        canvas.draw_rect(skia_safe::Rect::from_wh(150.0, 200.0), &paint(Color::WHITE));
    });
    let mask = front(&picture, bright()).unwrap();
    assert_eq!(mask.len(), 300 * 200);
    let at = |x: usize, y: usize| mask[y * 300 + x];
    assert!(at(20, 20) > 0.95 && at(140, 190) > 0.95);
    assert!(at(160, 10) < 0.05 && at(290, 190) < 0.05);
    let nothing = drawn((90, 60), Color::BLACK, |_| {});
    assert_eq!(front(&nothing, bright()), Err(CantMask::Nothing));
    let broken = front(&picture, b"no network".to_vec()).unwrap_err();
    assert!(matches!(broken, CantMask::Failed(_)));
}

proptest! {
    #![proptest_config(config(64))]

    #[test]
    fn sizes_suit_the_network(width in 1usize..9_000, height in 1usize..9_000) {
        let (w, h) = size(width, height);
        prop_assert!(w % STEP == 0 && h % STEP == 0 && w > 0 && h > 0);
        prop_assert!(w.max(h) <= LONGEST && w.min(h) <= SIDE);
    }

    #[test]
    fn stretching_stays_between_what_was_there(
        (from, mask) in (1usize..9, 1usize..9).prop_flat_map(|from| {
            (Just(from), prop::collection::vec(0.0f32..=1.0, from.0 * from.1))
        }),
        to in (1usize..30, 1usize..30),
    ) {
        let all = stretched(&mask, from, to);
        prop_assert_eq!(all.len(), to.0 * to.1);
        let least = mask.iter().copied().fold(f32::MAX, f32::min);
        let most = mask.iter().copied().fold(0.0, f32::max);
        prop_assert!(all.iter().all(|own| (least - 1e-5..=most + 1e-5).contains(own)));
    }
}
