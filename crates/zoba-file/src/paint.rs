//
//  Zoba
//  paint.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! How layers are painted: fills, borders and effects.

use std::{collections::BTreeMap, sync::Arc};

use serde_json::{Value as Json, json};

use crate::{
    AssetId, Bind, Color, Edges, Expected, JsonMap, Name, Real,
    json::{field, list, object, only, text},
    value::{variable, words},
};

words! {
    /// How a layer or paint mixes with what is under it.
    Blend {
        /// Covers it.
        Normal = "normal",
        /// The darker of the two.
        Darken = "darken",
        /// Darkens, like ink on ink.
        Multiply = "multiply",
        /// Adds the darkness of both.
        LinearBurn = "linear-burn" | "linearBurn",
        /// Darkens and saturates.
        ColorBurn = "color-burn" | "colorBurn",
        /// The lighter of the two.
        Lighten = "lighten" | "light",
        /// Lightens, like two projectors.
        Screen = "screen",
        /// Adds the light of both.
        LinearDodge = "linear-dodge" | "linearDodge" | "plus-lighter",
        /// Lightens and saturates.
        ColorDodge = "color-dodge" | "colorDodge",
        /// Multiplies the darks and screens the lights.
        Overlay = "overlay",
        /// A gentler overlay.
        SoftLight = "soft-light" | "softLight",
        /// Overlay, decided by the layer on top.
        HardLight = "hard-light" | "hardLight",
        /// The distance between the two.
        Difference = "difference",
        /// A gentler difference.
        Exclusion = "exclusion",
        /// Its hue, with the colour below's strength and lightness.
        Hue = "hue",
        /// Its strength of colour, with the hue and lightness below.
        Saturation = "saturation",
        /// Its hue and strength, with the lightness below.
        Color = "color",
        /// Its lightness, with the hue and strength below.
        Luminosity = "luminosity",
    }
}

words! {
    /// How a picture fills its layer.
    Fit {
        /// Fills it, cutting off what doesn't fit.
        Cover = "cover" | "fill",
        /// Shows all of it.
        Contain = "contain" | "fit",
        /// Fills it by changing shape.
        Stretch = "stretch",
        /// Repeats at its own size.
        Tile = "tile" | "repeat",
    }
}

words! {
    /// Which side of the edge a border sits on.
    StrokeAlign {
        /// Within the shape.
        Inside = "inside" | "inner",
        /// Half in, half out.
        Center = "center",
        /// Around the shape.
        Outside = "outside" | "outer",
    }
}

words! {
    /// How an open line ends.
    Cap {
        /// Flat, at the point.
        Butt = "butt" | "none",
        /// Round, past the point.
        Round = "round",
        /// Flat, past the point.
        Square = "square",
    }
}

words! {
    /// How a line turns a corner.
    Join {
        /// To a point.
        Miter = "miter",
        /// Rounded.
        Round = "round",
        /// Cut off.
        Bevel = "bevel",
    }
}

/// A point in a layer's box, where 0 to 1 spans each side.
pub type Point = [Real; 2];

/// A colour at a place along a gradient.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Stop {
    /// The colour.
    pub color: Bind<Color>,
    /// How far along it is, from 0 to 1.
    pub at: Bind<Real>,
}

/// One point of a mesh gradient.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct MeshPoint {
    /// Where it is.
    pub at: Point,
    /// The bend towards the left, right, top and bottom neighbours, measured
    /// from the point. Without one, Zoba works out a smooth bend.
    pub handles: [Option<Point>; 4],
}

/// A value given to a script or shader.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Input {
    /// A number.
    Number(Real),
    /// On or off.
    Toggle(bool),
    /// Words, a colour, a choice or an asset, as the script declares it.
    Text(Arc<str>),
    /// Several numbers.
    Numbers(Vec<Real>),
    /// Follows a variable.
    Var(Name),
}

/// The inputs of a script or shader, by name.
pub type Inputs = BTreeMap<Name, Input>;

/// Whether what a script or shader is given is an amount such as `$1,840`
/// rather than a variable. A variable with a name like that is written
/// `{"var": "1,840"}` there.
#[must_use]
pub fn is_amount(text: &str) -> bool {
    let rest = text.strip_prefix('$').unwrap_or_default();
    rest.starts_with(|first: char| first.is_ascii_digit() || first == ' ')
}

