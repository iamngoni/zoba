//
//  Zoba
//  value.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The values a layer's keys can hold, apart from paints and text.

use std::{collections::BTreeMap, sync::Arc};

use serde_json::{Value as Json, json};

use crate::{
    Color, Expected, Id, JsonMap, Key, Name, Path, Props, Real,
    json::{list, object, text},
};

/// A value, or the name of the variable that supplies it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Bind<T> {
    /// The value itself.
    Is(T),
    /// The variable it follows.
    Var(Name),
}

impl<T> Bind<T> {
    /// The value, when it doesn't follow a variable.
    pub fn literal(&self) -> Option<&T> {
        match self {
            Self::Is(value) => Some(value),
            Self::Var(_) => None,
        }
    }

    /// The variable's name, when it follows one.
    pub fn variable(&self) -> Option<&Name> {
        match self {
            Self::Is(_) => None,
            Self::Var(name) => Some(name),
        }
    }
}

impl<T> From<T> for Bind<T> {
    fn from(value: T) -> Self {
        Self::Is(value)
    }
}

/// The variable a piece of JSON names, written `"$name"`.
pub(crate) fn variable(json: &Json) -> Option<Name> {
    let name = json.as_str()?.strip_prefix('$')?;
    (!name.is_empty()).then(|| name.into())
}

fn bound<T>(
    json: &Json,
    read: impl FnOnce(&Json) -> Result<T, Expected>,
) -> Result<Bind<T>, Expected> {
    variable(json).map_or_else(|| read(json).map(Bind::Is), |name| Ok(Bind::Var(name)))
}

fn number(
    json: &Json,
    wanted: &'static str,
    make: fn(f64) -> Option<Real>,
) -> Result<Real, Expected> {
    json.as_f64()
        .and_then(make)
        .ok_or_else(|| Expected::new(wanted, json))
}

impl Bind<Real> {
    pub(crate) fn length(json: &Json) -> Result<Self, Expected> {
        bound(json, |json| {
            number(json, "a number or \"$variable\"", Real::new)
        })
    }

    pub(crate) fn fraction(json: &Json) -> Result<Self, Expected> {
        bound(json, |json| {
            number(
                json,
                "a number from 0 to 1, or \"$variable\"",
                Real::fraction,
            )
        })
    }

    pub(crate) fn to_json(&self) -> Json {
        match self {
            Self::Is(value) => value.to_json(),
            Self::Var(name) => Json::String(format!("${name}")),
        }
    }
}

impl Bind<bool> {
    pub(crate) fn toggle(json: &Json) -> Result<Self, Expected> {
        bound(json, |json| {
            json.as_bool()
                .ok_or_else(|| Expected::new("true, false or \"$variable\"", json))
        })
    }

    pub(crate) fn to_json(&self) -> Json {
        match self {
            Self::Is(value) => Json::Bool(*value),
            Self::Var(name) => Json::String(format!("${name}")),
        }
    }
}

impl Bind<Color> {
    pub(crate) fn color(json: &Json) -> Result<Self, Expected> {
        const WANTED: &str = "a colour such as \"#2F9E80\", or \"$variable\"";
        bound(json, |json| {
            text(json, WANTED)?
                .parse()
                .map_err(|_| Expected::new(WANTED, json))
        })
    }

    pub(crate) fn to_json(&self) -> Json {
        Json::String(match self {
            Self::Is(value) => value.to_string(),
            Self::Var(name) => format!("${name}"),
        })
    }
}

impl Bind<Arc<str>> {
    pub(crate) fn name(json: &Json, wanted: &'static str) -> Result<Self, Expected> {
        bound(json, |json| match text(json, wanted)?.trim() {
            "" => Err(Expected::new(wanted, json)),
            name => Ok(name.into()),
        })
    }

    pub(crate) fn to_json(&self) -> Json {
        Json::String(match self {
            Self::Is(value) => value.to_string(),
            Self::Var(name) => format!("${name}"),
        })
    }
}

