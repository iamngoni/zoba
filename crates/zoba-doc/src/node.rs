//
//  Zoba
//  node.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Layers with everything worked out: no variables, no components, only
//! what to place and draw.
//!
//! The resolver fills in what a layer asks for. Layout then fills in
//! [`Node::rect`], and drawing only reads.

use std::{collections::BTreeMap, sync::Arc};

use zoba_file::{
    Align, Asset, AssetId, Blend, Cap, Color, Combine, Device, FillRule, Fit, Flip, Go, Id, Inputs,
    Join, Justify, LayoutMode, MeshPoint, Pack, Path, Pin, Ref, StrokeAlign, TextAlign, Theme,
    VAlign,
};

use crate::Document;

/// A box: its top-left corner, width and height.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    /// Left.
    pub x: f64,
    /// Top.
    pub y: f64,
    /// Width.
    pub w: f64,
    /// Height.
    pub h: f64,
}

impl Rect {
    /// A box from its corner and size.
    #[must_use]
    pub const fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self { x, y, w, h }
    }

    /// Its right side.
    #[must_use]
    pub fn right(&self) -> f64 {
        self.x + self.w
    }

    /// Its bottom.
    #[must_use]
    pub fn bottom(&self) -> f64 {
        self.y + self.h
    }

    /// Its middle.
    #[must_use]
    pub fn center(&self) -> (f64, f64) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }

    /// The smallest box around both.
    #[must_use]
    pub fn union(&self, other: &Self) -> Self {
        let (x, y) = (self.x.min(other.x), self.y.min(other.y));
        Self {
            x,
            y,
            w: self.right().max(other.right()) - x,
            h: self.bottom().max(other.bottom()) - y,
        }
    }

    /// Whether the two share any area.
    #[must_use]
    pub fn overlaps(&self, other: &Self) -> bool {
        self.x < other.right()
            && other.x < self.right()
            && self.y < other.bottom()
            && other.y < self.bottom()
    }

    /// The same box, moved.
    #[must_use]
    pub fn moved(&self, x: f64, y: f64) -> Self {
        Self {
            x: self.x + x,
            y: self.y + y,
            ..*self
        }
    }

    /// The same box, bigger on every side.
    #[must_use]
    pub fn grown(&self, by: f64) -> Self {
        Self {
            x: self.x - by,
            y: self.y - by,
            w: self.w + by * 2.0,
            h: self.h + by * 2.0,
        }
    }

    /// Whether a point is in it.
    #[must_use]
    pub fn holds(&self, x: f64, y: f64) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }

    /// The box around this one once it is turned about its middle.
    #[must_use]
    pub fn turned(&self, degrees: f64) -> Self {
        if degrees == 0.0 {
            return *self;
        }
        let (sin, cos) = degrees.to_radians().sin_cos();
        let (w, h) = (
            self.w * cos.abs() + self.h * sin.abs(),
            self.w * sin.abs() + self.h * cos.abs(),
        );
        let (x, y) = self.center();
        Self {
            x: x - w / 2.0,
            y: y - h / 2.0,
            w,
            h,
        }
    }
}

/// A width or height, as asked for.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Sizing {
    /// As big as what is inside.
    #[default]
    Hug,
    /// A share of the room there is.
    Fill,
    /// This big.
    Is(f64),
}

/// A length for each side.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sides {
    /// The top.
    pub top: f64,
    /// The right.
    pub right: f64,
    /// The bottom.
    pub bottom: f64,
    /// The left.
    pub left: f64,
}

impl Sides {
    /// The same on every side.
    #[must_use]
    pub const fn all(value: f64) -> Self {
        Self {
            top: value,
            right: value,
            bottom: value,
            left: value,
        }
    }

    /// The widest side.
    #[must_use]
    pub fn most(&self) -> f64 {
        self.top.max(self.right).max(self.bottom).max(self.left)
    }

    /// Whether every side is the same.
    #[must_use]
    pub fn is_even(&self) -> bool {
        *self == Self::all(self.top)
    }
}

