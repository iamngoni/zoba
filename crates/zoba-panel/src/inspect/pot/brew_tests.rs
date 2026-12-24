//
//  Zoba
//  brew_tests.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for making one paint out of another.

use proptest::prelude::*;
use zoba_doc::{Resolver, testing::blank};
use zoba_file::{Paint, Theme, testing::config};

use super::*;

/// What a paint comes to.
fn seen(kind: &PaintKind) -> FillKind {
    let doc = blank();
    let paint = Paint::from(kind.clone());
    let fill = Resolver::new(&doc).paint(&paint, &Theme::default());
    fill.unwrap().kind
}

fn color() -> impl Strategy<Value = Color> {
    any::<[u8; 4]>().prop_map(|[r, g, b, a]| Color::rgb(r, g, b).with_alpha(a))
}

fn line() -> impl Strategy<Value = PaintKind> {
    let stop = (color(), 0..=100_u8).prop_map(|(color, at)| Stop {
        color: Bind::Is(color),
        at: Bind::Is(real(f64::from(at) / 100.0)),
    });
    proptest::collection::vec(stop, 2..7).prop_map(|stops| PaintKind::Linear {
        from: point((0.5, 0.0)),
        to: point((0.5, 1.0)),
        stretch: false,
        stops,
    })
}

fn mesh() -> impl Strategy<Value = PaintKind> {
    let size = (2..6_u8, 2..6_u8, any::<bool>());
    size.prop_flat_map(|(columns, rows, has_points)| {
        let count = usize::from(columns) * usize::from(rows);
        let place = (0..=100_u8, 0..=100_u8).prop_map(|(x, y)| MeshPoint {
            at: point((f64::from(x) / 100.0, f64::from(y) / 100.0)),
            handles: [None; 4],
        });
        let points = if has_points { count } else { 0 };
        (
            proptest::collection::vec(color().prop_map(Bind::Is), count),
            proptest::collection::vec(place, points),
        )
            .prop_map(move |(colors, points)| PaintKind::Mesh {
                columns,
                rows,
                colors,
                points,
            })
    })
}

const GRADIENTS: [Sort; 3] = [Sort::Linear, Sort::Radial, Sort::Angular];

proptest! {
    #![proptest_config(config(200))]

    #[test]
    fn colours_stay_when_only_the_kind_changes(line in line(), to in 0..3_usize, stop in 0..9_usize) {
        let new = turned(&line, &seen(&line), GRADIENTS[to], 0).unwrap();
        prop_assert_eq!(stops(&new), stops(&line));
        let mesh = turned(&line, &seen(&line), Sort::Mesh, 0).unwrap();
        prop_assert_eq!(colors(&seen(&mesh)).len(), 4);
        // Whatever it is, one that it has is left.
        let one = turned(&line, &seen(&line), Sort::Solid, stop).unwrap();
        let PaintKind::Solid(Bind::Is(left)) = one else { panic!("{one:?}") };
        prop_assert!(colors(&seen(&line)).contains(&left));
        let back = turned(&mesh, &seen(&mesh), Sort::Linear, 0).unwrap();
        prop_assert_eq!(colors(&seen(&back)), colors(&seen(&mesh)));
    }

    #[test]
    fn a_line_goes_the_way_it_was_told(angle in 0.0..360.0_f64, w in 1.0..4000.0_f64, h in 1.0..4000.0_f64) {
        let (from, to) = line_at(angle, (w, h));
        let far = (angle_of(&from, &to, (w, h)) - angle).rem_euclid(360.0);
        // The file keeps five decimals.
        let much = 0.02 + (w / h).max(h / w) * 0.01;
        prop_assert!(far.min(360.0 - far) < much, "{angle} came back {far} away");
        // It goes through the middle.
        for side in 0..2 {
            prop_assert!((from[side].get() + to[side].get() - 1.0).abs() < 1e-4);
        }
    }

    #[test]
    fn a_mesh_keeps_its_corners(own in mesh(), columns in 2..=16_usize, rows in 2..=16_usize) {
        let new = resized(&own, &seen(&own), columns, rows).unwrap();
        let (PaintKind::Mesh { columns: was, rows: high, colors: old, points: from },
            PaintKind::Mesh { colors: now, points: to, .. }) = (&own, &new) else {
            panic!("a mesh stays a mesh");
        };
        prop_assert_eq!(now.len(), columns * rows);
        prop_assert_eq!(to.len(), if from.is_empty() { 0 } else { columns * rows });
        let (was, high) = (usize::from(*was), usize::from(*high));
        for (down, row) in [(0, 0), (high - 1, rows - 1)] {
            for (across, column) in [(0, 0), (was - 1, columns - 1)] {
                let (before, after) = (down * was + across, row * columns + column);
                prop_assert_eq!(&now[after], &old[before]);
                if let (Some(before), Some(after)) = (from.get(before), to.get(after)) {
                    prop_assert_eq!(before.at, after.at);
                }
            }
        }
        // Nothing changes when it has as many already.
        prop_assert_eq!(resized(&own, &seen(&own), was, high), Some(own));
    }
}

#[test]
fn only_a_mesh_has_points() {
    let plain = PaintKind::Solid(Bind::Is(Color::BLACK));
    assert_eq!(resized(&plain, &seen(&plain), 3, 3), None);
    assert!(colors(&FillKind::Missing("gone-000000".parse().unwrap())).is_empty());
    // A line without a length goes down, as in CSS.
    let at = point((0.5, 0.5));
    assert!((angle_of(&at, &at, (10.0, 10.0)) - 180.0).abs() < 1e-9);
}
