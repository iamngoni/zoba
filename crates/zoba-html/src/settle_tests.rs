//
//  Zoba
//  settle_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for getting layers to come out as they are on the page.

use proptest::prelude::*;
use serde_json::json;
use zoba_doc::Rect;
use zoba_file::testing::config;

use super::*;
use crate::{
    arrange::arrange,
    piece::{Flow, Hint, Name, Piece, Side, What, tidy},
    testing::studio,
};

/// How far from its place anything ends up. Lines may take a unit away at
/// their start and another between two things. In 30,000 pages like these it
/// was never more.
const FARTHEST: f64 = 2.5;

/// Something on a page that no browser has seen.
#[derive(Clone, Debug)]
enum Own {
    Box(f64, f64),
    /// Others one after another.
    Line {
        is_row: bool,
        gap: f64,
        padding: [f64; 4],
        align: Align,
        is_seen: bool,
        kids: Vec<Own>,
    },
    /// Others wherever they are.
    Loose {
        size: (f64, f64),
        is_seen: bool,
        kids: Vec<((f64, f64), Own)>,
    },
}

/// Puts things on a page, and remembers where each is that can be seen.
struct Pen {
    /// Whether the page tells how it was laid out.
    is_told: bool,
    seen: Vec<Rect>,
    paint: i64,
}

impl Own {
    fn size(&self) -> (f64, f64) {
        match self {
            Self::Box(w, h) => (*w, *h),
            Self::Loose { size, .. } => *size,
            Self::Line {
                is_row,
                gap,
                padding: [top, right, bottom, left],
                kids,
                ..
            } => {
                let sizes = kids.iter().map(Self::size);
                let (mut along, mut across) = (-gap, 0.0_f64);
                for (w, h) in sizes {
                    let (one, other) = if *is_row { (w, h) } else { (h, w) };
                    along += one + gap;
                    across = across.max(other);
                }
                let (w, h) = if *is_row {
                    (along, across)
                } else {
                    (across, along)
                };
                (w + left + right, h + top + bottom)
            }
        }
    }
}

impl Pen {
    fn put(&mut self, own: &Own, (x, y): (f64, f64)) -> Piece {
        let (w, h) = own.size();
        let rect = Rect::new(x, y, w, h);
        self.paint += 32;
        let mut piece = Piece {
            rect,
            paint: self.paint,
            ..Piece::default()
        };
        let is_seen = match own {
            Own::Box(..) => true,
            Own::Line { is_seen, .. } | Own::Loose { is_seen, .. } => *is_seen,
        };
        if is_seen {
            piece.name = Name::new(self.seen.len().to_string(), u8::MAX);
            piece.set("fill", "#2D6BFF");
            self.seen.push(rect);
        }
        match own {
            Own::Box(..) => {
                piece.set("type", "rect");
                piece.what = What::Layer;
                piece.hint.w = Side::Is;
                piece.hint.h = Side::Is;
            }
            Own::Loose { kids, .. } => {
                let kids = kids.iter();
                let kids = kids.map(|(at, own)| self.put(own, (x + at.0, y + at.1)));
                piece.what = What::Holds(kids.collect());
                piece.hint.w = Side::Is;
                piece.hint.h = Side::Is;
            }
            Own::Line {
                is_row,
                gap,
                padding,
                align,
                kids,
                ..
            } => {
                let [top, right, bottom, left] = *padding;
                let room = if *is_row {
                    h - top - bottom
                } else {
                    w - left - right
                };
                let mut at = if *is_row { left } else { top };
                let mut all = Vec::new();
                for kid in kids {
                    let (w, h) = kid.size();
                    let (one, other) = if *is_row { (w, h) } else { (h, w) };
                    let off = match align {
                        Align::Center => (room - other) / 2.0,
                        Align::End => room - other,
                        _ => 0.0,
                    };
                    let place = if *is_row {
                        (x + at, y + top + off)
                    } else {
                        (x + left + off, y + at)
                    };
                    all.push(self.put(kid, place));
                    at += one + gap;
                }
                piece.what = What::Holds(all);
                if self.is_told {
                    piece.hint = Hint {
                        flow: if *is_row {
                            Flow::Row {
                                wraps: false,
                                justify: Justify::Start,
                            }
                        } else {
                            Flow::Column {
                                justify: Justify::Start,
                            }
                        },
                        padding: *padding,
                        align: Some(*align),
                        ..Hint::default()
                    };
                }
            }
        }
        piece
    }
}