/// Writes an enum whose values are words in the file, in one table.
macro_rules! words {
    ($(#[$meta:meta])* $name:ident { $($(#[$item:meta])* $variant:ident = $word:literal $(| $other:literal)*,)+ }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum $name { $($(#[$item])* $variant,)+ }

        impl $name {
            /// Every value, in the order menus show them.
            pub const ALL: &[Self] = &[$(Self::$variant,)+];

            /// The word the file uses.
            #[must_use]
            pub const fn word(self) -> &'static str {
                match self { $(Self::$variant => $word,)+ }
            }

            /// The value a word stands for. Common names from CSS, Figma and
            /// Pen are understood too.
            #[must_use]
            pub fn from_word(word: &str) -> Option<Self> {
                match word { $($word $(| $other)* => Some(Self::$variant),)+ _ => None }
            }

            pub(crate) fn from_json(json: &serde_json::Value) -> Result<Self, crate::Expected> {
                json.as_str().and_then(Self::from_word).ok_or_else(|| {
                    crate::Expected::new(concat!("one of", $(" ", $word),+), json)
                })
            }

            pub(crate) fn to_json(self) -> serde_json::Value {
                serde_json::Value::String(self.word().to_owned())
            }
        }
    };
}
pub(crate) use words;

words! {
    /// Which way a layer is mirrored.
    Flip {
        /// Left to right.
        X = "x" | "horizontal",
        /// Top to bottom.
        Y = "y" | "vertical",
        /// Both.
        Both = "xy" | "both",
        /// Not at all, which undoes what a component says.
        None = "none",
    }
}

words! {
    /// Whether a layer takes part in its parent's layout.
    Place {
        /// It goes where its `x` and `y` say.
        Free = "free" | "absolute" | "fixed",
        /// The layout places it, which undoes what a component says.
        Flow = "flow" | "auto" | "static" | "relative",
    }
}

words! {
    /// How a frame places its children.
    LayoutMode {
        /// Where each child's `x` and `y` say.
        Free = "free" | "none" | "absolute",
        /// Side by side.
        Row = "row" | "horizontal",
        /// One under another.
        Column = "column" | "vertical" | "col",
        /// In columns and rows.
        Grid = "grid",
    }
}

words! {
    /// Where children go along the main axis.
    Justify {
        /// Together at the start.
        Start = "start" | "flex-start" | "left" | "top",
        /// Together in the middle.
        Center = "center" | "middle",
        /// Together at the end.
        End = "end" | "flex-end" | "right" | "bottom",
        /// Spread out, touching both ends.
        Between = "between" | "space-between" | "space_between",
        /// Spread out, with half a space at each end.
        Around = "around" | "space-around" | "space_around",
        /// Spread out, with a full space at each end.
        Evenly = "evenly" | "space-evenly" | "space_evenly",
    }
}

words! {
    /// Where children go across the main axis.
    Align {
        /// At the start.
        Start = "start" | "flex-start" | "left" | "top",
        /// In the middle.
        Center = "center" | "middle",
        /// At the end.
        End = "end" | "flex-end" | "right" | "bottom",
        /// As wide or tall as the space allows.
        Stretch = "stretch",
        /// With their first lines of text level.
        Baseline = "baseline",
    }
}

words! {
    /// How a group joins its shapes into one.
    Combine {
        /// Everything any of them covers.
        Union = "union" | "unite",
        /// The first, less all the others.
        Subtract = "subtract",
        /// Only what all of them cover.
        Intersect = "intersect",
        /// What an odd number of them cover.
        Exclude = "exclude" | "xor",
    }
}

words! {
    /// Which parts of a path that crosses itself are inside it.
    FillRule {
        /// Everything it winds around.
        Nonzero = "nonzero",
        /// Every other overlap.
        Evenodd = "evenodd" | "even-odd",
    }
}

words! {
    /// The icon collections Zoba knows.
    Pack {
        /// Lucide.
        Lucide = "lucide",
        /// Phosphor.
        Phosphor = "phosphor",
        /// Feather.
        Feather = "feather",
        /// Material Symbols, rounded.
        MaterialRounded = "material-rounded" | "material" | "Material Symbols Rounded",
        /// Material Symbols, outlined.
        MaterialOutlined = "material-outlined" | "Material Symbols Outlined",
        /// Material Symbols, sharp.
        MaterialSharp = "material-sharp" | "Material Symbols Sharp",
    }
}

words! {
    /// The device a live web page thinks it is on.
    Device {
        /// A computer with a mouse.
        Desktop = "desktop",
        /// A tablet.
        Tablet = "tablet",
        /// A tablet on its side.
        TabletLandscape = "tablet-landscape",
        /// A phone.
        Phone = "phone" | "mobile",
        /// A phone on its side.
        PhoneLandscape = "phone-landscape",
    }
}

