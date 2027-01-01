//
//  Zoba
//  key.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Every key a layer can have, and the value each one holds.
//!
//! This table is the only place that knows a key's name, order, type and
//! default. Undo, merging, overrides and the MCP tools all work on keys, so
//! none of them needs to know what a gap or a shadow is.

use std::{collections::BTreeMap, fmt, str::FromStr, sync::Arc};

use serde_json::{Value as Json, json};

use crate::{
    Align, AssetId, Bind, Blend, Case, Combine, Corners, Device, Edges, Effect, Expected, FillRule,
    Flip, Gap, Go, Inputs, JsonMap, Justify, Kind, LayoutMode, Overrides, Pack, Paints, Path, Pin,
    Place, PropDefs, Real, Ref, Run, Size, Stroke, TextAlign, TextValue, Theme, Tracks, VAlign,
    VariantAxes,
    json::{list, object, text},
    paint::{inputs_from_json, inputs_to_json},
};

/// What a key holds.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Value {
    /// A number.
    Number(Bind<Real>),
    /// On or off.
    Toggle(Bind<bool>),
    /// Literal words: a name, a note or path data.
    Words(Arc<str>),
    /// A font family or an icon's name.
    Name(Bind<Arc<str>>),
    /// The words of a text layer.
    Text(TextValue),
    /// Text with mixed styles.
    Runs(Arc<[Run]>),
    /// A width or height.
    Size(Size),
    /// The space between children.
    Gap(Arc<Gap>),
    /// Padding.
    Edges(Arc<Edges>),
    /// Corner radii.
    Corners(Arc<Corners>),
    /// Fills.
    Paints(Paints),
    /// Borders.
    Strokes(Arc<[Stroke]>),
    /// Shadows, blurs and the rest.
    Effects(Arc<[Effect]>),
    /// Axis values, for a theme or a variant.
    Theme(Arc<Theme>),
    /// The axes a set of variants differs in.
    VariantAxes(Arc<VariantAxes>),
    /// A component's named parts.
    PropDefs(Arc<PropDefs>),
    /// A component.
    Ref(Arc<Ref>),
    /// A part of a use.
    Path(Path),
    /// A script.
    Asset(AssetId),
    /// Values for a component's named parts.
    Set(Arc<SetValues>),
    /// Changes to a component's parts.
    Overrides(Arc<Overrides>),
    /// A script's inputs.
    Inputs(Arc<Inputs>),
    /// A fixed list of numbers: an arc, a box or a scroll position.
    Numbers(Arc<[Real]>),
    /// Font features.
    Features(Arc<[Arc<str>]>),
    /// Variable font axes.
    FontAxes(Arc<BTreeMap<Arc<str>, Real>>),
    /// Grid columns.
    Tracks(Arc<Tracks>),
    /// Mirroring.
    Flip(Flip),
    /// Mixing with what is below.
    Blend(Blend),
    /// In the parent's layout or out of it.
    Place(Place),
    /// The sides a free layer is placed from.
    Pin(Pin),
    /// How children are placed.
    Layout(LayoutMode),
    /// Along the main axis.
    Justify(Justify),
    /// Across the main axis.
    Align(Align),
    /// How a group joins its shapes.
    Combine(Combine),
    /// Which parts of a path are inside.
    Rule(FillRule),
    /// Text alignment across.
    TextAlign(TextAlign),
    /// Text alignment down.
    VAlign(VAlign),
    /// Letter case.
    Case(Case),
    /// An icon collection.
    Pack(Pack),
    /// The device a web page sees.
    Device(Device),
    /// Where a click leads.
    Go(Arc<Go>),
    /// Something Zoba keeps without reading.
    Opaque(Opaque),
}

/// JSON kept as it came, compared by what it says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Opaque(pub Arc<Json>);

impl std::hash::Hash for Opaque {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.0.to_string().hash(state);
    }
}

/// Values for a component's named parts, by name. Each is read as the key its
/// part changes, once the component is known.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SetValues(pub BTreeMap<Arc<str>, Json>);

impl std::hash::Hash for SetValues {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        for (name, value) in &self.0 {
            name.hash(state);
            value.to_string().hash(state);
        }
    }
}