/// Things on a page as layers, and where each of them was. The page itself is
/// the first of them.
fn settled(own: &Own, is_told: bool) -> (Layer, Vec<Rect>) {
    let rect = Rect::new(0.0, 0.0, 1_000.0, 800.0);
    let mut pen = Pen {
        is_told,
        seen: vec![rect],
        paint: 0,
    };
    let kid = pen.put(own, (20.0, 10.0));
    let page = Piece {
        name: Name::new("0", u8::MAX),
        what: What::Holds(tidy(kid, &Flow::Block).into_iter().collect()),
        rect,
        clips: true,
        ..Piece::default()
    };
    let mut layer = arrange(page);
    size::size(&mut layer);
    assert!(settle(&mut layer, studio()), "{layer:#?}");
    (layer, pen.seen)
}

/// Everything that has a name, from the bottom up, where Zoba puts it.
fn placed(own: &Layer) -> Vec<(usize, Rect)> {
    fn walk(own: &Layer, node: &Node, (x, y): (f64, f64), to: &mut Vec<(usize, Rect)>) {
        let rect = node.rect;
        let rect = Rect::new(x + rect.x, y + rect.y, rect.w, rect.h);
        if let Ok(nth) = own.name.parse() {
            to.push((nth, rect));
        }
        assert_eq!(own.kids.len(), node.children.len());
        for (own, node) in own.kids.iter().zip(&node.children) {
            walk(own, node, (rect.x, rect.y), to);
        }
    }
    let views = Views::new(studio());
    let laid = laid(&write::json(own, None, false), &views, PATIENCE).unwrap();
    let mut all = Vec::new();
    let start = (-laid.node.rect.x, -laid.node.rect.y);
    walk(own, &laid.node, start, &mut all);
    all
}

/// How far something is from where it was, at most.
fn away(a: &Rect, b: &Rect) -> f64 {
    let sides = [
        a.x - b.x,
        a.y - b.y,
        a.right() - b.right(),
        a.bottom() - b.bottom(),
    ];
    sides.into_iter().map(f64::abs).fold(0.0, f64::max)
}

fn length(most: u32) -> impl Strategy<Value = f64> {
    prop_oneof![
        4 => (1..most).prop_map(f64::from),
        1 => (4..most * 4).prop_map(|own| f64::from(own) / 4.0),
    ]
}

fn padding() -> impl Strategy<Value = [f64; 4]> {
    prop_oneof![
        2 => Just([0.0; 4]),
        2 => length(40).prop_map(|own| [own; 4]),
        1 => [length(40), length(40), length(40), length(40)],
    ]
}

/// Things on a page. Without `loose` all of them are in rows and columns.
fn things(is_loose: bool) -> impl Strategy<Value = Own> {
    let leaf = (length(120), length(60)).prop_map(|(w, h)| Own::Box(w + 3.0, h + 3.0));
    leaf.prop_recursive(4, 24, 5, move |kid| {
        let align = prop_oneof![Just(Align::Start), Just(Align::Center), Just(Align::End)];
        let kids = proptest::collection::vec(kid.clone(), 1..6);
        let line = (
            any::<bool>(),
            prop_oneof![Just(0.0), length(40)],
            padding(),
            align,
            any::<bool>(),
            kids,
        );
        let line = line.prop_map(|(is_row, gap, padding, align, is_seen, kids)| Own::Line {
            is_row,
            gap,
            padding,
            align,
            is_seen,
            kids,
        });
        let at = (length(200), length(120));
        let kids = proptest::collection::vec((at, kid), 1..6);
        let loose = ((length(300), length(200)), any::<bool>(), kids);
        let loose = loose.prop_map(|(size, is_seen, kids)| Own::Loose {
            size,
            is_seen,
            kids,
        });
        if is_loose {
            prop_oneof![line, loose].boxed()
        } else {
            line.boxed()
        }
    })
}

/// Whether there is a frame that leaves it to each of several where it is.
fn is_free(own: &Layer) -> bool {
    let own_way = own.plan.as_ref().map(|own| &own.way);
    (own_way == Some(&Way::Free) && own.kids.len() > 1) || own.kids.iter().any(is_free)
}

