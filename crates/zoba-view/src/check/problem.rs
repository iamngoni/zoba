//
//  Zoba
//  problem.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What can be wrong with a design, in words that say what to do about it.

use std::{fmt, sync::Arc};

use zoba_doc::{HERE, Node, TroubleKind};
use zoba_draw::ShaderError;
use zoba_file::{AssetId, Color, Id, Name, Pack, Path};
use zoba_script::ScriptError;

/// How sure it is that something is wrong.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Weight {
    /// Something doesn't work.
    Broken,
    /// It is most likely a mistake.
    Likely,
    /// It may be meant.
    Maybe,
}

/// A layer that is mentioned: the way to it and its label.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Spot {
    /// The way to it.
    pub path: Path,
    /// Its label, which can be empty.
    pub name: Arc<str>,
}

impl From<&Node> for Spot {
    fn from(node: &Node) -> Self {
        Self {
            path: node.path.clone(),
            name: node.name.clone(),
        }
    }
}

impl fmt::Display for Spot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.name.is_empty() {
            write!(f, "`{}`", self.path)
        } else {
            write!(f, "\"{}\" (`{}`)", self.name, self.path)
        }
    }
}

/// A side of a box.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Edge {
    /// The top.
    Top,
    /// The right.
    Right,
    /// The bottom.
    Bottom,
    /// The left.
    Left,
}

impl Edge {
    /// Whether it is the left or the right.
    #[must_use]
    pub const fn is_across(self) -> bool {
        matches!(self, Self::Left | Self::Right)
    }
}

impl fmt::Display for Edge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Top => "at the top",
            Self::Right => "on the right",
            Self::Bottom => "at the bottom",
            Self::Left => "on the left",
        })
    }
}

/// What layers beside each other can have in common.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Line {
    /// The left side.
    Left,
    /// The middle across.
    Center,
    /// The right side.
    Right,
    /// The top.
    Top,
    /// The middle down.
    Middle,
    /// The bottom.
    Bottom,
    /// How wide they are.
    Width,
    /// How tall they are.
    Height,
}

impl fmt::Display for Line {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Left => "left side",
            Self::Center => "middle across",
            Self::Right => "right side",
            Self::Top => "top",
            Self::Middle => "middle down",
            Self::Bottom => "bottom",
            Self::Width => "width",
            Self::Height => "height",
        })
    }
}

