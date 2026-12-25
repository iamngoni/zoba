//
//  Zoba
//  settle_tests.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Tests for getting layers to come out as they are on the page.

use std::sync::LazyLock;

use proptest::prelude::*;
use serde_json::json;
use zoba_doc::Rect;
use zoba_file::testing::config;

use super::*;
use crate::{
    arrange::arrange,
    piece::{Flow, Hint, Name, Piece, Side, Track, What, tidy},
    testing::{near, studio},
};

/// How far from its place anything ends up. Lines may take a unit away at
/// their start and another between two things. In 30,000 pages like these it
/// was never more.
const FARTHEST: f64 = 2.5;

/// Something on a page that no browser has seen.
#[derive(Clone, Debug)]
enum Own {
    Box(f64, f64),
    /// So many lines of text, and whether they are higher here than on the
    /// page, or not as high.
    Text(usize, bool),
    /// Others one after another.
    Line {
        is_row: bool,
        gap: f64,
        padding: [f64; 4],
        align: Align,
        is_seen: bool,
        kids: Vec<Own>,
    },
    /// Others in rows of so many columns, each with the space that it has at
    /// its left and above it.
    Grid {
        count: usize,
        gap: (f64, f64),
        padding: [f64; 4],
        is_seen: bool,
        kids: Vec<((f64, f64), Own)>,
    },
    /// Others wherever they are.
    Loose {
        size: (f64, f64),
        is_seen: bool,
        kids: Vec<((f64, f64), Own)>,
    },
}

/// How much higher or lower a line can come out than it is on the page: lines
/// are as many whole units high as those of the page almost are.
const DRIFT: f64 = 0.4;

/// The word that is on each line, as large as in some page.
fn text(count: usize, is_more: bool) -> Words {
    let (size, high) = if is_more { (14, 1.625) } else { (16, 1.4) };
    let text = vec!["Word"; count].join("\n");
    let mut own = words(&[&text], &[]);
    own.runs[0].insert("size".to_owned(), json!(size));
    own.runs[0].insert("lineHeight".to_owned(), json!(high));
    own
}

/// How wide such a text comes out.
fn wide(is_more: bool) -> f64 {
    static WIDE: LazyLock<[f64; 2]> = LazyLock::new(|| {
        [false, true].map(|is_more| {
            let mut own = alone("", None);
            own.words = Some(text(1, is_more));
            lines(&own).1
        })
    });
    WIDE[usize::from(is_more)]
}

/// How wide the columns of a grid are, and how high its rows.
fn cells(count: usize, kids: &[((f64, f64), Own)]) -> (Vec<f64>, Vec<f64>) {
    let mut columns = vec![0.0_f64; count];
    let mut rows = vec![0.0_f64; kids.len().div_ceil(count)];
    for (nth, ((left, top), own)) in kids.iter().enumerate() {
        let (w, h) = own.size();
        let (column, row) = (nth % count, nth / count);
        columns[column] = columns[column].max(left + w);
        rows[row] = rows[row].max(top + h);
    }
    (columns, rows)
}

/// Where each of several starts, one after another, and where the last ends.
fn starts(sizes: &[f64], gap: f64) -> (Vec<f64>, f64) {
    let mut at = -gap;
    let all = sizes.iter().map(|own| {
        let start = at + gap;
        at = start + own;
        start
    });
    (all.collect(), at)
}

/// Puts things on a page, and remembers where each is that can be seen.
struct Pen {
    /// Whether the page tells how it was laid out.
    is_told: bool,
    seen: Vec<Rect>,
    /// How many lines each text has, and where it is.
    lines: Vec<(usize, Rect)>,
    paint: i64,
}

impl Own {
    /// What is in it.
    fn kids(&self) -> Vec<&Self> {
        match self {
            Self::Box(..) | Self::Text(..) => Vec::new(),
            Self::Line { kids, .. } => kids.iter().collect(),
            Self::Grid { kids, .. } | Self::Loose { kids, .. } => {
                kids.iter().map(|(_, own)| own).collect()
            }
        }
    }