proptest! {
    #![proptest_config(config(300))]

    #[test]
    fn everything_is_where_it_was(own in things(true), is_told in any::<bool>()) {
        let (layer, seen) = settled(&own, is_told);
        let placed = placed(&layer);
        prop_assert_eq!(placed.len(), seen.len(), "all of it is there once");
        for (nth, rect) in &placed {
            let off = away(rect, &seen[*nth]);
            prop_assert!(off <= FARTHEST, "{nth} is {off} away: {rect:?}, not {:?}", seen[*nth]);
        }
        // What was painted later still lies on top.
        for (at, (above, over)) in placed.iter().enumerate() {
            for (below, under) in &placed[at + 1..] {
                let (w, h) = (
                    over.right().min(under.right()) - over.x.max(under.x),
                    over.bottom().min(under.bottom()) - over.y.max(under.y),
                );
                prop_assert!(above < below || w <= 3.0 || h <= 3.0, "{above} lies under {below}");
            }
        }
    }

    #[test]
    fn rows_and_columns_stay_what_they_are(own in things(false)) {
        let (layer, seen) = settled(&own, true);
        prop_assert!(!is_free(&layer), "{}", write::json(&layer, None, false));
        for (nth, rect) in &placed(&layer) {
            prop_assert!(away(rect, &seen[*nth]) <= FARTHEST);
        }
    }
}

/// Some words that a page has on lines, in a box this wide.
fn words(runs: &[&str], breaks: &[usize]) -> Words {
    let run = |text: &&str| {
        let own = json!({"text": text, "size": 16, "font": "Arial"});
        own.as_object().cloned().unwrap_or_default()
    };
    Words {
        runs: runs.iter().map(run).collect(),
        breaks: breaks.to_vec(),
        wraps: true,
        is_same: true,
        ..Words::default()
    }
}

/// The lines that a text comes to, and how wide its box is.
fn lines(own: &Layer) -> (Vec<String>, f64) {
    fn find(own: &Node) -> Option<(zoba_doc::Words, f64)> {
        if let Shape::Text(words) = &own.shape {
            return Some((words.clone(), own.rect.w));
        }
        own.children.iter().find_map(find)
    }
    let views = Views::new(studio());
    let laid = laid(&write::json(own, None, false), &views, PATIENCE).unwrap();
    let (words, width) = find(&laid.node).unwrap();
    let all: String = words.runs.iter().map(|run| &*run.text).collect();
    let set = studio().each(&[words], |artist, words| artist.set(words, Some(width)));
    let lines = set[0].lines.iter();
    let lines = lines.map(|line| all[line.bytes.clone()].trim().to_owned());
    (lines.collect(), width)
}

/// A page with a box this wide that a text fills, once it has settled.
fn column(words: Words, width: f64) -> Layer {
    let count = words.breaks.len() + 1;
    #[expect(clippy::cast_precision_loss, reason = "a few lines")]
    let rect = Rect::new(20.0, 10.0, width, 18.0 * count as f64);
    let text = Piece {
        what: What::Text(Words { width, ..words }),
        rect,
        hint: Hint {
            w: Side::Fill,
            ..Hint::default()
        },
        ..Piece::default()
    };
    let around = Piece {
        rect: Rect::new(20.0, 10.0, width, rect.h + 20.0),
        what: What::Holds(vec![
            text,
            Piece {
                rect: Rect::new(20.0, 10.0 + rect.h, width, 20.0),
                hint: Hint {
                    w: Side::Fill,
                    h: Side::Is,
                    ..Hint::default()
                },
                keys: json!({"fill": "#111111"}).as_object().cloned().unwrap(),
                ..Piece::default()
            },
        ]),
        hint: Hint {
            w: Side::Is,
            ..Hint::default()
        },
        ..Piece::default()
    };
    let page = Piece {
        what: What::Holds(vec![around]),
        rect: Rect::new(0.0, 0.0, 1_000.0, 800.0),
        clips: true,
        ..Piece::default()
    };
    let mut layer = arrange(page);
    size::size(&mut layer);
    assert!(settle(&mut layer, studio()), "{layer:#?}");
    layer
}

/// A text alone, as wide as it wants or as it is told to be.
fn alone(text: &str, width: Option<f64>) -> Layer {
    let mut own = arrange(Piece {
        what: What::Text(words(&[text], &[])),
        rect: Rect::new(0.0, 0.0, width.unwrap_or_default(), 18.0),
        ..Piece::default()
    });
    own.w = if width.is_some() { Size::Is } else { Size::Hug };
    own.h = Size::Hug;
    own
}

#[test]
fn a_line_that_is_a_hair_too_wide_stays_one() {
    let text = "Every plan has everything";
    let own = column(words(&[text], &[]), lines(&alone(text, None)).1 - 1.0);
    let (lines, _) = lines(&own);
    assert_eq!(lines, [text]);
}

