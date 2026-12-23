//
//  Zoba
//  share_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use proptest::{collection::vec, prelude::*};

use super::*;

const ANY: Limits = (0.0, f64::INFINITY);

#[test]
fn shares_equally_within_limits() {
    assert_eq!(share(90.0, &[ANY; 3]), [30.0; 3]);
    assert_eq!(share(90.0, &[(0.0, 10.0), ANY, ANY]), [10.0, 40.0, 40.0]);
    assert_eq!(
        share(90.0, &[(60.0, f64::INFINITY), ANY, ANY]),
        [60.0, 15.0, 15.0]
    );
    assert_eq!(
        share(90.0, &[(60.0, 70.0), (0.0, 10.0), ANY]),
        [60.0, 10.0, 20.0]
    );
    assert_eq!(
        share(-5.0, &[ANY, (8.0, 9.0)]),
        [0.0, 8.0],
        "there is nothing to share, but the least is still the least"
    );
    assert_eq!(share(90.0, &[]), [] as [f64; 0]);
    assert!((within(5.0, (8.0, 3.0)) - 8.0).abs() < 1e-9);
}

#[test]
fn spreads_layers_along_a_line() {
    let at = |justify, room, gap| {
        let spread = spread(justify, room, 60.0, 3, gap);
        (spread.start, spread.between)
    };
    assert_eq!(at(Justify::Start, 100.0, Some(5.0)), (0.0, 5.0));
    assert_eq!(at(Justify::Center, 100.0, Some(5.0)), (15.0, 5.0));
    assert_eq!(at(Justify::End, 100.0, Some(5.0)), (30.0, 5.0));
    assert_eq!(at(Justify::Between, 100.0, None), (0.0, 20.0));
    assert_eq!(at(Justify::Between, 100.0, Some(5.0)), (0.0, 20.0));
    assert_eq!(at(Justify::Around, 90.0, None), (5.0, 10.0));
    assert_eq!(at(Justify::Evenly, 100.0, None), (10.0, 10.0));
    // Too little room.
    assert_eq!(at(Justify::Center, 40.0, None), (-10.0, 0.0));
    assert_eq!(at(Justify::End, 40.0, None), (-20.0, 0.0));
    assert_eq!(
        at(Justify::Between, 40.0, None),
        (0.0, -10.0),
        "they overlap evenly"
    );
    assert_eq!(
        at(Justify::Between, 40.0, Some(5.0)),
        (0.0, 5.0),
        "a gap is the least there can be"
    );
    let one = spread(Justify::Between, 100.0, 60.0, 1, None);
    assert_eq!((one.start, one.between), (0.0, 0.0));
}

proptest! {
    #![proptest_config(zoba_file::testing::config(256))]

    #[test]
    fn shares_add_up(room in 0.0..1000.0f64, limits in vec((0.0..100.0f64, 0.0..400.0f64), 1..8)) {
        let limits: Vec<Limits> = limits.into_iter().map(|(least, more)| (least, least + more)).collect();
        let sizes = share(room, &limits);
        let (least, most): (f64, f64) = limits.iter().fold((0.0, 0.0), |(a, b), (least, most)| (a + least, b + most));
        prop_assert!((sizes.iter().sum::<f64>() - room.clamp(least, most)).abs() < 1e-6, "{sizes:?}");
        for (size, limits) in sizes.iter().zip(&limits) {
            prop_assert!(*size >= limits.0 - 1e-9 && *size <= limits.1 + 1e-9);
        }
    }
}