pub(crate) fn inputs_from_json(json: &Json) -> Result<Inputs, Expected> {
    object(json, "an object of inputs, such as {\"size\":4}")?
        .iter()
        .map(|(name, json)| {
            let input = match json {
                Json::Number(_) => json.as_f64().and_then(Real::fraction).map(Input::Number),
                Json::Bool(on) => Some(Input::Toggle(*on)),
                Json::String(text) if is_amount(text) => Some(Input::Text(text.as_str().into())),
                Json::String(text) => Some(
                    variable(json).map_or_else(|| Input::Text(text.as_str().into()), Input::Var),
                ),
                Json::Array(items) => items
                    .iter()
                    .map(|item| item.as_f64().and_then(Real::fraction))
                    .collect::<Option<_>>()
                    .map(Input::Numbers),
                Json::Object(map) if map.len() == 1 => {
                    let word = |key: &str| map.get(key).and_then(Json::as_str);
                    let own = word("text").map(|text| Input::Text(text.into()));
                    let followed = word("var").map(|name| name.trim_start_matches('$'));
                    let followed = followed.filter(|name| !name.is_empty());
                    own.or_else(|| Some(Input::Var(followed?.into())))
                }
                Json::Object(_) | Json::Null => None,
            };
            input
                .map(|input| (name.as_str().into(), input))
                .ok_or_else(|| {
                    Expected::new(
                        "a number, a word, true or false, or a list of numbers",
                        json,
                    )
                    .at(name)
                })
        })
        .collect()
}

pub(crate) fn inputs_to_json(inputs: &Inputs) -> Json {
    inputs
        .iter()
        .map(|(name, input)| {
            let json = match input {
                Input::Number(value) => value.to_json(),
                Input::Toggle(on) => json!(on),
                // Only what looks like the other needs wrapping.
                Input::Text(text)
                    if text.len() > 1 && text.starts_with('$') && !is_amount(text) =>
                {
                    json!({"text": **text})
                }
                Input::Text(text) => json!(**text),
                Input::Numbers(values) => values.iter().map(|value| value.to_json()).collect(),
                Input::Var(name) => {
                    let short = format!("${name}");
                    if is_amount(&short) {
                        json!({"var": **name})
                    } else {
                        json!(short)
                    }
                }
            };
            (name.to_string(), json)
        })
        .collect()
}

/// What a paint looks like.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum PaintKind {
    /// One colour.
    Solid(Bind<Color>),
    /// Colours along a line.
    Linear {
        /// Where the first stop is.
        from: Point,
        /// Where the last stop is.
        to: Point,
        /// Whether it is worked out on a square, which is then stretched over
        /// the layer. Otherwise the bands are square to the line, whatever the layer's shape.
        stretch: bool,
        /// The colours.
        stops: Vec<Stop>,
    },
    /// Colours outwards from a point.
    Radial {
        /// The middle.
        at: Point,
        /// The width and height of the last ring.
        size: Point,
        /// Degrees the rings are turned.
        angle: Real,
        /// Whether it is worked out on a square, which is then stretched over
        /// the layer. Otherwise the rings keep their own shape when turned, whatever the layer's shape.
        stretch: bool,
        /// The colours.
        stops: Vec<Stop>,
    },
    /// Colours around a point.
    Angular {
        /// The middle.
        at: Point,
        /// The width and height of the ring they go round. Without one it is
        /// a circle, whatever the shape of the layer.
        size: Option<Point>,
        /// Degrees clockwise from the top where the first stop is.
        angle: Real,
        /// Whether it is worked out on a square, which is then stretched over
        /// the layer. Otherwise it turns evenly, whatever the layer's shape.
        stretch: bool,
        /// The colours.
        stops: Vec<Stop>,
    },
    /// A grid of colours that flow into each other.
    Mesh {
        /// Points across.
        columns: u8,
        /// Points down.
        rows: u8,
        /// One for each point, row by row.
        colors: Vec<Bind<Color>>,
        /// Where the points are. Empty means evenly spread.
        points: Vec<MeshPoint>,
    },
    /// A picture kept in the file.
    Image {
        /// The picture.
        asset: AssetId,
        /// How it fills the layer.
        fit: Fit,
        /// The part of it to use: left, top, right and bottom, from 0 to 1.
        crop: [Real; 4],
    },
    /// Drawn by a shader.
    Shader {
        /// The shader's source.
        asset: AssetId,
        /// What it is given.
        inputs: Inputs,
    },
}