#[test]
fn balanced_headings_get_a_narrower_box() {
    let text = "Balanced headings break where both lines are about as long";
    let at = text.find("lines").unwrap();
    let own = column(words(&[text], &[at]), 400.0);
    let (lines, width) = lines(&own);
    assert_eq!(lines, [text[..at].trim(), &text[at..]]);
    assert!(width < 300.0, "{width}");
}

#[test]
fn lines_that_no_width_gives_end_where_they_are_told_to() {
    // After a word, after a hyphen, and in another run.
    let own = column(
        words(&["One of a well-", "known kind of words"], &[4, 14, 25]),
        300.0,
    );
    let (lines, width) = lines(&own);
    assert_eq!(lines, ["One", "of a well-", "known kind", "of words"]);
    assert!((width - 300.0).abs() < 0.01, "{width}");
}

#[test]
fn another_font_gives_as_many_lines_and_not_the_same() {
    let text = "These words were set in a font that nobody here has";
    let own = |is_same: bool| {
        let breaks = [14, 30].to_vec();
        let words = Words {
            is_same,
            ..words(&[text], &breaks)
        };
        lines(&column(words, 197.0)).0
    };
    assert_eq!(own(true).len(), 3);
    assert_eq!(own(true)[0], "These words we", "even within a word");
    assert_eq!(own(false).len(), 3);
    assert!(own(false)[0].ends_with("were"), "{:?}", own(false));
}

proptest! {
    #![proptest_config(config(200))]

    #[test]
    fn lines_break_where_they_did(
        text in proptest::collection::vec("[A-Za-z]{1,9}", 2..14),
        width in 60.0..400.0_f64,
        by in -2.0..2.0_f64,
    ) {
        // Another browser, whose letters are a little wider or narrower.
        let text = text.join(" ");
        let (wanted, _) = lines(&alone(&text, Some(width)));
        let mut breaks = Vec::new();
        let mut from = 0;
        for line in &wanted[..wanted.len() - 1] {
            from += line.len();
            // Long words break wherever there is no more room.
            from += usize::from(text[from..].starts_with(' '));
            breaks.push(from);
        }
        let own = column(words(&[&text], &breaks), width + by);
        prop_assert_eq!(lines(&own).0, wanted);
    }
}

#[test]
fn a_layout_that_puts_things_elsewhere_gives_way_to_places() {
    for align in [Align::Start, Align::Center, Align::End] {
        let title = Words {
            align,
            width: 120.0,
            ..words(&["A title in a card"], &[])
        };
        let fills = Hint {
            w: Side::Fill,
            ..Hint::default()
        };
        let text = Piece {
            what: What::Text(title),
            rect: Rect::new(40.0, 60.0, 300.0, 18.0),
            name: Name::new("1", u8::MAX),
            hint: fills.clone(),
            ..Piece::default()
        };
        let mut line = Piece {
            rect: Rect::new(40.0, 90.0, 300.0, 4.0),
            name: Name::new("2", u8::MAX),
            hint: fills,
            ..Piece::default()
        };
        line.set("fill", "#C8562F");
        let page = Piece {
            what: What::Holds(vec![text, line]),
            rect: Rect::new(0.0, 0.0, 400.0, 300.0),
            ..Piece::default()
        };
        let mut layer = arrange(page);
        size::size(&mut layer);
        // As if it had been found wrongly, and more than once.
        let plan = layer.plan.as_mut().unwrap();
        (plan.gap, plan.align) = ((90.0, 90.0), Align::Stretch);
        layer.is_again = true;
        assert!(settle(&mut layer, studio()), "{layer:#?}");
        assert_eq!(layer.plan.as_ref().unwrap().way, Way::Free);
        for (nth, rect) in placed(&layer) {
            let wanted = [
                Rect::default(),
                Rect::new(40.0, 60.0, 300.0, 18.0),
                Rect::new(40.0, 90.0, 300.0, 4.0),
            ][nth];
            let is_text = nth == 1 && align == Align::Start;
            let off = if is_text {
                (rect.x - wanted.x).abs().max((rect.y - wanted.y).abs())
            } else {
                away(&rect, &wanted)
            };
            assert!(off <= 1.0, "{align:?}: {nth} at {rect:?}");
        }
    }
}

#[test]
fn what_cant_be_laid_out_is_told() {
    let mut own = alone("Words", None);
    own.keys.insert("rotate".to_owned(), json!("not a number"));
    assert!(!settle(&mut own, studio()));
}