words! {
    /// The side of the parent `x` is measured from.
    PinX {
        /// The left side.
        Left = "left",
        /// The right side.
        Right = "right",
        /// The middle.
        Center = "center",
    }
}

words! {
    /// The side of the parent `y` is measured from.
    PinY {
        /// The top.
        Top = "top",
        /// The bottom.
        Bottom = "bottom",
        /// The middle.
        Middle = "middle" | "center",
    }
}

/// Where a free layer's `x` and `y` are measured from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Pin {
    /// Across.
    pub x: PinX,
    /// Down.
    pub y: PinY,
}

impl Pin {
    /// The top-left corner, where layers are placed from unless they say so.
    pub const TOP_LEFT: Self = Self {
        x: PinX::Left,
        y: PinY::Top,
    };

    pub(crate) fn from_json(json: &Json) -> Result<Self, Expected> {
        const WANTED: &str = "two sides, such as [\"right\",\"top\"]";
        match json.as_array().map(Vec::as_slice) {
            Some([x, y]) => Ok(Self {
                x: PinX::from_json(x).map_err(|error| error.item(0))?,
                y: PinY::from_json(y).map_err(|error| error.item(1))?,
            }),
            _ => Err(Expected::new(WANTED, json)),
        }
    }

    pub(crate) fn to_json(self) -> Json {
        Json::Array(vec![self.x.to_json(), self.y.to_json()])
    }
}

/// A width or a height.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Size {
    /// As big as what is inside.
    Hug,
    /// A share of the room the parent has left.
    Fill,
    /// This big.
    Is(Bind<Real>),
}

impl Size {
    pub(crate) fn from_json(json: &Json) -> Result<Self, Expected> {
        match json.as_str() {
            Some("hug" | "fit" | "fit_content" | "fit-content" | "auto") => Ok(Self::Hug),
            Some("fill" | "fill_container" | "100%") => Ok(Self::Fill),
            _ => Bind::length(json)
                .map(Self::Is)
                .map_err(|_| Expected::new("a number, \"hug\", \"fill\" or \"$variable\"", json)),
        }
    }

    pub(crate) fn to_json(&self) -> Json {
        match self {
            Self::Hug => json!("hug"),
            Self::Fill => json!("fill"),
            Self::Is(value) => value.to_json(),
        }
    }
}

/// The space between children: between rows, and between columns.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Gap {
    /// Between one row and the next.
    pub row: Bind<Real>,
    /// Between one column and the next.
    pub column: Bind<Real>,
}

impl Gap {
    pub(crate) fn from_json(json: &Json) -> Result<Self, Expected> {
        match json.as_array().map(Vec::as_slice) {
            Some([row, column]) => Ok(Self {
                row: Bind::length(row).map_err(|error| error.item(0))?,
                column: Bind::length(column).map_err(|error| error.item(1))?,
            }),
            None => {
                let both = Bind::length(json)?;
                Ok(Self {
                    row: both.clone(),
                    column: both,
                })
            }
            Some(_) => Err(Expected::new("a number, or [rows, columns]", json)),
        }
    }

    pub(crate) fn to_json(&self) -> Json {
        if self.row == self.column {
            self.row.to_json()
        } else {
            Json::Array(vec![self.row.to_json(), self.column.to_json()])
        }
    }
}

/// Four lengths, one for each side.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Edges {
    /// The top.
    pub top: Bind<Real>,
    /// The right.
    pub right: Bind<Real>,
    /// The bottom.
    pub bottom: Bind<Real>,
    /// The left.
    pub left: Bind<Real>,
}

impl Edges {
    /// The same on every side.
    #[must_use]
    pub fn all(value: Bind<Real>) -> Self {
        Self {
            top: value.clone(),
            right: value.clone(),
            bottom: value.clone(),
            left: value,
        }
    }