/// One coat of paint.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Paint {
    /// What it looks like.
    pub kind: PaintKind,
    /// How solid it is, from 0 to 1.
    pub opacity: Bind<Real>,
    /// How it mixes with the paints under it.
    pub blend: Blend,
    /// Whether it is left out.
    pub hidden: Bind<bool>,
}

impl From<PaintKind> for Paint {
    fn from(kind: PaintKind) -> Self {
        Self {
            kind,
            opacity: Real::ONE.into(),
            blend: Blend::Normal,
            hidden: false.into(),
        }
    }
}

impl From<Color> for Paint {
    fn from(color: Color) -> Self {
        PaintKind::Solid(color.into()).into()
    }
}

/// Coats of paint, with the last one on top.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Paints(pub Arc<[Paint]>);

impl From<Paint> for Paints {
    fn from(paint: Paint) -> Self {
        Self(Arc::from([paint]))
    }
}

fn point(json: &Json) -> Result<Point, Expected> {
    const WANTED: &str = "two numbers from 0 to 1, such as [0.5,0.5]";
    let numbers = list(json, WANTED, |json| {
        json.as_f64()
            .and_then(Real::fraction)
            .ok_or_else(|| Expected::new("a number", json))
    })?;
    numbers.try_into().map_err(|_| Expected::new(WANTED, json))
}

fn point_json(point: &Point) -> Json {
    point.iter().map(|value| value.to_json()).collect()
}

fn yes_or_no(json: &Json) -> Result<bool, Expected> {
    json.as_bool()
        .ok_or_else(|| Expected::new("true or false", json))
}

fn plain(json: &Json) -> Result<Real, Expected> {
    json.as_f64()
        .and_then(Real::new)
        .ok_or_else(|| Expected::new("a number", json))
}

fn stops(map: &JsonMap) -> Result<Vec<Stop>, Expected> {
    const WANTED: &str = "a list such as [[\"#2F9E80\",0],[\"#17231F\",1]]";
    let json = map
        .get("stops")
        .ok_or_else(|| Expected::missing(WANTED).at("stops"))?;
    let read = |json: &Json| match json.as_array().map(Vec::as_slice) {
        Some([color, at]) => Ok(Stop {
            color: Bind::color(color).map_err(|error| error.item(0))?,
            at: Bind::fraction(at).map_err(|error| error.item(1))?,
        }),
        _ => Err(Expected::new(
            "a colour and a place from 0 to 1, such as [\"#2F9E80\",0]",
            json,
        )),
    };
    let stops = list(json, WANTED, read).map_err(|error| error.at("stops"))?;
    if stops.is_empty() {
        return Err(Expected::new(WANTED, json).at("stops"));
    }
    Ok(stops)
}

fn stops_json(stops: &[Stop]) -> Json {
    stops
        .iter()
        .map(|stop| json!([stop.color.to_json(), stop.at.to_json()]))
        .collect()
}

const CORNER: Point = [Real::ZERO; 2];

fn middle() -> Point {
    [0.5, 0.5].map(|half| Real::fraction(half).unwrap_or(Real::ZERO))
}

impl PaintKind {
    const PAINTS: &str = "solid, linear, radial, angular, mesh, image or shader";
    /// The most points a mesh may have each way.
    const MESH: std::ops::RangeInclusive<u64> = 2..=16;