    /// Whether all of it goes on from the top.
    fn is_from_top(&self) -> bool {
        let is_other =
            matches!(self, Self::Line { is_row: true, align, .. } if *align != Align::Start);
        !is_other && self.kids().into_iter().all(Self::is_from_top)
    }

    fn size(&self) -> (f64, f64) {
        match self {
            Self::Box(w, h) => (*w, *h),
            Self::Text(count, is_more) => {
                #[expect(clippy::cast_precision_loss, reason = "a few lines")]
                let count = *count as f64;
                (wide(*is_more), count * if *is_more { 22.75 } else { 22.4 })
            }
            Self::Loose { size, .. } => *size,
            Self::Grid {
                count,
                gap,
                padding: [top, right, bottom, left],
                kids,
                ..
            } => {
                let (columns, rows) = cells(*count, kids);
                let (w, h) = (starts(&columns, gap.1).1, starts(&rows, gap.0).1);
                (w + left + right, h + top + bottom)
            }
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
            Own::Box(..) | Own::Text(..) => true,
            Own::Line { is_seen, .. } | Own::Grid { is_seen, .. } | Own::Loose { is_seen, .. } => {
                *is_seen
            }
        };
        if is_seen {
            piece.name = Name::new(self.seen.len().to_string(), u8::MAX);
            self.seen.push(rect);
        }
        if let Own::Text(count, is_more) = own {
            piece.what = What::Text(Words {
                width: rect.w,
                ..text(*count, *is_more)
            });
            self.lines.push((*count, rect));
            return piece;
        }
        if is_seen {
            piece.set("fill", "#2D6BFF");
        }
        match own {
            Own::Text(..) => {}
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
            Own::Grid {
                count,
                gap,
                padding,
                kids,
                ..
            } => {
                let (columns, rows) = cells(*count, kids);
                let (across, _) = starts(&columns, gap.1);
                let (down, _) = starts(&rows, gap.0);
                let (left, top) = (x + padding[3], y + padding[0]);
                let kids = kids.iter().enumerate().map(|(nth, (at, own))| {
                    let place = (across[nth % count] + at.0, down[nth / count] + at.1);
                    self.put(own, (left + place.0, top + place.1))
                });
                piece.what = What::Holds(kids.collect());
                if self.is_told {
                    let is_even = columns.iter().all(|own| near(*own, columns[0]));
                    let track = |own: &f64| {
                        let track = if is_even {
                            Track::Share(1.0)
                        } else {
                            Track::Is(*own)
                        };
                        (track, *own)
                    };
                    piece.hint = Hint {
                        flow: Flow::Grid {
                            columns: columns.iter().map(track).collect(),
                            gap: gap.1,
                        },
                        padding: *padding,
                        ..Hint::default()
                    };
                }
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

/// Things on a page as layers, and what was where. The page itself is the first
/// of them.
fn settled(own: &Own, is_told: bool) -> (Layer, Pen) {
    let rect = Rect::new(0.0, 0.0, 1_000.0, 800.0);
    let mut pen = Pen {
        is_told,
        seen: vec![rect],
        lines: Vec::new(),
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
    (layer, pen)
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
    let leaf = prop_oneof![
        3 => (length(120), length(60)).prop_map(|(w, h)| Own::Box(w + 3.0, h + 3.0)),
        1 => (1..40_usize, any::<bool>()).prop_map(|(count, is_more)| Own::Text(count, is_more)),
    ];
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
        // Most start where their column and their row do.
        let space = || prop_oneof![4 => Just(0.0), 1 => length(50)];
        let kids = proptest::collection::vec(((space(), space()), kid.clone()), 2..9);
        let gap = (length(40), length(40));
        let grid = (2..5_usize, gap, padding(), any::<bool>(), kids);
        let grid = grid.prop_map(|(count, gap, padding, is_seen, kids)| Own::Grid {
            count: count.min(kids.len()),
            gap,
            padding,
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
            prop_oneof![line, grid, loose].boxed()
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
    #![proptest_config(config(1_000))]

    #[test]
    fn everything_is_where_it_was(own in things(true), is_told in any::<bool>()) {
        let (layer, pen) = settled(&own, is_told);
        let placed = placed(&layer);
        prop_assert_eq!(placed.len(), pen.seen.len(), "all of it is there once");
        for (nth, rect) in &placed {
            is_near(&own, &pen, *nth, rect).map_err(|why| with(why, &layer))?;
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
        let (layer, pen) = settled(&own, true);
        prop_assert!(!is_free(&layer), "{}", write::json(&layer, None, false));
        for (nth, rect) in &placed(&layer) {
            is_near(&own, &pen, *nth, rect).map_err(|why| with(why, &layer))?;
        }
    }
}

/// Why something is wrong, with all the layers that it is about.
#[expect(clippy::needless_pass_by_value, reason = "it is what `map_err` gives")]
fn with(why: TestCaseError, layer: &Layer) -> TestCaseError {
    TestCaseError::fail(format!("{why}\n{}", write::json(layer, None, false)))
}

/// Whether something is where it was, but for what the lines of text above it
/// add or take away.
fn is_near(own: &Own, pen: &Pen, nth: usize, is: &Rect) -> Result<(), TestCaseError> {
    let was = pen.seen[nth];
    let lines = |is_it: &dyn Fn(&Rect) -> bool| {
        let lines = pen.lines.iter().filter(|(_, own)| is_it(own));
        #[expect(clippy::cast_precision_loss, reason = "a few lines")]
        let count = lines.map(|(count, _)| *count).sum::<usize>() as f64;
        count * DRIFT
    };
    let above = lines(&|own| own.bottom() <= was.y + 0.01);
    let beside = lines(&|own| own.bottom() > was.y + 0.01 && own.y < was.bottom());
    // What stands in the middle beside something goes by that. What goes by
    // its end moves with everything there is.
    let (top, bottom) = if own.is_from_top() {
        (above + beside / 2.0, above + beside)
    } else {
        (lines(&|_| true), lines(&|_| true))
    };
    let is_text = pen.lines.iter().any(|(_, own)| *own == was);
    let is_wide = (is.right() - was.right()).abs() <= FARTHEST;
    let is_there = (is.x - was.x).abs() <= FARTHEST
        && (is.y - was.y).abs() <= FARTHEST + top
        && (is.bottom() - was.bottom()).abs() <= FARTHEST + bottom
        && (is_text || is_wide);
    prop_assert!(is_there, "{nth} is at {is:?}, not {was:?}");
    Ok(())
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
fn a_grid_is_only_off_by_the_most_in_each_row() {
    // Lines that come out a little higher than on the page make their row
    // higher, however many of them it has.
    let mut kids = vec![alone("Word", None); 8];
    let grid = |kids: Vec<Layer>| {
        let mut own = Layer::default();
        own.plan = Some(Plan {
            way: Way::Grid(vec![Track::Share(1.0); 4]),
            ..Plan::default()
        });
        (own.w, own.h) = (Size::Is, Size::Hug);
        own.rect = Rect::new(0.0, 0.0, 400.0, 36.0);
        own.kids = kids;
        own
    };
    let views = Views::new(studio());
    let laid = |own: &Layer| laid(&write::json(own, None, false), &views, PATIENCE).unwrap();
    let node = laid(&grid(kids.clone()));
    for (own, node) in kids.iter_mut().zip(&node.node.children) {
        own.rect = Rect {
            h: node.rect.h - 0.4,
            ..node.rect
        };
    }
    let (least, most) = drift(&grid(kids), &node.node, Axis::Down);
    assert!(near(least, 0.0) && near(most, 0.8), "{least} to {most}");
}

#[test]
fn what_cant_be_laid_out_is_told() {
    let mut own = alone("Words", None);
    own.keys.insert("rotate".to_owned(), json!("not a number"));
    assert!(!settle(&mut own, studio()));
}
