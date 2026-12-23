//
//  Zoba
//  flow_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use proptest::{collection::vec, prelude::*};

use super::*;

fn on_lines(advances: &[Option<f64>], gap: f64, room: Option<f64>) -> Vec<(usize, usize)> {
    lines(advances, gap, room)
        .into_iter()
        .map(|line| (line.start, line.end))
        .collect()
}

#[test]
fn breaks_where_the_next_does_not_fit() {
    let some = |advances: &[f64]| advances.iter().copied().map(Some).collect::<Vec<_>>();
    assert_eq!(
        on_lines(&some(&[40.0, 40.0, 40.0]), 10.0, Some(100.0)),
        [(0, 2), (2, 3)]
    );
    assert_eq!(on_lines(&some(&[40.0, 40.0, 40.0]), 10.0, None), [(0, 3)]);
    assert_eq!(
        on_lines(&some(&[45.0, 45.0]), 10.0, Some(100.0)),
        [(0, 2)],
        "an exact fit stays"
    );
    assert_eq!(
        on_lines(&some(&[200.0, 10.0, 200.0]), 10.0, Some(100.0)),
        [(0, 1), (1, 2), (2, 3)]
    );
    assert_eq!(
        on_lines(
            &[None, Some(60.0), None, Some(60.0), None],
            0.0,
            Some(100.0)
        ),
        [(0, 3), (3, 5)],
        "layers that aren't in the row don't count"
    );
    assert_eq!(on_lines(&[], 0.0, Some(100.0)), []);
    assert_eq!(on_lines(&[], 0.0, None), []);
}

proptest! {
    #![proptest_config(zoba_file::testing::config(256))]

    #[test]
    fn every_child_is_on_one_line(advances in vec(proptest::option::of(0.0..90.0f64), 0..20), gap in 0.0..20.0f64) {
        let lines = lines(&advances, gap, Some(100.0));
        prop_assert_eq!(lines.iter().cloned().flatten().collect::<Vec<_>>(), (0..advances.len()).collect::<Vec<_>>());
        for line in lines {
            let on_it: Vec<f64> = advances[line].iter().flatten().copied().collect();
            #[expect(clippy::cast_precision_loss, reason = "few of them")]
            let used = on_it.iter().sum::<f64>() + gap * on_it.len().saturating_sub(1) as f64;
            prop_assert!(used <= 100.01);
        }
    }
}