    pub(crate) fn from_json(json: &Json) -> Result<Self, Expected> {
        const WANTED: &str = "1, 2 or 4 numbers, as in CSS";
        let Some(items) = json.as_array() else {
            return Bind::length(json)
                .map(Self::all)
                .map_err(|_| Expected::new(WANTED, json));
        };
        let sides = items
            .iter()
            .enumerate()
            .map(|(index, item)| Bind::length(item).map_err(|error| error.item(index)))
            .collect::<Result<Vec<_>, _>>()?;
        match sides.as_slice() {
            [all] => Ok(Self::all(all.clone())),
            [y, x] => Ok(Self {
                top: y.clone(),
                right: x.clone(),
                bottom: y.clone(),
                left: x.clone(),
            }),
            [top, x, bottom] => Ok(Self {
                top: top.clone(),
                right: x.clone(),
                bottom: bottom.clone(),
                left: x.clone(),
            }),
            [top, right, bottom, left] => Ok(Self {
                top: top.clone(),
                right: right.clone(),
                bottom: bottom.clone(),
                left: left.clone(),
            }),
            _ => Err(Expected::new(WANTED, json)),
        }
    }

    pub(crate) fn to_json(&self) -> Json {
        if self.top == self.bottom && self.left == self.right {
            if self.top == self.left {
                return self.top.to_json();
            }
            return Json::Array(vec![self.top.to_json(), self.right.to_json()]);
        }
        Json::Array(
            [&self.top, &self.right, &self.bottom, &self.left]
                .map(Bind::<Real>::to_json)
                .into(),
        )
    }
}

/// Four corner radii.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Corners {
    /// Top left.
    pub top_left: Bind<Real>,
    /// Top right.
    pub top_right: Bind<Real>,
    /// Bottom right.
    pub bottom_right: Bind<Real>,
    /// Bottom left.
    pub bottom_left: Bind<Real>,
}

impl Corners {
    /// The same at every corner.
    #[must_use]
    pub fn all(value: Bind<Real>) -> Self {
        Self {
            top_left: value.clone(),
            top_right: value.clone(),
            bottom_right: value.clone(),
            bottom_left: value,
        }
    }

    /// The radius, when every corner has the same one.
    #[must_use]
    pub fn uniform(&self) -> Option<&Bind<Real>> {
        let same = self.top_left == self.top_right
            && self.top_left == self.bottom_right
            && self.top_left == self.bottom_left;
        same.then_some(&self.top_left)
    }

    pub(crate) fn from_json(json: &Json) -> Result<Self, Expected> {
        const WANTED: &str = "a number, or 4 numbers starting at the top left";
        match json.as_array().map(Vec::as_slice) {
            None => Bind::length(json)
                .map(Self::all)
                .map_err(|_| Expected::new(WANTED, json)),
            Some([a, b, c, d]) => Ok(Self {
                top_left: Bind::length(a).map_err(|error| error.item(0))?,
                top_right: Bind::length(b).map_err(|error| error.item(1))?,
                bottom_right: Bind::length(c).map_err(|error| error.item(2))?,
                bottom_left: Bind::length(d).map_err(|error| error.item(3))?,
            }),
            Some(_) => Err(Expected::new(WANTED, json)),
        }
    }

    pub(crate) fn to_json(&self) -> Json {
        self.uniform().map_or_else(
            || {
                Json::Array(
                    [
                        &self.top_left,
                        &self.top_right,
                        &self.bottom_right,
                        &self.bottom_left,
                    ]
                    .map(Bind::<Real>::to_json)
                    .into(),
                )
            },
            Bind::<Real>::to_json,
        )
    }
}

/// The width of one grid column.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Track {
    /// A share of the room left, such as `1fr`.
    Share(Real),
    /// This wide.
    Is(Bind<Real>),
    /// As wide as its widest child.
    Hug,
}

/// A grid's columns.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Tracks {
    /// This many, all the same width.
    Count(u16),
    /// One for each entry.
    List(Vec<Track>),
}

impl Tracks {
    const MOST: usize = 200;

    pub(crate) fn from_json(json: &Json) -> Result<Self, Expected> {
        const WANTED: &str = "a number of columns, or a list such as [\"1fr\",200]";
        if let Some(count) = json.as_u64() {
            return u16::try_from(count)
                .ok()
                .filter(|count| (1..=Self::MOST).contains(&usize::from(*count)))
                .map(Self::Count)
                .ok_or_else(|| Expected::new(WANTED, json));
        }
        let tracks = list(json, WANTED, |json| match json.as_str() {
            Some("hug" | "auto") => Ok(Track::Hug),
            Some("fill") => Ok(Track::Share(Real::ONE)),
            Some(word) if word.ends_with("fr") => word
                .trim_end_matches("fr")
                .parse()
                .ok()
                .and_then(Real::new)
                .filter(|share| share.get() > 0.0)
                .map(Track::Share)
                .ok_or_else(|| Expected::new("a share such as \"1fr\"", json)),
            _ => Bind::length(json)
                .map(Track::Is)
                .map_err(|_| Expected::new("a number, \"1fr\" or \"hug\"", json)),
        })?;
        if (1..=Self::MOST).contains(&tracks.len()) {
            Ok(Self::List(tracks))
        } else {
            Err(Expected::new(WANTED, json))
        }
    }