/// How wide one grid column is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Column {
    /// A share of the room left.
    Share(f64),
    /// This wide.
    Is(f64),
    /// As wide as its widest child.
    Hug,
}

/// A grid's columns.
#[derive(Clone, Debug, PartialEq)]
pub struct Columns(pub Vec<Column>);

/// How a frame places its children.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    /// In what shape.
    pub mode: LayoutMode,
    /// The least space between rows.
    pub row_gap: f64,
    /// The least space between columns.
    pub column_gap: f64,
    /// Whether a gap was asked for. Without one, children that are spread out
    /// may also overlap.
    pub has_gap: bool,
    /// The space around the children.
    pub padding: Sides,
    /// Where they go along the main axis.
    pub justify: Justify,
    /// Where they go across it.
    pub align: Align,
    /// Whether they start a new line when they run out of room.
    pub wrap: bool,
    /// A grid's columns.
    pub columns: Columns,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            mode: LayoutMode::Free,
            row_gap: 0.0,
            column_gap: 0.0,
            has_gap: false,
            padding: Sides::default(),
            justify: Justify::Start,
            align: Align::Start,
            wrap: false,
            columns: Columns(vec![Column::Share(1.0), Column::Share(1.0)]),
        }
    }
}

/// A colour at a place along a gradient.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GradientStop {
    /// The colour.
    pub color: Color,
    /// How far along, from 0 to 1.
    pub at: f32,
}

/// What a fill looks like.
#[derive(Clone, Debug, PartialEq)]
pub enum FillKind {
    /// One colour.
    Solid(Color),
    /// Colours along a line between two points in the box.
    Linear {
        /// Where the first stop is.
        from: [f32; 2],
        /// Where the last stop is.
        to: [f32; 2],
        /// Whether it is worked out on a square, which is then stretched over
        /// the layer. Otherwise the bands are square to the line, whatever the layer's shape.
        stretch: bool,
        /// The colours.
        stops: Vec<GradientStop>,
    },
    /// Colours outwards from a point.
    Radial {
        /// The middle.
        at: [f32; 2],
        /// The width and height of the last ring.
        size: [f32; 2],
        /// Degrees the rings are turned.
        angle: f32,
        /// Whether it is worked out on a square, which is then stretched over
        /// the layer. Otherwise the rings keep their own shape when turned, whatever the layer's shape.
        stretch: bool,
        /// The colours.
        stops: Vec<GradientStop>,
    },
    /// Colours around a point, clockwise.
    Angular {
        /// The middle.
        at: [f32; 2],
        /// The width and height of the ring they go round, or `None` for a
        /// circle.
        size: Option<[f32; 2]>,
        /// Degrees from the top where the first stop is.
        angle: f32,
        /// Whether it is worked out on a square, which is then stretched over
        /// the layer. Otherwise it turns evenly, whatever the layer's shape.
        stretch: bool,
        /// The colours.
        stops: Vec<GradientStop>,
    },
    /// A grid of colours that flow into each other.
    Mesh {
        /// Points across.
        columns: u8,
        /// Points down.
        rows: u8,
        /// One for each point, row by row.
        colors: Vec<Color>,
        /// Where the points are. Empty means evenly spread.
        points: Vec<MeshPoint>,
    },
    /// A picture.
    Image {
        /// The picture.
        asset: Arc<Asset>,
        /// How it fills the box.
        fit: Fit,
        /// The part of it to use: left, top, right and bottom, from 0 to 1.
        crop: [f32; 4],
    },
    /// Drawn by a shader.
    Shader {
        /// Its source.
        asset: Arc<Asset>,
        /// What it is given.
        inputs: Arc<Inputs>,
        /// The pictures its inputs name.
        pictures: Arc<[Arc<Asset>]>,
    },
    /// A picture or shader that isn't in the file.
    Missing(AssetId),
}

/// One coat of paint.
#[derive(Clone, Debug, PartialEq)]
pub struct Fill {
    /// What it looks like.
    pub kind: FillKind,
    /// How solid it is.
    pub opacity: f32,
    /// How it mixes with the fills under it.
    pub blend: Blend,
}