    fn from_map(map: &JsonMap, whole: &Json) -> Result<Self, Expected> {
        let word = map
            .get("paint")
            .ok_or_else(|| Expected::new(format!("`paint`: {}", Self::PAINTS), whole))?;
        match text(word, Self::PAINTS).map_err(|error| error.at("paint"))? {
            "solid" => {
                only(map, &["paint", "color", "opacity", "blend", "hidden"])?;
                field(map, "color", Bind::color)?
                    .map(Self::Solid)
                    .ok_or_else(|| Expected::missing("a colour").at("color"))
            }
            "linear" => {
                only(
                    map,
                    &[
                        "paint", "from", "to", "stretch", "stops", "opacity", "blend", "hidden",
                    ],
                )?;
                Ok(Self::Linear {
                    from: field(map, "from", point)?.unwrap_or(CORNER),
                    to: field(map, "to", point)?.unwrap_or([Real::ZERO, Real::ONE]),
                    stretch: field(map, "stretch", yes_or_no)?.unwrap_or(false),
                    stops: stops(map)?,
                })
            }
            "radial" => {
                only(
                    map,
                    &[
                        "paint", "at", "size", "angle", "stretch", "stops", "opacity", "blend",
                        "hidden",
                    ],
                )?;
                Ok(Self::Radial {
                    at: field(map, "at", point)?.unwrap_or_else(middle),
                    size: field(map, "size", point)?.unwrap_or([Real::ONE; 2]),
                    angle: field(map, "angle", plain)?.unwrap_or(Real::ZERO),
                    stretch: field(map, "stretch", yes_or_no)?.unwrap_or(false),
                    stops: stops(map)?,
                })
            }
            "angular" => {
                only(
                    map,
                    &[
                        "paint", "at", "size", "angle", "stretch", "stops", "opacity", "blend",
                        "hidden",
                    ],
                )?;
                Ok(Self::Angular {
                    at: field(map, "at", point)?.unwrap_or_else(middle),
                    size: field(map, "size", point)?,
                    angle: field(map, "angle", plain)?.unwrap_or(Real::ZERO),
                    stretch: field(map, "stretch", yes_or_no)?.unwrap_or(false),
                    stops: stops(map)?,
                })
            }
            "mesh" => Self::mesh(map),
            "image" => {
                only(
                    map,
                    &[
                        "paint", "asset", "fit", "crop", "opacity", "blend", "hidden",
                    ],
                )?;
                Ok(Self::Image {
                    asset: field(map, "asset", asset)?
                        .ok_or_else(|| Expected::missing("a picture's asset ID").at("asset"))?,
                    fit: field(map, "fit", Fit::from_json)?.unwrap_or(Fit::Cover),
                    crop: field(map, "crop", crop)?.unwrap_or(NO_CROP),
                })
            }
            "shader" => {
                only(
                    map,
                    &["paint", "asset", "inputs", "opacity", "blend", "hidden"],
                )?;
                Ok(Self::Shader {
                    asset: field(map, "asset", asset)?
                        .ok_or_else(|| Expected::missing("a shader's asset ID").at("asset"))?,
                    inputs: field(map, "inputs", inputs_from_json)?.unwrap_or_default(),
                })
            }
            _ => Err(Expected::new(Self::PAINTS, word).at("paint")),
        }
    }

    fn mesh(map: &JsonMap) -> Result<Self, Expected> {
        only(
            map,
            &[
                "paint", "columns", "rows", "colors", "points", "opacity", "blend", "hidden",
            ],
        )?;
        let count = |json: &Json| {
            json.as_u64()
                .filter(|count| Self::MESH.contains(count))
                .and_then(|count| u8::try_from(count).ok())
                .ok_or_else(|| Expected::new("a whole number from 2 to 16", json))
        };
        let columns = field(map, "columns", count)?.unwrap_or(2);
        let rows = field(map, "rows", count)?.unwrap_or(2);
        let needed = usize::from(columns) * usize::from(rows);
        let colors = field(map, "colors", |json| {
            list(json, "a list of colours", Bind::color)
        })?
        .unwrap_or_default();
        if colors.len() != needed {
            return Err(Expected::new(
                format!("{needed} colours, one for each point"),
                &json!(colors.len()),
            )
            .at("colors"));
        }
        let points = field(map, "points", |json| {
            list(json, "a list of points", mesh_point)
        })?
        .unwrap_or_default();
        if !points.is_empty() && points.len() != needed {
            return Err(
                Expected::new(format!("{needed} points"), &json!(points.len())).at("points"),
            );
        }
        Ok(Self::Mesh {
            columns,
            rows,
            colors,
            points,
        })
    }