/// Lists every key once: its variant, its name in the file, and how its value
/// is read. The order here is the order keys are written in.
macro_rules! keys {
    ($($(#[$meta:meta])* $variant:ident = $name:literal, $read:expr;)+) => {
        /// A key a layer can have.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        #[repr(u8)]
        pub enum Key { $($(#[$meta])* $variant,)+ }

        impl Key {
            /// Every key, in the order files write them.
            pub const ALL: &[Self] = &[$(Self::$variant,)+];

            /// Its name in the file.
            #[must_use]
            pub const fn name(self) -> &'static str {
                match self { $(Self::$variant => $name,)+ }
            }

            /// Reads a value for this key.
            ///
            /// # Errors
            ///
            /// Says what the key takes when `json` doesn't fit.
            pub fn read(self, json: &Json) -> Result<Value, Expected> {
                let read: fn(&Json) -> Result<Value, Expected> = match self { $(Self::$variant => $read,)+ };
                read(json).map_err(|error| error.at(self.name()))
            }
        }

        impl FromStr for Key {
            type Err = ();

            fn from_str(name: &str) -> Result<Self, ()> {
                match name { $($name => Ok(Self::$variant),)+ _ => Err(()) }
            }
        }
    };
}

fn number(json: &Json) -> Result<Value, Expected> {
    Bind::length(json).map(Value::Number)
}

fn fraction(json: &Json) -> Result<Value, Expected> {
    Bind::fraction(json).map(Value::Number)
}

fn toggle(json: &Json) -> Result<Value, Expected> {
    Bind::toggle(json).map(Value::Toggle)
}

fn words(json: &Json) -> Result<Value, Expected> {
    text(json, "text").map(|words| Value::Words(words.into()))
}

fn size(json: &Json) -> Result<Value, Expected> {
    Size::from_json(json).map(Value::Size)
}

fn theme(json: &Json) -> Result<Value, Expected> {
    Theme::from_json(json).map(|theme| Value::Theme(theme.into()))
}

fn numbers<const N: usize>(json: &Json, wanted: &'static str) -> Result<Value, Expected> {
    let values = list(json, wanted, |json| {
        json.as_f64()
            .and_then(Real::new)
            .ok_or_else(|| Expected::new("a number", json))
    })?;
    if values.len() == N {
        Ok(Value::Numbers(values.into()))
    } else {
        Err(Expected::new(wanted, json))
    }
}

/// Columns covered, or columns and rows.
fn span(json: &Json) -> Result<Value, Expected> {
    const WANTED: &str = "a number of columns, or [columns, rows]";
    let whole = |json: &Json| {
        json.as_u64()
            .filter(|count| (1..=200).contains(count))
            .and_then(|count| i32::try_from(count).ok())
            .map(Real::from)
            .ok_or_else(|| Expected::new(WANTED, json))
    };
    let (columns, rows) = match json.as_array().map(Vec::as_slice) {
        None => (whole(json)?, Real::ONE),
        Some([columns, rows]) => (whole(columns)?, whole(rows)?),
        Some(_) => return Err(Expected::new(WANTED, json)),
    };
    Ok(Value::Numbers([columns, rows].into()))
}

/// Font weights by the names CSS and type designers use.
fn weight(json: &Json) -> Result<Value, Expected> {
    let named = json.as_str().and_then(|name| {
        match name
            .to_ascii_lowercase()
            .replace(['-', ' ', '_'], "")
            .as_str()
        {
            "thin" | "100" => Some(100),
            "extralight" | "ultralight" | "200" => Some(200),
            "light" | "300" => Some(300),
            "normal" | "regular" | "book" | "400" => Some(400),
            "medium" | "500" => Some(500),
            "semibold" | "demibold" | "600" => Some(600),
            "bold" | "700" => Some(700),
            "extrabold" | "ultrabold" | "800" => Some(800),
            "black" | "heavy" | "900" => Some(900),
            _ => None,
        }
    });
    match named {
        Some(weight) => Ok(Value::Number(Bind::Is(Real::from(weight)))),
        None => Bind::length(json)
            .map(Value::Number)
            .map_err(|_| Expected::new("a weight from 100 to 900, or \"$variable\"", json)),
    }
}

/// A font feature. One that is on is only its name, and others say which of
/// its forms they want: `ss01=2`, or `calt=0` for one that is off.
fn feature(text: &str) -> Option<Arc<str>> {
    let (tag, form) = match text.split_once('=') {
        Some((tag, form)) => (tag, form.trim().parse::<u8>().ok()?),
        None => text.strip_prefix('-').map_or((text, 1), |tag| (tag, 0)),
    };
    let fits = tag.len() == 4 && tag.bytes().all(|byte| byte.is_ascii_alphanumeric());
    fits.then(|| match form {
        1 => tag.into(),
        form => format!("{tag}={form}").into(),
    })
}

fn features(json: &Json) -> Result<Value, Expected> {
    let tag = |json: &Json| {
        let own = text(json, "a font feature such as \"tnum\"")?;
        feature(own).ok_or_else(|| {
            let wanted =
                "a font feature of 4 letters, such as \"tnum\", or \"calt=0\" for one that is off";
            Expected::new(wanted, json)
        })
    };
    list(json, "a list of font features, such as [\"tnum\"]", tag)
        .map(|tags: Vec<Arc<str>>| Value::Features(tags.into()))
}

fn font_axes(json: &Json) -> Result<Value, Expected> {
    object(json, "an object such as {\"opsz\":32}")?
        .iter()
        .map(|(tag, value)| {
            let value = value
                .as_f64()
                .and_then(Real::new)
                .filter(|_| tag.len() == 4 && tag.is_ascii());
            value
                .map(|value| (tag.as_str().into(), value))
                .ok_or_else(|| Expected::new("a 4 letter axis and a number", json))
        })
        .collect::<Result<BTreeMap<_, _>, _>>()
        .map(|axes| Value::FontAxes(axes.into()))
}

keys! {
    /// Its label in the Layers list.
    Name = "name", words;
    /// Whether it is a component others can use.
    Component = "component", toggle;
    /// Where it is across.
    X = "x", number;
    /// Where it is down.
    Y = "y", number;
    /// Its width.
    W = "w", size;
    /// Its height.
    H = "h", size;
    /// The narrowest it gets.
    MinW = "minW", number;
    /// The widest it gets.
    MaxW = "maxW", number;
    /// The shortest it gets.
    MinH = "minH", number;
    /// The tallest it gets.
    MaxH = "maxH", number;
    /// Degrees clockwise around its middle.
    Rotate = "rotate", number;
    /// Which way it is mirrored.
    Flip = "flip", |json| Flip::from_json(json).map(Value::Flip);
    /// Out of its parent's layout.
    Place = "place", |json| Place::from_json(json).map(Value::Place);
    /// The sides it is placed from.
    Pin = "pin", |json| Pin::from_json(json).map(Value::Pin);
    /// The component a use shows.
    Of = "of", |json| text(json, "a component's ID")?.parse().map(|of: Ref| Value::Ref(of.into())).map_err(|_| Expected::new("a component's ID", json));
    /// Which variant a use shows, or a component is.
    Variant = "variant", theme;
    /// Values for the component's named parts.
    Set = "set", |json| {
        let values = object(json, "an object such as {\"label\":\"Rent\"}")?;
        Ok(Value::Set(SetValues(values.iter().map(|(name, value)| (name.as_str().into(), value.clone())).collect()).into()))
    };
    /// Changes to the component's other parts.
    Override = "override", |json| Overrides::from_json(json).map(|all| Value::Overrides(all.into()));
    /// The part of a use this layer stands in for.
    Replaces = "replaces", |json| text(json, "a part's path")?.parse().map(Value::Path).map_err(|_| Expected::new("a part's path, such as \"r3nt8901/ic0n4567\"", json));
    /// The words of a text layer or note.
    Text = "text", |json| TextValue::from_json(json).map(Value::Text);
    /// Text with mixed styles.
    Runs = "runs", |json| list(json, "a list of runs, such as [{\"text\":\"Due \"},{\"text\":\"Friday\",\"weight\":700}]", Run::from_json).map(|runs| Value::Runs(runs.into()));
    /// The font family.
    Font = "font", |json| Bind::name(json, "a font's name").map(Value::Name);
    /// The size of the letters.
    FontSize = "size", number;
    /// The icon collection.
    Pack = "pack", |json| Pack::from_json(json).map(Value::Pack);
    /// The icon's name.
    Icon = "icon", |json| Bind::name(json, "an icon's name").map(Value::Name);
    /// How heavy the letters or lines are.
    Weight = "weight", weight;
    /// Slanted letters.
    Italic = "italic", toggle;
    /// The height of a line, as a multiple of the font size.
    LineHeight = "lineHeight", number;
    /// Extra space between letters, in pixels.
    Tracking = "tracking", number;
    /// How far letters stand above their line, in pixels. Less than nothing is
    /// below it.
    Raise = "raise", number;
    /// Text alignment across.
    TextAlign = "textAlign", |json| TextAlign::from_json(json).map(Value::TextAlign);
    /// Text alignment down.
    VAlign = "vAlign", |json| VAlign::from_json(json).map(Value::VAlign);
    /// A line under the text.
    Underline = "underline", toggle;
    /// A line through the text.
    Strike = "strike", toggle;
    /// Where the text leads.
    Link = "link", words;
    /// The most lines to show, before an ellipsis.
    Lines = "lines", number;
    /// A change of letter case.
    Case = "case", |json| Case::from_json(json).map(Value::Case);
    /// OpenType features.
    Features = "features", features;
    /// Variable font axes.
    Axes = "axes", font_axes;
    /// SVG path data.
    Data = "d", words;
    /// The part of the path's own space that fills the layer.
    Box = "box", |json| numbers::<4>(json, "x, y, width and height, such as [0,0,24,24]");
    /// Which parts of the path are inside it.
    Rule = "rule", |json| FillRule::from_json(json).map(Value::Rule);
    /// Where an ellipse starts and how far it goes round.
    Arc = "arc", |json| numbers::<2>(json, "a start and a sweep in degrees, such as [0,270]");
    /// How much of an ellipse is hollow.
    Hole = "hole", fraction;
    /// How many sides a polygon has.
    Sides = "sides", number;
    /// How a group joins its shapes.
    Combine = "combine", |json| Combine::from_json(json).map(Value::Combine);
    /// The script that draws the layer.
    Asset = "asset", |json| text(json, "an asset's ID")?.parse().map(Value::Asset).map_err(|_| Expected::new("an asset's ID", json));
    /// What the script is given.
    Inputs = "inputs", |json| inputs_from_json(json).map(|inputs| Value::Inputs(inputs.into()));
    /// The web page.
    Url = "url", words;
    /// The device the page thinks it is on.
    Device = "device", |json| Device::from_json(json).map(Value::Device);
    /// How far the page is zoomed.
    Zoom = "zoom", number;
    /// How far the page is scrolled.
    Scroll = "scroll", |json| numbers::<2>(json, "two numbers, such as [0,400]");
    /// How children are placed.
    Layout = "layout", |json| LayoutMode::from_json(json).map(Value::Layout);
    /// Grid columns.
    Columns = "columns", |json| Tracks::from_json(json).map(|tracks| Value::Tracks(tracks.into()));
    /// How many grid columns and rows it covers.
    Span = "span", span;
    /// The space between children.
    Gap = "gap", |json| Gap::from_json(json).map(|gap| Value::Gap(gap.into()));
    /// The space around them.
    Padding = "padding", |json| Edges::from_json(json).map(|edges| Value::Edges(edges.into()));
    /// Where they go along the main axis.
    Justify = "justify", |json| Justify::from_json(json).map(Value::Justify);
    /// Where they go across it.
    Align = "align", |json| Align::from_json(json).map(Value::Align);
    /// Whether they start a new line when they run out of room.
    Wrap = "wrap", toggle;
    /// Whether what sticks out is cut off.
    Clip = "clip", toggle;
    /// Fills.
    Fill = "fill", |json| Paints::from_json(json).map(Value::Paints);
    /// Borders.
    Stroke = "stroke", |json| Stroke::list_from_json(json).map(Value::Strokes);
    /// Corner radii.
    Radius = "radius", |json| Corners::from_json(json).map(|corners| Value::Corners(corners.into()));
    /// Shadows, blurs, glass and shaders.
    Effects = "effects", |json| Effect::list_from_json(json).map(Value::Effects);
    /// How solid it is.
    Opacity = "opacity", fraction;
    /// How it mixes with what is below.
    Blend = "blend", |json| Blend::from_json(json).map(Value::Blend);
    /// Hides what is outside it, for the layers after it.
    Mask = "mask", toggle;
    /// Not drawn, and takes no room.
    Hidden = "hidden", toggle;
    /// Can't be picked by hand.
    Locked = "locked", toggle;
    /// Axis values for it and everything inside.
    Theme = "theme", theme;
    /// A frame each use can fill.
    Slot = "slot", toggle;
    /// The axes the variants inside differ in.
    Variants = "variants", |json| VariantAxes::from_json(json).map(|axes| Value::VariantAxes(axes.into()));
    /// The component's named parts.
    Props = "props", |json| PropDefs::from_json(json).map(|props| Value::PropDefs(props.into()));
    /// Where a click on it leads while the page is played.
    Go = "go", |json| Go::from_json(json).map(|go| Value::Go(go.into()));
    /// Whether it stays where it is in the window while its screen scrolls.
    Stay = "stay", toggle;
    /// A note for agents.
    About = "about", words;
    /// What an imported layer had that Zoba doesn't use.
    Pen = "pen", |json| Ok(Value::Opaque(Opaque(Arc::new(json.clone()))));
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// Zoba's name for a key people know from CSS, Figma or Pen.
#[must_use]
pub fn alias(name: &str) -> Option<&'static str> {
    Some(match name {
        "width" => "w",
        "height" => "h",
        "minWidth" => "minW",
        "maxWidth" => "maxW",
        "minHeight" => "minH",
        "maxHeight" => "maxH",
        "rotation" | "rotate_deg" => "rotate",
        "position" => "place",
        "ref" | "component_id" => "of",
        "overrides" | "descendants" => "override",
        "content" | "characters" | "label" => "text",
        "fontFamily" | "family" => "font",
        "fontSize" => "size",
        "fontWeight" => "weight",
        "letterSpacing" => "tracking",
        "baselineShift" | "baselineOffset" => "raise",
        "textAlignVertical" | "verticalAlign" => "vAlign",
        "strikethrough" => "strike",
        "href" => "link",
        "maxLines" | "lineClamp" => "lines",
        "textTransform" | "textCase" => "case",
        "fontFeatures" => "features",
        "geometry" | "pathData" | "svgPath" | "data" => "d",
        "viewBox" => "box",
        "fillRule" => "rule",
        "innerRadius" => "hole",
        "polygonCount" | "pointCount" => "sides",
        "library" | "iconSet" => "pack",
        "flexDirection" | "layoutMode" | "direction" => "layout",
        "gridTemplateColumns" => "columns",
        "spacing" | "itemSpacing" => "gap",
        "justifyContent" => "justify",
        "alignItems" => "align",
        "flexWrap" => "wrap",
        "overflow" | "clipsContent" => "clip",
        "background" | "backgroundColor" | "color" | "fills" => "fill",
        "border" | "strokes" => "stroke",
        "cornerRadius" | "borderRadius" => "radius",
        "effect" | "shadow" | "boxShadow" => "effects",
        "blendMode" | "mixBlendMode" => "blend",
        "context" | "notes" => "about",
        "reusable" => "component",
        "onClick" | "onTap" | "goTo" | "navigateTo" => "go",
        "sticky" | "stays" => "stay",
        _ => return None,
    })
}

impl Key {
    /// Whether this value says nothing a layer of this kind wouldn't do
    /// anyway. Files leave such values out.
    ///
    /// A use keeps them, because there they undo what the component says.
    #[must_use]
    pub fn is_default(self, kind: &Kind, value: &Value) -> bool {
        let number = |plain: Real| *value == Value::Number(Bind::Is(plain));
        match self {
            Self::X | Self::Y => return number(Real::ZERO),
            Self::Name | Self::About | Self::Link => {
                return matches!(value, Value::Words(words) if words.is_empty());
            }
            Self::Place => return *value == Value::Place(Place::Flow),
            Self::Pin => return *value == Value::Pin(Pin::TOP_LEFT),
            Self::Set => return matches!(value, Value::Set(set) if set.0.is_empty()),
            Self::Override => return matches!(value, Value::Overrides(all) if all.0.is_empty()),
            Self::Props => return matches!(value, Value::PropDefs(props) if props.0.is_empty()),
            Self::Theme | Self::Variant => {
                return matches!(value, Value::Theme(theme) if theme.0.is_empty());
            }
            Self::Component | Self::Locked => return *value == Value::Toggle(Bind::Is(false)),
            _ => {}
        }
        if *kind == Kind::Use {
            return false;
        }
        match self {
            Self::W | Self::H => *value == Value::Size(Size::Hug),
            Self::Rotate | Self::Tracking | Self::Raise | Self::Hole => number(Real::ZERO),
            Self::Opacity | Self::Zoom => number(Real::ONE),
            Self::Weight => number(Real::from(400)),
            Self::Blend => *value == Value::Blend(Blend::Normal),
            Self::Flip => *value == Value::Flip(Flip::None),
            Self::Layout => *value == Value::Layout(LayoutMode::Free),
            Self::Justify => *value == Value::Justify(Justify::Start),
            Self::Align => *value == Value::Align(Align::Start),
            Self::TextAlign => *value == Value::TextAlign(TextAlign::Left),
            Self::VAlign => *value == Value::VAlign(VAlign::Top),
            Self::Rule => *value == Value::Rule(FillRule::Nonzero),
            Self::Pack => *value == Value::Pack(Pack::Lucide),
            Self::Device => *value == Value::Device(Device::Desktop),
            Self::Gap => {
                matches!(value, Value::Gap(gap) if gap.row == Bind::Is(Real::ZERO) && gap.column == Bind::Is(Real::ZERO))
            }
            Self::Padding => {
                matches!(value, Value::Edges(edges) if **edges == Edges::all(Bind::Is(Real::ZERO)))
            }
            Self::Radius => {
                matches!(value, Value::Corners(corners) if **corners == Corners::all(Bind::Is(Real::ZERO)))
            }
            // Text and icons are black without the key, and a note is yellow.
            Self::Fill => {
                !matches!(kind, Kind::Text | Kind::Icon | Kind::Note)
                    && matches!(value, Value::Paints(paints) if paints.0.is_empty())
            }
            Self::Stroke => matches!(value, Value::Strokes(strokes) if strokes.is_empty()),
            Self::Effects => matches!(value, Value::Effects(effects) if effects.is_empty()),
            Self::Runs => matches!(value, Value::Runs(runs) if runs.is_empty()),
            Self::Features => matches!(value, Value::Features(features) if features.is_empty()),
            Self::Axes => matches!(value, Value::FontAxes(axes) if axes.is_empty()),
            Self::Inputs => matches!(value, Value::Inputs(inputs) if inputs.is_empty()),
            Self::Variants => matches!(value, Value::VariantAxes(axes) if axes.0.is_empty()),
            Self::Arc => {
                matches!(value, Value::Numbers(arc) if **arc == [Real::ZERO, Real::from(360)])
            }
            Self::Scroll => {
                matches!(value, Value::Numbers(at) if **at == [Real::ZERO, Real::ZERO])
            }
            Self::Span => matches!(value, Value::Numbers(span) if **span == [Real::ONE, Real::ONE]),
            Self::Italic
            | Self::Underline
            | Self::Strike
            | Self::Wrap
            | Self::Clip
            | Self::Mask
            | Self::Hidden
            | Self::Stay
            | Self::Slot => *value == Value::Toggle(Bind::Is(false)),
            _ => false,
        }
    }

    /// Whether the key means anything on a layer of this kind.
    #[must_use]
    pub fn fits(self, kind: &Kind) -> bool {
        use Kind::{
            Ellipse, Frame, Group, Icon, Note, Other, Path, Polygon, Rect, Script, Text, Use, Web,
        };
        match self {
            // A use passes anything on to its component.
            _ if matches!(kind, Use | Other(_)) => {
                !matches!(self, Self::Component if matches!(kind, Other(_)))
            }
            Self::Of | Self::Set | Self::Override => false,
            Self::Text => matches!(kind, Text | Note),
            Self::Runs
            | Self::Font
            | Self::FontSize
            | Self::Italic
            | Self::LineHeight
            | Self::Tracking
            | Self::Raise
            | Self::TextAlign
            | Self::VAlign
            | Self::Underline
            | Self::Strike
            | Self::Link
            | Self::Lines
            | Self::Case
            | Self::Features
            | Self::Axes => *kind == Text,
            Self::Weight => matches!(kind, Text | Icon),
            Self::Pack | Self::Icon => *kind == Icon,
            Self::Data | Self::Box | Self::Rule => *kind == Path,
            Self::Arc | Self::Hole => *kind == Ellipse,
            Self::Sides => *kind == Polygon,
            Self::Combine => *kind == Group,
            Self::Asset | Self::Inputs => *kind == Script,
            Self::Url | Self::Device | Self::Zoom | Self::Scroll => *kind == Web,
            Self::Layout
            | Self::Columns
            | Self::Gap
            | Self::Padding
            | Self::Justify
            | Self::Align
            | Self::Wrap
            | Self::Slot
            | Self::Variants => *kind == Frame,
            Self::Clip => matches!(kind, Frame | Script),
            Self::Radius => matches!(kind, Frame | Rect | Polygon | Web),
            // A note's fill is its paper.
            Self::Fill => *kind != Script,
            Self::Stroke => !matches!(kind, Note | Script),
            Self::Effects => *kind != Note,
            _ => true,
        }
    }
}

impl Value {
    /// The value as the file writes it.
    #[must_use]
    pub fn to_json(&self) -> Json {
        match self {
            Self::Number(value) => value.to_json(),
            Self::Toggle(value) => value.to_json(),
            Self::Words(words) => json!(**words),
            Self::Name(name) => name.to_json(),
            Self::Text(text) => text.to_json(),
            Self::Runs(runs) => runs.iter().map(Run::to_json).collect(),
            Self::Size(size) => size.to_json(),
            Self::Gap(gap) => gap.to_json(),
            Self::Edges(edges) => edges.to_json(),
            Self::Corners(corners) => corners.to_json(),
            Self::Paints(paints) => paints.to_json(),
            Self::Strokes(strokes) => Stroke::list_to_json(strokes),
            Self::Effects(effects) => effects.iter().map(Effect::to_json).collect(),
            Self::Theme(theme) => theme.to_json(),
            Self::VariantAxes(axes) => axes.to_json(),
            Self::PropDefs(props) => props.to_json(),
            Self::Ref(of) => json!(of.to_string()),
            Self::Path(path) => json!(path.to_string()),
            Self::Asset(asset) => json!(asset.as_str()),
            Self::Set(set) => set
                .0
                .iter()
                .map(|(name, value)| (name.to_string(), value.clone()))
                .collect::<JsonMap>()
                .into(),
            Self::Overrides(all) => all.to_json(),
            Self::Inputs(inputs) => inputs_to_json(inputs),
            Self::Numbers(values) => values.iter().map(|value| value.to_json()).collect(),
            Self::Features(tags) => tags.iter().map(|tag| json!(**tag)).collect(),
            Self::FontAxes(axes) => axes
                .iter()
                .map(|(tag, value)| (tag.to_string(), value.to_json()))
                .collect::<JsonMap>()
                .into(),
            Self::Tracks(tracks) => tracks.to_json(),
            Self::Flip(value) => value.to_json(),
            Self::Blend(value) => value.to_json(),
            Self::Place(place) => place.to_json(),
            Self::Pin(pin) => pin.to_json(),
            Self::Layout(value) => value.to_json(),
            Self::Justify(value) => value.to_json(),
            Self::Align(value) => value.to_json(),
            Self::Combine(value) => value.to_json(),
            Self::Rule(value) => value.to_json(),
            Self::TextAlign(value) => value.to_json(),
            Self::VAlign(value) => value.to_json(),
            Self::Case(value) => value.to_json(),
            Self::Pack(value) => value.to_json(),
            Self::Device(value) => value.to_json(),
            Self::Go(go) => go.to_json(),
            Self::Opaque(json) => (*json.0).clone(),
        }
    }
}

#[cfg(test)]
#[path = "key_tests.rs"]
mod tests;