impl From<Color> for Fill {
    fn from(color: Color) -> Self {
        Self {
            kind: FillKind::Solid(color),
            opacity: 1.0,
            blend: Blend::Normal,
        }
    }
}

/// A border.
#[derive(Clone, Debug, PartialEq)]
pub struct Border {
    /// Its paints, with the last one on top.
    pub fills: Vec<Fill>,
    /// How thick each side is.
    pub width: Sides,
    /// Which side of the edge it is on.
    pub align: StrokeAlign,
    /// How open lines end.
    pub cap: Cap,
    /// How corners turn.
    pub join: Join,
    /// Lengths of dashes and gaps, in turn.
    pub dash: Vec<f32>,
}

/// Something done to a layer once it is drawn.
#[derive(Clone, Debug, PartialEq)]
pub enum Fx {
    /// A shadow, outside or inside.
    Shadow {
        /// How far right.
        x: f32,
        /// How far down.
        y: f32,
        /// How soft, as in CSS.
        blur: f32,
        /// How much bigger than the layer.
        spread: f32,
        /// Its colour.
        color: Color,
        /// Whether it falls inside.
        inner: bool,
        /// How it mixes.
        blend: Blend,
    },
    /// Blurs the layer, as in CSS.
    Blur(f32),
    /// Blurs what is behind it, as in CSS.
    BackdropBlur(f32),
    /// Glass.
    Glass {
        /// How far its edges bend the view.
        refraction: f32,
        /// How wide its curved rim is.
        depth: f32,
        /// How frosted it is.
        blur: f32,
        /// Its colour.
        tint: Color,
    },
    /// A shader over the finished layer.
    Shader {
        /// Its source.
        asset: Arc<Asset>,
        /// What it is given.
        inputs: Arc<Inputs>,
        /// The pictures its inputs name.
        pictures: Arc<[Arc<Asset>]>,
    },
}

/// The font of text that doesn't name one.
pub const FONT: &str = "Inter";

/// The size of text that doesn't give one.
pub const FONT_SIZE: f32 = 16.0;

/// How a stretch of text looks.
#[derive(Clone, Debug, PartialEq)]
pub struct TextStyle {
    /// The font family.
    pub font: Arc<str>,
    /// The size of the letters.
    pub size: f32,
    /// How heavy they are.
    pub weight: f32,
    /// Whether they slant.
    pub italic: bool,
    /// The height of a line as a multiple of the size. `None` is the font's own.
    pub line_height: Option<f32>,
    /// Extra space between letters.
    pub tracking: f32,
    /// How far they stand above their line, or below it when it is less than
    /// nothing.
    pub raise: f32,
    /// A line under it.
    pub underline: bool,
    /// A line through it.
    pub strike: bool,
    /// Where it leads.
    pub link: Option<Arc<str>>,
    /// OpenType features.
    pub features: Arc<[Arc<str>]>,
    /// Variable font axes.
    pub axes: Arc<BTreeMap<Arc<str>, zoba_file::Real>>,
    /// Its paints. Empty means it can't be seen.
    pub fills: Arc<[Fill]>,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self {
            font: FONT.into(),
            size: FONT_SIZE,
            weight: 400.0,
            italic: false,
            line_height: None,
            tracking: 0.0,
            raise: 0.0,
            underline: false,
            strike: false,
            link: None,
            features: Arc::from([]),
            axes: Arc::default(),
            fills: Arc::from([Fill::from(Color::BLACK)]),
        }
    }
}

/// Words that share a style.
#[derive(Clone, Debug, PartialEq)]
pub struct TextRun {
    /// The words.
    pub text: Arc<str>,
    /// How they look.
    pub style: Arc<TextStyle>,
}

/// Everything a text layer says and how it is set.
#[derive(Clone, Debug, PartialEq)]
pub struct Words {
    /// The words, in stretches that share a style. Never empty.
    pub runs: Vec<TextRun>,
    /// Alignment across.
    pub align: TextAlign,
    /// Alignment down.
    pub v_align: VAlign,
    /// The most lines to show.
    pub lines: Option<usize>,
}