/// What is wrong.
#[derive(Clone, Debug, PartialEq)]
pub enum Problem {
    /// It refers to something that isn't there.
    Reference(TroubleKind),
    /// A click on it leads to a screen that isn't there.
    NoScreen(Id),
    /// A click on it shows another variant, and there is none to show.
    NothingToShow,
    /// Nobody can click their way to this screen.
    NoWayIn,
    /// Nobody can click their way out of this screen.
    NoWayOut,
    /// Its script doesn't run.
    Script(ScriptError),
    /// Its script may not draw what was meant.
    OddScript(String),
    /// A shader can't run.
    Shader {
        /// The shader.
        asset: AssetId,
        /// Why.
        error: ShaderError,
    },
    /// A shader is given something it doesn't take.
    ShaderInput {
        /// The shader.
        asset: AssetId,
        /// What it is given.
        name: Name,
        /// What it takes.
        takes: Vec<Name>,
    },
    /// There is no such icon.
    Icon {
        /// The collection.
        pack: Pack,
        /// The name.
        name: Arc<str>,
        /// Names that are like it.
        like: Vec<&'static str>,
    },
    /// A font that nobody has.
    Font(Arc<str>),
    /// It has no width or no height, so it can't be seen.
    NoSize {
        /// Its width.
        w: f64,
        /// Its height.
        h: f64,
        /// Whether others took all of the room.
        is_squeezed: bool,
    },
    /// What is in it needs more room than it has.
    TooFull {
        /// How much is needed.
        needs: f64,
        /// How much there is.
        has: f64,
        /// Where it sticks out.
        side: Edge,
        /// Whether that is cut off.
        is_cut: bool,
        /// Whether only the space around the edges is used up.
        is_padding: bool,
    },
    /// It is outside the frame that cuts off what sticks out.
    OutOfSight(Spot),
    /// Its words go past the edge of a frame.
    TextOut {
        /// The frame.
        of: Spot,
        /// Where.
        side: Edge,
        /// By how much.
        by: f64,
        /// Whether they are cut off there.
        is_cut: bool,
    },
    /// Its words need more lines than fit.
    TextTooTall {
        /// How tall they are.
        needs: f64,
        /// How tall the layer is.
        has: f64,
        /// How many lines they are.
        lines: usize,
    },
    /// A word is broken, because it doesn't fit on a line.
    BrokenWord {
        /// The word.
        word: String,
        /// How wide the layer is.
        w: f64,
    },
    /// Its words are drawn over others.
    TextOnText(Spot),
    /// Something is drawn over its words.
    Covered(Spot),
    /// Two screens share a part of the page.
    ScreensOverlap {
        /// The other one.
        other: Spot,
        /// How wide the part is.
        w: f64,
        /// How tall it is.
        h: f64,
    },
    /// Its words are hard to tell from what is behind them.
    Contrast {
        /// The colour of the words, with what shines through them.
        ink: Color,
        /// The colour behind them where it is hardest.
        ground: Color,
        /// The contrast there.
        ratio: f64,
        /// What it should be.
        needs: f64,
        /// The nearest colour that would do.
        better: Color,
        /// Whether it is only too low in places.
        in_places: bool,
    },
    /// It is nearly, but not quite, in line with others.
    NotInLine {
        /// In what way.
        line: Line,
        /// Where it is.
        at: f64,
        /// Where the others are.
        others: f64,
        /// How many of them there are.
        count: usize,
    },
    /// Its words are too small to read.
    Tiny,
    /// Words that were only there until the real ones came.
    LeftOver(&'static str),
    /// A variable that nothing follows.
    UnusedVariable(Name),
    /// A picture, script or shader that nothing shows.
    UnusedAsset(AssetId),
}

impl Problem {
    /// How sure it is that this is wrong.
    #[must_use]
    pub const fn weight(&self) -> Weight {
        match self {
            Self::Reference(_)
            | Self::NoScreen(_)
            | Self::NothingToShow
            | Self::Script(_)
            | Self::Shader { .. }
            | Self::Icon { .. } => Weight::Broken,
            Self::OddScript(_)
            | Self::ShaderInput { .. }
            | Self::Font(_)
            | Self::NoSize { .. }
            | Self::TextTooTall { .. }
            | Self::BrokenWord { .. }
            | Self::TextOnText(_)
            | Self::Covered(_)
            | Self::ScreensOverlap { .. }
            | Self::LeftOver(_) => Weight::Likely,
            Self::TooFull {
                is_cut, is_padding, ..
            } => {
                if *is_cut || *is_padding {
                    Weight::Maybe
                } else {
                    Weight::Likely
                }
            }
            Self::TextOut { side, .. } => {
                if side.is_across() {
                    Weight::Likely
                } else {
                    Weight::Maybe
                }
            }
            Self::Contrast { ratio, needs, .. } => {
                if *ratio < *needs * 0.75 {
                    Weight::Likely
                } else {
                    Weight::Maybe
                }
            }
            Self::OutOfSight(_)
            | Self::NotInLine { .. }
            | Self::NoWayIn
            | Self::NoWayOut
            | Self::Tiny
            | Self::UnusedVariable(_)
            | Self::UnusedAsset(_) => Weight::Maybe,
        }
    }

    /// Whether layers of one kind have it for one reason, though the numbers
    /// may differ.
    pub(super) const fn is_about_size(&self) -> bool {
        matches!(
            self,
            Self::NoSize { .. } | Self::TooFull { .. } | Self::TextTooTall { .. }
        )
    }

    /// Takes the numbers of another one of the same sort when they are worse.
    pub(super) fn worsen(&mut self, other: Self) {
        let is_worse = match (&*self, &other) {
            (Self::Contrast { ratio: own, .. }, Self::Contrast { ratio, .. }) => ratio < own,
            (Self::TextOut { by: own, .. }, Self::TextOut { by, .. }) => by > own,
            _ => false,
        };
        if is_worse {
            *self = other;
        }
    }
}

/// A length as people write it, with at most one decimal.
struct Short(f64);

impl fmt::Display for Short {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let tenths = (self.0 * 10.0).round() / 10.0;
        // Never `-0`.
        write!(f, "{}", tenths + 0.0)
    }
}