    fn to_map(&self) -> JsonMap {
        let json = match self {
            Self::Solid(color) => json!({"paint": "solid", "color": color.to_json()}),
            Self::Linear {
                from,
                to,
                stretch,
                stops,
            } => {
                let mut map =
                    json!({"paint": "linear", "from": point_json(from), "to": point_json(to)});
                if *stretch {
                    map["stretch"] = json!(true);
                }
                map["stops"] = stops_json(stops);
                map
            }
            Self::Radial {
                at,
                size,
                angle,
                stretch,
                stops,
            } => {
                let mut map =
                    json!({"paint": "radial", "at": point_json(at), "size": point_json(size)});
                if *angle != Real::ZERO {
                    map["angle"] = angle.to_json();
                }
                if *stretch {
                    map["stretch"] = json!(true);
                }
                map["stops"] = stops_json(stops);
                map
            }
            Self::Angular {
                at,
                size,
                angle,
                stretch,
                stops,
            } => {
                let mut map = json!({"paint": "angular", "at": point_json(at)});
                if let Some(size) = size {
                    map["size"] = point_json(size);
                }
                map["angle"] = angle.to_json();
                if *stretch {
                    map["stretch"] = json!(true);
                }
                map["stops"] = stops_json(stops);
                map
            }
            Self::Mesh {
                columns,
                rows,
                colors,
                points,
            } => {
                let colors: Json = colors.iter().map(Bind::<Color>::to_json).collect();
                let mut map =
                    json!({"paint": "mesh", "columns": columns, "rows": rows, "colors": colors});
                if !points.is_empty() {
                    map["points"] = points.iter().map(mesh_point_json).collect();
                }
                map
            }
            Self::Image { asset, fit, crop } => {
                let mut map = json!({"paint": "image", "asset": asset.as_str()});
                if *fit != Fit::Cover {
                    map["fit"] = fit.to_json();
                }
                if *crop != NO_CROP {
                    map["crop"] = crop.iter().map(|side| side.to_json()).collect();
                }
                map
            }
            Self::Shader { asset, inputs } => {
                let mut map = json!({"paint": "shader", "asset": asset.as_str()});
                if !inputs.is_empty() {
                    map["inputs"] = inputs_to_json(inputs);
                }
                map
            }
        };
        match json {
            Json::Object(map) => map,
            _ => JsonMap::new(),
        }
    }
}

const NO_CROP: [Real; 4] = [Real::ZERO, Real::ZERO, Real::ONE, Real::ONE];

fn asset(json: &Json) -> Result<AssetId, Expected> {
    text(json, "an asset's ID")?
        .parse()
        .map_err(|_| Expected::new("an asset's ID", json))
}

fn crop(json: &Json) -> Result<[Real; 4], Expected> {
    const WANTED: &str = "left, top, right and bottom from 0 to 1, such as [0,0,1,1]";
    let sides = list(json, WANTED, |json| {
        json.as_f64()
            .and_then(Real::fraction)
            .ok_or_else(|| Expected::new("a number", json))
    })?;
    let sides: [Real; 4] = sides.try_into().map_err(|_| Expected::new(WANTED, json))?;
    if sides[0] < sides[2] && sides[1] < sides[3] {
        Ok(sides)
    } else {
        Err(Expected::new(WANTED, json))
    }
}

const HANDLES: [&str; 4] = ["left", "right", "top", "bottom"];

fn mesh_point(json: &Json) -> Result<MeshPoint, Expected> {
    let Some(map) = json.as_object() else {
        return Ok(MeshPoint {
            at: point(json)?,
            handles: [None; 4],
        });
    };
    only(map, &["at", "left", "right", "top", "bottom"])?;
    let mut handles = [None; 4];
    for (handle, side) in handles.iter_mut().zip(HANDLES) {
        *handle = field(map, side, point)?;
    }
    Ok(MeshPoint {
        at: field(map, "at", point)?.ok_or_else(|| Expected::missing("a point").at("at"))?,
        handles,
    })
}

fn mesh_point_json(mesh: &MeshPoint) -> Json {
    if mesh.handles.iter().all(Option::is_none) {
        return point_json(&mesh.at);
    }
    let mut map = JsonMap::new();
    map.insert("at".into(), point_json(&mesh.at));
    for (side, handle) in HANDLES.iter().zip(&mesh.handles) {
        if let Some(handle) = handle {
            map.insert((*side).into(), point_json(handle));
        }
    }
    Json::Object(map)
}