    pub(crate) fn to_json(&self) -> Json {
        match self {
            Self::Count(count) => json!(count),
            Self::List(tracks) => tracks
                .iter()
                .map(|track| match track {
                    Track::Share(share) => json!(format!("{share}fr")),
                    Track::Is(width) => width.to_json(),
                    Track::Hug => json!("hug"),
                })
                .collect(),
        }
    }
}

/// Which value each axis has, such as `mode` = `dark` or `size` = `large`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Theme(pub BTreeMap<Name, Name>);

impl Theme {
    pub(crate) fn from_json(json: &Json) -> Result<Self, Expected> {
        const WANTED: &str = "an object such as {\"mode\":\"dark\"}";
        object(json, WANTED)?
            .iter()
            .map(|(axis, value)| match value.as_str() {
                Some(value) if !value.is_empty() => Ok((axis.as_str().into(), value.into())),
                _ => Err(Expected::new("a word", value).at(axis)),
            })
            .collect::<Result<_, _>>()
            .map(Self)
    }

    pub(crate) fn to_json(&self) -> Json {
        self.0
            .iter()
            .map(|(axis, value)| (axis.to_string(), Json::String(value.to_string())))
            .collect()
    }

    /// Whether everything `self` asks for is so in `now`.
    #[must_use]
    pub fn holds_in(&self, now: &Self) -> bool {
        self.0
            .iter()
            .all(|(axis, value)| now.0.get(axis) == Some(value))
    }

    /// `self`, with the axes `inner` sets changed.
    #[must_use]
    pub fn with(&self, inner: &Self) -> Self {
        let mut all = self.0.clone();
        all.extend(
            inner
                .0
                .iter()
                .map(|(axis, value)| (axis.clone(), value.clone())),
        );
        Self(all)
    }
}

/// The axes a set of variants differs in, each with its values. The first
/// value of an axis is its default.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct VariantAxes(pub Vec<(Name, Vec<Name>)>);

impl VariantAxes {
    pub(crate) fn from_json(json: &Json) -> Result<Self, Expected> {
        const WANTED: &str = "an object such as {\"tone\":[\"primary\",\"danger\"]}";
        object(json, WANTED)?
            .iter()
            .map(|(axis, values)| {
                let values = list(values, "a list of words", |json| {
                    text(json, "a word").map(Name::from)
                })
                .map_err(|error| error.at(axis))?;
                if values.is_empty() {
                    return Err(Expected::missing("at least one word").at(axis));
                }
                Ok((axis.as_str().into(), values))
            })
            .collect::<Result<_, _>>()
            .map(Self)
    }

    pub(crate) fn to_json(&self) -> Json {
        self.0
            .iter()
            .map(|(axis, values)| {
                (
                    axis.to_string(),
                    Json::Array(
                        values
                            .iter()
                            .map(|value| Json::String(value.to_string()))
                            .collect(),
                    ),
                )
            })
            .collect()
    }
}

/// A part of a component that each use can set by name.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct PropDef {
    /// The part, from the component inwards.
    pub layer: Path,
    /// The key of it that changes.
    pub key: Key,
}

/// The named parts of a component, in the order the panel shows them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct PropDefs(pub Vec<(Name, PropDef)>);