/// Names in backticks, with commas.
fn listed<T: fmt::Display>(names: &[T]) -> String {
    let names: Vec<_> = names.iter().map(|name| format!("`{name}`")).collect();
    names.join(", ")
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Reference(kind) => kind.fmt(f),
            Self::NoScreen(id) => write!(
                f,
                "a click on it leads to `{id}`, and there is no such screen any more, or it is hidden"
            ),
            Self::NothingToShow => f.write_str(
                "a click on it should show another variant, but it isn't in a use of a component",
            ),
            Self::NoWayIn => f.write_str(
                "nothing leads to this screen, so nobody gets to it by clicking. Link to it with `go`",
            ),
            Self::NoWayOut => f.write_str(
                "there is no way out of this screen. Give something in it a `go`, such as \"back\"",
            ),
            Self::Script(error) => write!(f, "its script doesn't run: {error}"),
            Self::OddScript(what) => write!(f, "its script says: {what}"),
            Self::Shader { asset, error } => write!(f, "the shader `{asset}` can't run: {error}"),
            Self::ShaderInput { asset, name, takes } => {
                write!(f, "the shader `{asset}` takes no `{name}`")?;
                if takes.is_empty() {
                    return f.write_str(", or anything else");
                }
                write!(f, ". It takes {}", listed(takes))
            }
            Self::Icon { pack, name, like } => {
                write!(f, "{} has no icon `{name}`", pack.word())?;
                if like.is_empty() {
                    return Ok(());
                }
                write!(f, ". Perhaps {}", listed(like))
            }
            Self::Font(name) => write!(
                f,
                "the font \"{name}\" isn't on {HERE} or among Google's, so another is used"
            ),
            Self::NoSize { w, h, is_squeezed } => {
                write!(
                    f,
                    "it is {} × {}, so it can't be seen. ",
                    Short(*w),
                    Short(*h)
                )?;
                f.write_str(if *is_squeezed {
                    "The layers beside it leave no room for it"
                } else {
                    "Give it a width and a height"
                })
            }
            Self::TooFull {
                needs,
                has,
                side,
                is_cut,
                is_padding,
            } => {
                let way = if side.is_across() { "across" } else { "down" };
                let (needs, over) = (Short(*needs), Short(needs - has));
                let has = Short(*has);
                write!(
                    f,
                    "what is in it needs {needs} {way}, and there is room for {has}. "
                )?;
                if *is_padding {
                    write!(f, "{over} of its padding {side} is used up")
                } else if *is_cut {
                    write!(f, "The rest is cut off {side}, which is fine if it scrolls")
                } else {
                    write!(f, "It sticks out {side}")
                }
            }
            Self::OutOfSight(of) => {
                write!(
                    f,
                    "it can't be seen, because it is outside {of}, which cuts it off"
                )
            }
            Self::TextOut {
                of,
                side,
                by,
                is_cut,
            } => {
                let edge = match side {
                    Edge::Top => "top",
                    Edge::Right => "right",
                    Edge::Bottom => "bottom",
                    Edge::Left => "left",
                };
                write!(
                    f,
                    "its words go {} past the {edge} edge of {of}",
                    Short(*by)
                )?;
                f.write_str(if *is_cut { ", which cuts them off" } else { "" })
            }
            Self::TextTooTall { needs, has, lines } => {
                let s = if *lines == 1 { "" } else { "s" };
                write!(
                    f,
                    "its {lines} line{s} need {} down, and it is {} tall. Let its height fit its \
                     words, or give it more room",
                    Short(*needs),
                    Short(*has)
                )
            }
            Self::BrokenWord { word, w } => write!(
                f,
                "\"{word}\" is broken in two, because it is wider than the layer, which is {}",
                Short(*w)
            ),
            Self::TextOnText(other) => write!(f, "its words are drawn over those of {other}"),
            Self::Covered(by) => write!(
                f,
                "its words can't be seen, because {by} is drawn over them. What comes later is on \
                 top"
            ),
            Self::ScreensOverlap { other, w, h } => {
                write!(f, "it overlaps {other} by {} × {}", Short(*w), Short(*h))
            }
            Self::Contrast {
                ink,
                ground,
                ratio,
                needs,
                better,
                in_places,
            } => {
                // Rounded down, so it never looks like enough.
                let ratio = (ratio * 10.0).floor() / 10.0;
                let places = if *in_places { " in places" } else { "" };
                write!(
                    f,
                    "its words are {ink} on {ground}{places}, a contrast of {ratio}. {needs} is \
                     easy to read, which {better} has"
                )
            }
            Self::NotInLine {
                line,
                at,
                others,
                count,
            } => write!(
                f,
                "its {line} is {}, and that of {count} beside it is {}",
                Short(*at),
                Short(*others)
            ),
            Self::Tiny => f.write_str("its words are smaller than 9, which is hard to read"),
            Self::LeftOver(what) => write!(f, "it still says \"{what}\""),
            Self::UnusedVariable(name) => write!(f, "nothing follows the variable `${name}`"),
            Self::UnusedAsset(id) => write!(f, "nothing shows `{id}`"),
        }
    }
}

#[cfg(test)]
#[path = "problem_tests.rs"]
mod tests;