impl Paint {
    pub(crate) fn from_json(json: &Json) -> Result<Self, Expected> {
        let Some(map) = json.as_object() else {
            return Bind::color(json)
                .map(|color| PaintKind::Solid(color).into())
                .map_err(|_| {
                    Expected::new(
                        "a colour, \"$variable\" or a paint such as {\"paint\":\"linear\",...}",
                        json,
                    )
                });
        };
        Ok(Self {
            kind: PaintKind::from_map(map, json)?,
            opacity: field(map, "opacity", Bind::fraction)?.unwrap_or(Bind::Is(Real::ONE)),
            blend: field(map, "blend", Blend::from_json)?.unwrap_or(Blend::Normal),
            hidden: field(map, "hidden", Bind::toggle)?.unwrap_or(Bind::Is(false)),
        })
    }

    pub(crate) fn to_json(&self) -> Json {
        let is_plain = self.opacity == Bind::Is(Real::ONE)
            && self.blend == Blend::Normal
            && self.hidden == Bind::Is(false);
        if let (PaintKind::Solid(color), true) = (&self.kind, is_plain) {
            return color.to_json();
        }
        let mut map = self.kind.to_map();
        if self.opacity != Bind::Is(Real::ONE) {
            map.insert("opacity".into(), self.opacity.to_json());
        }
        if self.blend != Blend::Normal {
            map.insert("blend".into(), self.blend.to_json());
        }
        if self.hidden != Bind::Is(false) {
            map.insert("hidden".into(), self.hidden.to_json());
        }
        Json::Object(map)
    }
}

impl Paints {
    pub(crate) fn from_json(json: &Json) -> Result<Self, Expected> {
        if json.is_array() {
            list(json, "a list of paints", Paint::from_json).map(|paints| Self(paints.into()))
        } else {
            Paint::from_json(json).map(Self::from)
        }
    }

    pub(crate) fn to_json(&self) -> Json {
        match &*self.0 {
            [paint] => paint.to_json(),
            paints => paints.iter().map(Paint::to_json).collect(),
        }
    }
}

/// A border.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Stroke {
    /// Its colour, or anything else a fill can be.
    pub paint: Paints,
    /// How thick it is on each side. Only rectangles and frames can differ.
    pub width: Edges,
    /// Which side of the edge it is on.
    pub align: StrokeAlign,
    /// How open lines end.
    pub cap: Cap,
    /// How corners turn.
    pub join: Join,
    /// Lengths of dashes and gaps, in turn. Empty means a solid line.
    pub dash: Vec<Real>,
}

impl Stroke {
    /// A plain border inside the edge.
    #[must_use]
    pub fn new(paint: Paint, width: Real) -> Self {
        Self {
            paint: paint.into(),
            width: Edges::all(width.into()),
            align: StrokeAlign::Inside,
            cap: Cap::Butt,
            join: Join::Miter,
            dash: Vec::new(),
        }
    }

    pub(crate) fn from_json(json: &Json) -> Result<Self, Expected> {
        const WANTED: &str = "a border such as {\"paint\":\"#17231F\",\"width\":1}";
        let Some(map) = json.as_object() else {
            // A colour on its own is a border one pixel wide.
            return Paint::from_json(json)
                .map(|paint| Self::new(paint, Real::ONE))
                .map_err(|_| Expected::new(WANTED, json));
        };
        only(map, &["paint", "width", "align", "cap", "join", "dash"])?;
        let dash = field(map, "dash", |json| {
            list(json, "a list of lengths", |json| {
                plain(json)
                    .ok()
                    .filter(|length| length.get() >= 0.0)
                    .ok_or_else(|| Expected::new("a length", json))
            })
        })?;
        Ok(Self {
            paint: field(map, "paint", Paints::from_json)?
                .ok_or_else(|| Expected::new(WANTED, json))?,
            width: field(map, "width", Edges::from_json)?
                .unwrap_or_else(|| Edges::all(Real::ONE.into())),
            align: field(map, "align", StrokeAlign::from_json)?.unwrap_or(StrokeAlign::Inside),
            cap: field(map, "cap", Cap::from_json)?.unwrap_or(Cap::Butt),
            join: field(map, "join", Join::from_json)?.unwrap_or(Join::Miter),
            // All zeros would never advance along the line.
            dash: dash
                .filter(|dash| dash.iter().any(|length| length.get() > 0.0))
                .unwrap_or_default(),
        })
    }