impl PropDefs {
    pub(crate) fn from_json(json: &Json) -> Result<Self, Expected> {
        const WANTED: &str =
            "an object such as {\"label\":{\"layer\":\"t1tle567\",\"key\":\"text\"}}";
        object(json, WANTED)?
            .iter()
            .map(|(name, def)| {
                let read = || {
                    let map = object(def, "an object with `layer` and `key`")?;
                    let layer = map
                        .get("layer")
                        .ok_or_else(|| Expected::missing("`layer`"))?;
                    let key = map.get("key").ok_or_else(|| Expected::missing("`key`"))?;
                    Ok(PropDef {
                        layer: text(layer, "a layer's ID")?.parse().map_err(|_| {
                            Expected::new("a layer's ID or path", layer).at("layer")
                        })?,
                        key: text(key, "a key")?
                            .parse()
                            .map_err(|()| Expected::new("a key a layer can have", key).at("key"))?,
                    })
                };
                read()
                    .map(|def| (Name::from(name.as_str()), def))
                    .map_err(|error: Expected| error.at(name))
            })
            .collect::<Result<_, _>>()
            .map(Self)
    }

    pub(crate) fn to_json(&self) -> Json {
        self.0
            .iter()
            .map(|(name, def)| {
                (
                    name.to_string(),
                    json!({"layer": def.layer.to_string(), "key": def.key.name()}),
                )
            })
            .collect()
    }

    /// The part a name stands for.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&PropDef> {
        self.0
            .iter()
            .find(|(known, _)| &**known == name)
            .map(|(_, def)| def)
    }
}

/// What a use changes inside its component, by the path of each part.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Overrides(pub BTreeMap<Path, Props>);

impl Overrides {
    pub(crate) fn from_json(json: &Json) -> Result<Self, Expected> {
        const WANTED: &str = "an object such as {\"sh4pe123\":{\"fill\":\"#C8452F\"}}";
        object(json, WANTED)?
            .iter()
            .map(|(path, props)| {
                let read = || {
                    let path: Path = path.parse().map_err(|_| {
                        Expected::new("a part's ID or path", &Json::String(path.clone()))
                    })?;
                    Ok((path, Props::from_json(object(props, "an object of keys")?)?))
                };
                read().map_err(|error: Expected| error.at(path))
            })
            .collect::<Result<_, _>>()
            .map(Self)
    }

    /// Reads what this version knows, and gives the rest back as it came: keys
    /// from a later version, and values that don't fit. `odd` is told about
    /// those that don't fit.
    ///
    /// # Errors
    ///
    /// Says so when it isn't an object at all.
    pub(crate) fn read_known(
        json: &Json,
        odd: &mut dyn FnMut(Expected),
    ) -> Result<(Self, JsonMap), Expected> {
        let (mut all, mut rest) = (Self::default(), JsonMap::new());
        for (name, keys) in object(
            json,
            "an object such as {\"sh4pe123\":{\"fill\":\"#C8452F\"}}",
        )? {
            let part = name
                .parse::<Path>()
                .map_err(|_| Expected::new("a part's ID or path", &Json::String(name.clone())));
            let read = part.and_then(|part| Ok((part, object(keys, "an object of keys")?)));
            let (part, keys) = match read {
                Ok(read) => read,
                Err(error) => {
                    odd(error.at(name));
                    rest.insert(name.clone(), keys.clone());
                    continue;
                }
            };
            let (mut props, mut others) = (Props::default(), JsonMap::new());
            for (own, value) in keys {
                match own.parse::<Key>().map(|key| (key, key.read(value))) {
                    Ok((key, Ok(value))) => props.set(key, value),
                    Ok((_, Err(error))) => {
                        odd(error.at(name));
                        others.insert(own.clone(), value.clone());
                    }
                    Err(()) => {
                        others.insert(own.clone(), value.clone());
                    }
                }
            }
            if others.is_empty() || props != Props::default() {
                all.0.insert(part, props);
            }
            if !others.is_empty() {
                rest.insert(name.clone(), Json::Object(others));
            }
        }
        Ok((all, rest))
    }

    pub(crate) fn to_json(&self) -> Json {
        self.0
            .iter()
            .map(|(path, props)| (path.to_string(), Json::Object(props.to_json())))
            .collect()
    }

    /// Adds what others change, which wins.
    pub(crate) fn extend(&mut self, others: Self) {
        for (path, props) in others.0 {
            self.0.entry(path).or_default().extend(&props);
        }
    }

    /// Every layer the overrides reach, for finding ones that have gone.
    pub fn parts(&self) -> impl Iterator<Item = (Id, &Path)> {
        self.0.keys().map(|path| (path.last(), path))
    }
}

#[cfg(test)]
#[path = "value_tests.rs"]
mod tests;