impl Words {
    /// Words in one style.
    #[must_use]
    pub fn plain(text: Arc<str>, style: TextStyle) -> Self {
        Self {
            runs: vec![TextRun {
                text,
                style: style.into(),
            }],
            align: TextAlign::Left,
            v_align: VAlign::Top,
            lines: None,
        }
    }

    /// All of the words together.
    #[must_use]
    pub fn text(&self) -> String {
        self.runs.iter().map(|run| &*run.text).collect()
    }

    /// How far all of the letters stand above their line, or 0 when some stand
    /// higher than others.
    ///
    /// Letters that are raised together move up in the room they have. Those
    /// that stand higher than others make a line taller where they need to.
    #[must_use]
    pub fn raised(&self) -> f32 {
        let mut runs = self.runs.iter().filter(|run| !run.text.is_empty());
        let first = runs.next().map_or(0.0, |run| run.style.raise);
        let is_even = runs.all(|run| run.style.raise.to_bits() == first.to_bits());
        if is_even { first } else { 0.0 }
    }
}

/// An icon from a collection.
#[derive(Clone, Debug, PartialEq)]
pub struct Icon {
    /// The collection.
    pub pack: Pack,
    /// Its name there.
    pub name: Arc<str>,
    /// How heavy its lines are.
    pub weight: f32,
}

/// What the names in the layers a script draws mean.
#[derive(Clone, Debug)]
pub struct Scope {
    /// The design whose components, variables and pictures they name.
    pub doc: Arc<Document>,
    /// The theme around them, as far as layers set one.
    pub theme: Theme,
    /// How many scripts drew each other to get to this one.
    pub depth: usize,
}

impl PartialEq for Scope {
    /// Whether both have the same theme. Two versions of a design are
    /// compared as documents, not through the nodes they give.
    fn eq(&self, other: &Self) -> bool {
        self.theme == other.theme && self.depth == other.depth
    }
}

/// What a node is.
#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    /// A box that holds others.
    Frame,
    /// Layers moved together, or joined into one shape.
    Group {
        /// How its shapes are joined, when they are.
        combine: Option<Combine>,
    },
    /// A rectangle.
    Rect,
    /// An ellipse, ring or arc.
    Ellipse {
        /// Degrees clockwise from the right where it starts.
        start: f32,
        /// How many degrees it goes round.
        sweep: f32,
        /// How much of it is hollow.
        hole: f32,
    },
    /// A regular polygon.
    Polygon {
        /// How many sides.
        sides: u32,
    },
    /// Any outline.
    Path {
        /// SVG path data.
        data: Arc<str>,
        /// The part of the path's own space that fills the box.
        view: Option<[f32; 4]>,
        /// Which parts are inside it.
        rule: FillRule,
    },
    /// Words.
    Text(Words),
    /// An icon.
    Icon(Icon),
    /// Layers a script draws once its size is known.
    Script {
        /// The script. `None` when it isn't in the file.
        asset: Option<Arc<Asset>>,
        /// What it is given.
        inputs: Arc<Inputs>,
        /// What its random numbers start from.
        seed: Id,
        /// What the names in its layers mean.
        scope: Arc<Scope>,
    },
    /// A live web page.
    Web {
        /// Its address.
        url: Arc<str>,
        /// The device it thinks it is on.
        device: Device,
        /// How far it is zoomed.
        zoom: f32,
        /// How far it is scrolled.
        scroll: [f32; 2],
    },
    /// A sticky note.
    Note {
        /// What it says.
        text: Arc<str>,
    },
    /// Something that can't be shown, and why.
    Missing(Arc<str>),
}