    pub(crate) fn to_json(&self) -> Json {
        let mut map = JsonMap::new();
        map.insert("paint".into(), self.paint.to_json());
        map.insert("width".into(), self.width.to_json());
        if self.align != StrokeAlign::Inside {
            map.insert("align".into(), self.align.to_json());
        }
        if self.cap != Cap::Butt {
            map.insert("cap".into(), self.cap.to_json());
        }
        if self.join != Join::Miter {
            map.insert("join".into(), self.join.to_json());
        }
        if !self.dash.is_empty() {
            map.insert(
                "dash".into(),
                self.dash.iter().map(|length| length.to_json()).collect(),
            );
        }
        Json::Object(map)
    }

    pub(crate) fn list_from_json(json: &Json) -> Result<Arc<[Self]>, Expected> {
        if json.is_array() {
            list(json, "a list of borders", Self::from_json).map(Into::into)
        } else {
            Self::from_json(json).map(|stroke| Arc::from([stroke]))
        }
    }

    pub(crate) fn list_to_json(strokes: &[Self]) -> Json {
        match strokes {
            [stroke] => stroke.to_json(),
            strokes => strokes.iter().map(Self::to_json).collect(),
        }
    }
}

/// What an effect does.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum EffectKind {
    /// A shadow, outside or inside.
    Shadow {
        /// How far right it falls.
        x: Bind<Real>,
        /// How far down it falls.
        y: Bind<Real>,
        /// How soft it is, as in CSS.
        blur: Bind<Real>,
        /// How much bigger than the layer it is.
        spread: Bind<Real>,
        /// Its colour.
        color: Bind<Color>,
        /// Whether it falls inside the layer.
        inner: bool,
        /// How it mixes with what is under it.
        blend: Blend,
    },
    /// Blurs the layer.
    Blur {
        /// How much, as in CSS.
        radius: Bind<Real>,
    },
    /// Blurs what is behind the layer.
    BackdropBlur {
        /// How much, as in CSS.
        radius: Bind<Real>,
    },
    /// Glass that bends what is behind it.
    Glass {
        /// How far its edges bend the view.
        refraction: Bind<Real>,
        /// How wide the curved rim is.
        depth: Bind<Real>,
        /// How frosted it is.
        blur: Bind<Real>,
        /// The colour of the glass.
        tint: Bind<Color>,
    },
    /// Changes the finished layer with a shader.
    Shader {
        /// The shader's source.
        asset: AssetId,
        /// What it is given.
        inputs: Inputs,
    },
}

/// Something done to a whole layer after it is drawn.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Effect {
    /// What it does.
    pub kind: EffectKind,
    /// Whether it is left out.
    pub hidden: Bind<bool>,
}

impl From<EffectKind> for Effect {
    fn from(kind: EffectKind) -> Self {
        Self {
            kind,
            hidden: false.into(),
        }
    }
}

impl Effect {
    const EFFECTS: &str = "shadow, blur, backdrop-blur, glass or shader";

