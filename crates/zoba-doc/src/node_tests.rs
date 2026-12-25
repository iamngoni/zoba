//
//  Zoba
//  node_tests.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

use proptest::prelude::*;

use super::*;

fn rect() -> impl Strategy<Value = Rect> {
    (-500.0..500.0, -500.0..500.0, 0.0..500.0, 0.0..500.0)
        .prop_map(|(x, y, w, h)| Rect::new(x, y, w, h))
}

#[test]
fn turning_a_box() {
    let wide = Rect::new(10.0, 20.0, 100.0, 40.0);
    assert_eq!(wide.turned(0.0), wide);
    let tall = wide.turned(90.0);
    let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
    assert!(
        near(tall.x, 40.0) && near(tall.y, -10.0) && near(tall.w, 40.0) && near(tall.h, 100.0),
        "{tall:?}"
    );
    let square = Rect::new(0.0, 0.0, 10.0, 10.0).turned(45.0);
    assert!(near(square.w, 200f64.sqrt()) && near(square.x, 5.0 - 200f64.sqrt() / 2.0));
}

#[test]
fn letters_are_raised_together_or_not() {
    let raised = |own: &[(&str, f32)]| {
        let runs = own.iter().map(|(text, raise)| TextRun {
            text: (*text).into(),
            style: Arc::new(TextStyle {
                raise: *raise,
                ..TextStyle::default()
            }),
        });
        Words {
            runs: runs.collect(),
            ..Words::plain("".into(), TextStyle::default())
        }
        .raised()
    };
    let is = |own: &[(&str, f32)], wanted: f32| {
        assert!((raised(own) - wanted).abs() < 1e-6, "{own:?}");
    };
    is(&[], 0.0);
    is(&[("H", 0.0)], 0.0);
    is(&[("H", 4.0)], 4.0);
    is(&[("H", 0.0), ("2", -3.0), ("O", 0.0)], 0.0);
    is(&[("H", -3.0), ("2", -3.0)], -3.0);
    is(&[("H", -3.0), ("", 0.0)], -3.0);
}

#[test]
fn sides_and_nodes() {
    assert!(Sides::all(2.0).is_even() && Sides::default().is_even());
    let odd = Sides {
        left: 3.0,
        ..Sides::all(2.0)
    };
    assert!(!odd.is_even());
    assert!((odd.most() - 3.0).abs() < 1e-9);
    let mut frame = Node::new("frame001".parse().expect("a path"), "Frame", Shape::Frame);
    frame.children.push(Node::new(
        "frame001/rect0001".parse().expect("a path"),
        "Rect",
        Shape::Rect,
    ));
    assert_eq!(frame.count(), 2);
    assert_eq!(
        frame
            .find(&"frame001/rect0001".parse().expect("a path"))
            .map(|node| &*node.name),
        Some("Rect")
    );
    assert!(frame.find(&"n0where1".parse().expect("a path")).is_none());
    let mut seen = Vec::new();
    frame.walk(&mut |node| seen.push(node.name.to_string()));
    assert_eq!(seen, ["Frame", "Rect"]);
    frame.rect = Rect::new(0.0, 0.0, 10.0, 20.0);
    frame.rotate = 90.0;
    assert!((frame.bounds().w - 20.0).abs() < 1e-9);
}

proptest! {
    #![proptest_config(zoba_file::testing::config(256))]

    #[test]
    fn a_union_holds_both(a in rect(), b in rect()) {
        let all = a.union(&b);
        prop_assert_eq!(all, b.union(&a));
        for part in [a, b] {
            prop_assert!(all.x <= part.x && all.y <= part.y && all.right() >= part.right() - 1e-9 && all.bottom() >= part.bottom() - 1e-9);
        }
    }

    #[test]
    fn boxes_overlap_when_a_corner_is_shared(a in rect(), b in rect(), x in 0.0..1.0f64, y in 0.0..1.0f64) {
        prop_assert_eq!(a.overlaps(&b), b.overlaps(&a));
        let (px, py) = (a.x + a.w * x, a.y + a.h * y);
        if a.holds(px, py) && b.holds(px, py) {
            prop_assert!(a.overlaps(&b));
        }
    }

    #[test]
    fn turning_keeps_the_middle(a in rect(), degrees in -720.0..720.0f64) {
        let turned = a.turned(degrees);
        let ((x, y), (tx, ty)) = (a.center(), turned.center());
        prop_assert!((x - tx).abs() < 1e-6 && (y - ty).abs() < 1e-6);
        prop_assert!(turned.w * turned.w + turned.h * turned.h >= a.w * a.w + a.h * a.h - 1e-6);
        let half = a.turned(180.0);
        prop_assert!((half.w - a.w).abs() < 1e-6 && (half.h - a.h).abs() < 1e-6);
    }

    #[test]
    fn moving_and_growing(a in rect(), x in -9.0..9.0f64, by in 0.0..9.0f64) {
        prop_assert!((a.moved(x, 0.0).x - a.x - x).abs() < 1e-9);
        let grown = a.grown(by);
        prop_assert!((grown.w - a.w - by * 2.0).abs() < 1e-9 && (grown.center().0 - a.center().0).abs() < 1e-9);
    }
}