/// A layer, ready to place and draw.
#[derive(Clone, Debug, PartialEq)]
#[expect(clippy::struct_excessive_bools, reason = "each is a switch of its own")]
pub struct Node {
    /// The way to it.
    pub path: Path,
    /// Its label.
    pub name: Arc<str>,
    /// The component it shows, when it is a use.
    pub of: Option<Ref>,
    /// What it is.
    pub shape: Shape,
    /// Where it asks to be across, from the side `pin` names.
    pub x: f64,
    /// Where it asks to be down.
    pub y: f64,
    /// The sides it is placed from.
    pub pin: Pin,
    /// Whether it is out of its parent's layout.
    pub free: bool,
    /// How many grid columns and rows it covers.
    pub span: (usize, usize),
    /// Its width, as asked for.
    pub w: Sizing,
    /// Its height, as asked for.
    pub h: Sizing,
    /// The least and most its width can be.
    pub w_limits: (f64, f64),
    /// The least and most its height can be.
    pub h_limits: (f64, f64),
    /// Degrees clockwise about its middle.
    pub rotate: f64,
    /// Which way it is mirrored.
    pub flip: Option<Flip>,
    /// How solid it is.
    pub opacity: f32,
    /// How it mixes with what is below.
    pub blend: Blend,
    /// Whether its shape hides what is outside it, for the layers after it.
    pub mask: bool,
    /// Whether what sticks out of it is cut off.
    pub clip: bool,
    /// Whether it can't be picked by hand.
    pub locked: bool,
    /// Where a click on it leads while the page is played.
    pub go: Option<Arc<Go>>,
    /// Whether it stays where it is in the window while its screen scrolls.
    pub stays: bool,
    /// Its fills, with the last one on top.
    pub fills: Arc<[Fill]>,
    /// Its borders, with the last one on top.
    pub borders: Arc<[Border]>,
    /// What is done to it once it is drawn.
    pub effects: Arc<[Fx]>,
    /// Corner radii, clockwise from the top left.
    pub radius: [f32; 4],
    /// How it places its children.
    pub layout: Layout,
    /// What is inside it.
    pub children: Vec<Node>,
    /// Where layout put it, in its parent's space and before it is turned.
    pub rect: Rect,
    /// Where its children's `0, 0` is inside `rect`. Only groups move it.
    pub origin: (f64, f64),
}

impl Node {
    /// A node with nothing asked for.
    #[must_use]
    pub fn new(path: Path, name: &str, shape: Shape) -> Self {
        Self {
            path,
            name: name.into(),
            of: None,
            shape,
            x: 0.0,
            y: 0.0,
            pin: Pin::TOP_LEFT,
            free: false,
            span: (1, 1),
            w: Sizing::Hug,
            h: Sizing::Hug,
            w_limits: (0.0, f64::INFINITY),
            h_limits: (0.0, f64::INFINITY),
            rotate: 0.0,
            flip: None,
            opacity: 1.0,
            blend: Blend::Normal,
            mask: false,
            clip: false,
            locked: false,
            go: None,
            stays: false,
            fills: Arc::from([]),
            borders: Arc::from([]),
            effects: Arc::from([]),
            radius: [0.0; 4],
            layout: Layout::default(),
            children: Vec::new(),
            rect: Rect::default(),
            origin: (0.0, 0.0),
        }
    }

    /// The box around it in its parent's space, once it is turned.
    #[must_use]
    pub fn bounds(&self) -> Rect {
        self.rect.turned(self.rotate)
    }

    /// Visits it and everything inside it, parents first.
    pub fn walk<'a>(&'a self, visit: &mut impl FnMut(&'a Self)) {
        visit(self);
        for child in &self.children {
            child.walk(visit);
        }
    }

    /// The node at a path, here or further in.
    #[must_use]
    pub fn find(&self, path: &Path) -> Option<&Self> {
        if self.path == *path {
            return Some(self);
        }
        self.children.iter().find_map(|child| child.find(path))
    }

    /// How many nodes there are, counting this one.
    #[must_use]
    pub fn count(&self) -> usize {
        1 + self.children.iter().map(Self::count).sum::<usize>()
    }
}

#[cfg(test)]
#[path = "node_tests.rs"]
mod tests;