    pub(crate) fn from_json(json: &Json) -> Result<Self, Expected> {
        let map = object(
            json,
            "an effect such as {\"effect\":\"shadow\",\"y\":4,\"blur\":16,\"color\":\"#0000001F\"}",
        )?;
        let word = map
            .get("effect")
            .ok_or_else(|| Expected::new(format!("`effect`: {}", Self::EFFECTS), json))?;
        let length = |key: &str| Ok(field(map, key, Bind::length)?.unwrap_or(Bind::Is(Real::ZERO)));
        let kind = match text(word, Self::EFFECTS).map_err(|error| error.at("effect"))? {
            "shadow" => {
                only(
                    map,
                    &[
                        "effect", "x", "y", "blur", "spread", "color", "inner", "blend", "hidden",
                    ],
                )?;
                EffectKind::Shadow {
                    x: length("x")?,
                    y: length("y")?,
                    blur: length("blur")?,
                    spread: length("spread")?,
                    color: field(map, "color", Bind::color)?
                        .unwrap_or(Bind::Is(Color::BLACK.with_alpha(64))),
                    inner: field(map, "inner", |json| {
                        json.as_bool()
                            .ok_or_else(|| Expected::new("true or false", json))
                    })?
                    .unwrap_or(false),
                    blend: field(map, "blend", Blend::from_json)?.unwrap_or(Blend::Normal),
                }
            }
            "blur" => {
                only(map, &["effect", "radius", "hidden"])?;
                EffectKind::Blur {
                    radius: length("radius")?,
                }
            }
            "backdrop-blur" | "background-blur" | "background_blur" => {
                only(map, &["effect", "radius", "hidden"])?;
                EffectKind::BackdropBlur {
                    radius: length("radius")?,
                }
            }
            "glass" => {
                only(
                    map,
                    &["effect", "refraction", "depth", "blur", "tint", "hidden"],
                )?;
                EffectKind::Glass {
                    refraction: length("refraction")?,
                    depth: length("depth")?,
                    blur: length("blur")?,
                    tint: field(map, "tint", Bind::color)?.unwrap_or(Bind::Is(Color::CLEAR)),
                }
            }
            "shader" => {
                only(map, &["effect", "asset", "inputs", "hidden"])?;
                EffectKind::Shader {
                    asset: field(map, "asset", asset)?
                        .ok_or_else(|| Expected::missing("a shader's asset ID").at("asset"))?,
                    inputs: field(map, "inputs", inputs_from_json)?.unwrap_or_default(),
                }
            }
            _ => return Err(Expected::new(Self::EFFECTS, word).at("effect")),
        };
        Ok(Self {
            kind,
            hidden: field(map, "hidden", Bind::toggle)?.unwrap_or(Bind::Is(false)),
        })
    }

    pub(crate) fn to_json(&self) -> Json {
        let mut map = JsonMap::new();
        let mut put = |key: &str, json: Json| {
            map.insert(key.into(), json);
        };
        let zero = Bind::Is(Real::ZERO);
        match &self.kind {
            EffectKind::Shadow {
                x,
                y,
                blur,
                spread,
                color,
                inner,
                blend,
            } => {
                put("effect", json!("shadow"));
                for (key, value) in [("x", x), ("y", y), ("blur", blur), ("spread", spread)] {
                    if *value != zero {
                        put(key, value.to_json());
                    }
                }
                put("color", color.to_json());
                if *inner {
                    put("inner", json!(true));
                }
                if *blend != Blend::Normal {
                    put("blend", blend.to_json());
                }
            }
            EffectKind::Blur { radius } => {
                put("effect", json!("blur"));
                put("radius", radius.to_json());
            }
            EffectKind::BackdropBlur { radius } => {
                put("effect", json!("backdrop-blur"));
                put("radius", radius.to_json());
            }
            EffectKind::Glass {
                refraction,
                depth,
                blur,
                tint,
            } => {
                put("effect", json!("glass"));
                for (key, value) in [("refraction", refraction), ("depth", depth), ("blur", blur)] {
                    if *value != zero {
                        put(key, value.to_json());
                    }
                }
                if *tint != Bind::Is(Color::CLEAR) {
                    put("tint", tint.to_json());
                }
            }
            EffectKind::Shader { asset, inputs } => {
                put("effect", json!("shader"));
                put("asset", json!(asset.as_str()));
                if !inputs.is_empty() {
                    put("inputs", inputs_to_json(inputs));
                }
            }
        }
        if self.hidden != Bind::Is(false) {
            put("hidden", self.hidden.to_json());
        }
        Json::Object(map)
    }

    pub(crate) fn list_from_json(json: &Json) -> Result<Arc<[Self]>, Expected> {
        if json.is_array() {
            list(json, "a list of effects", Self::from_json).map(Into::into)
        } else {
            Self::from_json(json).map(|effect| Arc::from([effect]))
        }
    }
}

#[cfg(test)]
#[path = "paint_tests.rs"]
mod tests;
