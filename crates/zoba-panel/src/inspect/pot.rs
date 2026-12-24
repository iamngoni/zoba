//
//  Zoba
//  pot.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! A coat of paint with everything that is in it, for the box that opens
//! beside the panel: which kind it is, its colours, and what else there is to
//! say about it.

mod brew;

use std::{collections::HashMap, rc::Rc, sync::Arc};

use serde_json::Value as Json;
use zoba_doc::{Fill, FillKind};
use zoba_draw::{Net, Place};
use zoba_file::{
    Asset, AssetId, Bind, Blend, Color, Fit, Key, Layer, Name, Paint, PaintKind, Paints, Value,
};
use zoba_hand::{Hand, stops_mut, with_stop};

use self::brew::{HALF, angle_of, colors, line_at, places, poured, real, resized, stops, turned};
use super::{
    Cell, Change, Did, Links, Panel, Room, Section, Shows, Swatch,
    cells::{Number, options},
    chosen::One,
    coats::{Coats, painted, stem},
    given, kinds,
    way::Way,
};

/// The most points a mesh has each way.
const FINEST: usize = 16;

const FITS: &[(&str, &str)] = &[
    ("cover", "Fills it"),
    ("contain", "All of it shows"),
    ("stretch", "Stretched"),
    ("tile", "Repeats"),
];

/// A kind of paint.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sort {
    /// One colour.
    Solid,
    /// Colours along a line.
    Linear,
    /// Colours outwards from a point.
    Radial,
    /// Colours around a point.
    Angular,
    /// A grid of colours that flow into each other.
    Mesh,
    /// A picture.
    Image,
    /// Drawn by a shader.
    Shader,
}

impl Sort {
    /// All of them, in the order people see them.
    pub const ALL: [Self; 7] = [
        Self::Solid,
        Self::Linear,
        Self::Radial,
        Self::Angular,
        Self::Mesh,
        Self::Image,
        Self::Shader,
    ];

    /// The one with the file's word for it.
    pub(super) fn named(word: &str) -> Self {
        match word {
            "linear" => Self::Linear,
            "radial" => Self::Radial,
            "angular" => Self::Angular,
            "mesh" => Self::Mesh,
            "image" => Self::Image,
            "shader" => Self::Shader,
            _ => Self::Solid,
        }
    }

    const fn of(kind: &PaintKind) -> Self {
        match kind {
            PaintKind::Solid(_) => Self::Solid,
            PaintKind::Linear { .. } => Self::Linear,
            PaintKind::Radial { .. } => Self::Radial,
            PaintKind::Angular { .. } => Self::Angular,
            PaintKind::Mesh { .. } => Self::Mesh,
            PaintKind::Image { .. } => Self::Image,
            PaintKind::Shader { .. } => Self::Shader,
        }
    }

    /// The kind of paint that something in a file makes.
    #[must_use]
    pub fn made_of(asset: &Asset) -> Option<Self> {
        if asset.mime.starts_with("image/") {
            Some(Self::Image)
        } else if asset.mime.starts_with("x-shader/") {
            Some(Self::Shader)
        } else {
            None
        }
    }

    /// What it is called.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Solid => "Colour",
            Self::Linear => "Gradient",
            Self::Radial => "Ring gradient",
            Self::Angular => "Round gradient",
            Self::Mesh => "Mesh",
            Self::Image => "Picture",
            Self::Shader => "Shader",
        }
    }

    /// Whether its colours are along a line.
    #[must_use]
    pub const fn is_gradient(self) -> bool {
        matches!(self, Self::Linear | Self::Radial | Self::Angular)
    }

    /// Whether it is made of colours that somebody picks.
    #[must_use]
    pub const fn has_colors(self) -> bool {
        !matches!(self, Self::Image | Self::Shader)
    }
}

/// One of the colours in a paint.
#[derive(Clone, Debug, PartialEq)]
pub struct Shade {
    /// The colour, and how solid it is.
    pub color: Color,
    /// The variable it follows.
    pub follows: Option<Name>,
    /// How far along a gradient it is, and nothing down. For a point of a
    /// mesh, where in the box it is.
    pub at: Place,
}

/// A colour that somebody picks, and the cells that change it.
#[derive(Clone, Debug)]
pub struct Dab {
    /// What it is now, for the first of the layers.
    pub shade: Shade,
    /// Its cells: `paint.tint` takes a colour, and `paint.solid` says how
    /// solid it is.
    pub panel: Panel,
}

/// A coat of paint of the selected layers.
#[derive(Clone, Debug)]
pub struct Pot {
    coats: Coats,
    at: usize,
    /// How many coats there are.
    count: usize,
    /// The paint of the first layer, and what that comes to.
    paint: Paint,
    fill: Fill,
    sort: Sort,
}

fn read(paint: &Json) -> Option<Paint> {
    match Key::Fill.read(paint) {
        Ok(Value::Paints(paints)) => paints.0.first().cloned(),
        _ => None,
    }
}

fn written(paint: Paint) -> Json {
    Value::Paints(Paints::from(paint)).to_json()
}

/// The same cell under the name it has in the box for paint.
fn called(mut cell: Cell, id: &str) -> Cell {
    cell.id = format!("paint.{id}").into();
    cell
}

fn panel(title: &str, cells: Vec<Cell>) -> Panel {
    Panel {
        title: title.into(),
        mark: None,
        of: None,
        sections: vec![Section {
            id: "paint",
            title: "".into(),
            adds: Vec::new(),
            cells,
        }],
    }
}

impl Dab {
    /// For the colour that a cell is about.
    pub(super) fn new(shade: Shade, [tint, solid]: [Cell; 2]) -> Self {
        let title = Arc::clone(&tint.about);
        let cells = vec![called(tint, "tint"), called(solid, "solid")];
        Self {
            shade,
            panel: panel(&title, cells),
        }
    }
}

impl Pot {
    pub(super) fn new(coats: &Coats, at: usize, count: usize) -> Option<Self> {
        let chosen = &coats.chosen;
        let one = chosen.first();
        let item = coats.way.item(at);
        let own = chosen.at(one, &item)?;
        let sort = |one: &One| Some(Sort::of(&read(&chosen.at(one, &item)?)?.kind));
        Some(Self {
            paint: read(&own)?,
            fill: painted(chosen, one, &own).0.into_iter().next()?,
            // Layers with other kinds of paint have no coat in common.
            sort: chosen.agree(sort)??,
            coats: coats.clone(),
            at,
            count,
        })
    }

    /// Which kind it is.
    #[must_use]
    pub const fn sort(&self) -> Sort {
        self.sort
    }

    /// The coat, for changing it on the canvas. There is none for several
    /// layers.
    #[must_use]
    pub fn coat(&self) -> Option<zoba_hand::Coat> {
        self.coats.coat(self.at)
    }

    /// What it looks like by itself, as solid as it gets.
    #[must_use]
    pub fn fill(&self) -> Fill {
        Fill {
            opacity: 1.0,
            blend: Blend::Normal,
            ..self.fill.clone()
        }
    }

    /// The picture or shader it is made of.
    #[must_use]
    pub const fn asset(&self) -> Option<&AssetId> {
        match &self.paint.kind {
            PaintKind::Image { asset, .. } | PaintKind::Shader { asset, .. } => Some(asset),
            _ => None,
        }
    }

    /// Its points, when it is a mesh.
    #[must_use]
    pub fn net(&self) -> Option<Net> {
        match &self.paint.kind {
            PaintKind::Mesh {
                columns,
                rows,
                points,
                ..
            } => Some(Net::new(usize::from(*columns), usize::from(*rows), points)),
            _ => None,
        }
    }

    /// Its colours, in the order the file has them. For layers that differ,
    /// those of the first.
    #[must_use]
    pub fn shades(&self) -> Vec<Shade> {
        let own: Vec<&Bind<Color>> = match &self.paint.kind {
            PaintKind::Solid(color) => vec![color],
            PaintKind::Mesh { colors, .. } => colors.iter().collect(),
            kind => {
                let all = stops(kind).into_iter().flatten();
                all.map(|stop| &stop.color).collect()
            }
        };
        let along = || {
            let all = places(&self.fill.kind).into_iter();
            all.map(|along| (along, 0.0)).collect()
        };
        let places: Vec<Place> = self.net().map_or_else(along, |net| net.places().collect());
        let seen = colors(&self.fill.kind);
        let own = own.into_iter().zip(seen).enumerate();
        own.map(|(at, (own, color))| Shade {
            color: if self.sort == Sort::Solid {
                self.coats.seen(self.at).unwrap_or(color)
            } else {
                color
            },
            follows: own.variable().cloned(),
            at: places.get(at).copied().unwrap_or_default(),
        })
        .collect()
    }

    /// What it would look like as another kind. Empty for a picture or a
    /// shader, unless it is one.
    #[must_use]
    pub fn like(&self, sort: Sort) -> Swatch {
        if self.sort == sort {
            return Swatch(vec![self.fill()]);
        }
        let Some(kind) = turned(&self.paint.kind, &self.fill.kind, sort, 0) else {
            return Swatch::default();
        };
        let chosen = &self.coats.chosen;
        painted(chosen, chosen.first(), &written(kind.into()))
    }

    /// The change that paints each layer another way. `change` gets the paint
    /// of a layer and what that comes to.
    fn repaint(
        &self,
        change: impl Fn(&One, &PaintKind, &FillKind) -> Option<PaintKind>,
    ) -> Option<Change> {
        let chosen = &self.coats.chosen;
        self.coats.change(self.at, |one, own| {
            let paint = read(&own)?;
            let fill = painted(chosen, one, &own).0.into_iter().next()?;
            let kind = change(one, &paint.kind, &fill.kind)?;
            Some(written(Paint { kind, ..paint }))
        })
    }

    /// The same for something that only gradients have. Other paints stay as
    /// they are.
    fn restop(
        &self,
        change: impl Fn(&PaintKind, &FillKind) -> Option<PaintKind>,
    ) -> Option<Change> {
        self.repaint(|_, kind, fill| {
            if stops(kind).is_some() {
                change(kind, fill)
            } else {
                Some(kind.clone())
            }
        })
    }

    /// Makes another kind of paint of it, with the same colours. `stop` is the
    /// one that is left when there is only one. `None` for pictures and
    /// shaders, which have to be chosen.
    #[must_use]
    pub fn turn_into(&self, sort: Sort, stop: usize) -> Option<Change> {
        self.repaint(|_, kind, fill| turned(kind, fill, sort, stop))
    }

    fn pour_all(&self, asset: &AssetId, sort: Sort) -> Option<Change> {
        self.repaint(|_, kind, _| Some(poured(kind, asset, sort)))
    }

    /// Paints with a picture or shader that the design has.
    #[must_use]
    pub fn pour(&self, asset: &Asset) -> Option<Change> {
        self.pour_all(&asset.id, Sort::made_of(asset)?)
    }

    /// Paints with a picture or shader that is new to the design.
    #[must_use]
    pub fn bring(&self, asset: Asset) -> Option<Change> {
        let sort = Sort::made_of(&asset)?;
        let name = stem(asset.id.as_str());
        let what = format!("Painted with the {} {name}", sort.title().to_lowercase());
        let own = self.clone();
        Some(Change::edit(what, move |draft| {
            let id = draft.add_asset(asset.clone());
            let Some(Change::Keys { each, .. }) = own.pour_all(&id, sort) else {
                return Ok(());
            };
            each.iter()
                .try_for_each(|(path, keys)| draft.update(path, keys))
        }))
    }

    /// The pictures or shaders of the design, by their names.
    #[must_use]
    pub fn shelf(&self, sort: Sort) -> Vec<Arc<Asset>> {
        let all = self.coats.chosen.doc().assets();
        let own = all.filter(|asset| Sort::made_of(asset) == Some(sort));
        let mut own: Vec<Arc<Asset>> = own.cloned().collect();
        own.sort_by(|one, other| one.id.as_str().cmp(other.id.as_str()));
        own
    }

    /// Puts another colour into a gradient, which looks the same with it. Says
    /// which one that is.
    #[must_use]
    pub fn add_stop(&self, along: f64) -> Option<(Change, usize)> {
        let along = along.clamp(0.0, 1.0);
        let (_, at) = with_stop(&self.paint.kind, &self.fill.kind, along)?;
        let change = self.restop(|kind, fill| Some(with_stop(kind, fill, along)?.0))?;
        Some((change, at))
    }

    /// Takes a colour out of a gradient, which needs two at least.
    #[must_use]
    pub fn remove_stop(&self, stop: usize) -> Option<Change> {
        if stops(&self.paint.kind)?.len() < 3 {
            return None;
        }
        self.restop(|kind, _| {
            let mut kind = kind.clone();
            let all = stops_mut(&mut kind)?;
            if all.len() > 2 && stop < all.len() {
                all.remove(stop);
            }
            Some(kind)
        })
    }

    /// Lets a gradient go the other way round.
    #[must_use]
    pub fn reverse(&self) -> Option<Change> {
        stops(&self.paint.kind)?;
        self.restop(|kind, fill| {
            let mut kind = kind.clone();
            let all = stops_mut(&mut kind)?;
            for (stop, at) in all.iter_mut().zip(places(fill)) {
                stop.at = Bind::Is(real(1.0 - at));
            }
            all.reverse();
            Some(kind)
        })
    }

    /// One of its colours, with everything else there is to say about the
    /// paint. `None` when it has no such colour.
    #[must_use]
    pub fn dab(&self, stop: usize) -> Option<Dab> {
        Some(Dab {
            shade: self.shades().into_iter().nth(stop)?,
            panel: self.panel(stop),
        })
    }

    /// What there is to say about it, `stop` being the colour that is
    /// selected.
    #[must_use]
    pub fn panel(&self, stop: usize) -> Panel {
        let item = self.coats.way.item(self.at);
        let chosen = &self.coats.chosen;
        let mut cells = self.tint(&item, stop);
        if self.sort.is_gradient() {
            let way = item.named("stops").item(stop).item(1);
            let along = chosen.topic(way, "At", "place along the gradient");
            cells.push(called(along.number(Number::SHARE.usually(0.0)), "along"));
        }
        match self.sort {
            Sort::Linear => cells.push(self.angle()),
            Sort::Radial => {
                cells.extend(self.middle(&item));
                let size = item.named("size");
                let of = |at: usize, label: &'static str, about: &'static str| {
                    let topic = chosen.topic(size.item(at), label, about);
                    topic.number(Number {
                        most: f64::INFINITY,
                        ..Number::SHARE
                    })
                };
                cells.push(called(of(0, "W", "width of the last ring"), "w"));
                cells.push(called(of(1, "H", "height of the last ring"), "h"));
                cells.push(self.turn(&item, "Turned", "how far it is turned"));
            }
            Sort::Angular => {
                cells.push(self.turn(&item, "From", "where it starts"));
                cells.extend(self.middle(&item));
            }
            Sort::Mesh => cells.extend([self.grid(true), self.grid(false)]),
            Sort::Image => {
                let fit = chosen.topic(item.named("fit"), "", "way it is placed");
                cells.push(called(fit.pick("cover", options(FITS)), "fit"));
            }
            Sort::Shader => {
                let asset = |one: &One| {
                    let own = chosen.at(one, &item.named("asset"))?;
                    Some(own.as_str()?.to_owned())
                };
                if let Some(asset) = chosen.agree(asset).flatten() {
                    let own = given::cells(chosen, &asset, &item.named("inputs"), true);
                    cells.extend(own.into_iter().map(|cell| {
                        let start = format!("{}.", item.id());
                        let id = cell.id.strip_prefix(&*start).unwrap_or(&cell.id);
                        let id = id.to_owned();
                        called(cell, &id)
                    }));
                }
            }
            Sort::Solid => {}
        }
        let blend =
            kinds::blend(chosen.topic(item.named("blend"), "Blend", "mixing with what is below"));
        let mut blend = called(blend, "blend");
        if cells.len().is_multiple_of(2) || self.sort == Sort::Shader {
            blend.room = Room::Whole;
        }
        cells.push(blend);
        panel(self.sort.title(), cells)
    }

    /// The cells for one colour. A picture has only how solid it is.
    fn tint(&self, item: &Way, stop: usize) -> Vec<Cell> {
        let chosen = &self.coats.chosen;
        let way = match self.sort {
            Sort::Solid => {
                let [tint, solid] = self.coats.tint(self.at, self.count);
                return vec![called(tint, "tint"), called(solid, "solid")];
            }
            Sort::Image | Sort::Shader => {
                let [_, solid] = self.coats.tint(self.at, self.count);
                return vec![called(solid, "solid")];
            }
            Sort::Mesh => item.named("colors").item(stop),
            _ => item.named("stops").item(stop).item(0),
        };
        let topic = chosen.topic(way, "", "colour");
        let [tint, solid] = topic.tint(Color::BLACK);
        vec![called(tint, "tint"), called(solid, "solid")]
    }

    /// Where the middle of a gradient is.
    fn middle(&self, item: &Way) -> [Cell; 2] {
        let at = item.named("at");
        let of = |place: usize, label: &'static str, about: &'static str| {
            let topic = self.coats.chosen.topic(at.item(place), label, about);
            topic.number(Number {
                usual: HALF,
                least: f64::NEG_INFINITY,
                most: f64::INFINITY,
                ..Number::SHARE
            })
        };
        [
            called(of(0, "X", "middle, across"), "x"),
            called(of(1, "Y", "middle, down"), "y"),
        ]
    }

    fn turn(&self, item: &Way, label: &'static str, about: &'static str) -> Cell {
        let topic = self.coats.chosen.topic(item.named("angle"), label, about);
        let cell = topic.number(Number {
            unit: "°",
            turns: true,
            ..Number::default()
        });
        called(cell, "angle")
    }

    /// A number that is worked out from the paint of each layer.
    fn worked_out(
        &self,
        (id, label, about): (&'static str, &'static str, &'static str),
        number: Number,
        get: impl Fn(&Self, &One, &PaintKind) -> Option<f64> + 'static,
        set: impl Fn(&Self, &One, &PaintKind, &FillKind, f64) -> Option<PaintKind> + 'static,
    ) -> Cell {
        let chosen = &self.coats.chosen;
        let item = self.coats.way.item(self.at);
        let now = chosen.agree(|one| {
            let paint = read(&chosen.at(one, &item)?)?;
            let own = get(self, one, &paint.kind)?;
            Some(number.show(own))
        });
        let own = self.clone();
        let topic = chosen.topic(&item, label, about);
        let shows = Shows::Field(number.field(now.flatten()));
        let mut cell = topic.cell(shows, None, move |_, did| {
            own.repaint(|one, kind, fill| {
                let now = get(&own, one, kind)?;
                let new = match did {
                    Did::Typed(words) => number.read(words, Some(now))?,
                    Did::By(by) => number.fit(now + by / number.per),
                    _ => return None,
                };
                set(&own, one, kind, fill, new)
            })
        });
        cell.links = Rc::new(Links::default);
        called(cell, id)
    }

    /// The box a gradient of a layer is worked out in.
    fn room(&self, one: &One, stretch: bool) -> (f64, f64) {
        let rect = self.coats.chosen.rect(one).filter(|_| !stretch);
        rect.map_or((1.0, 1.0), |rect| (rect.w.max(1e-3), rect.h.max(1e-3)))
    }

    /// Which way a gradient goes.
    fn angle(&self) -> Cell {
        self.worked_out(
            ("angle", "Angle", "way it goes"),
            Number {
                unit: "°",
                ..Number::default()
            },
            |own, one, kind| match kind {
                PaintKind::Linear {
                    from, to, stretch, ..
                } => {
                    // It is worked out from the ends of the line, which are
                    // rounded. What somebody has typed should come out again.
                    let angle = angle_of(from, to, own.room(one, *stretch));
                    Some((angle * 10.0).round() / 10.0 % 360.0)
                }
                _ => None,
            },
            |own, one, kind, _, angle| {
                let mut kind = kind.clone();
                if let PaintKind::Linear {
                    from, to, stretch, ..
                } = &mut kind
                {
                    (*from, *to) = line_at(angle, own.room(one, *stretch));
                }
                Some(kind)
            },
        )
    }

    /// How many points a mesh has across, or down.
    fn grid(&self, is_across: bool) -> Cell {
        let names = if is_across {
            ("columns", "Across", "points across")
        } else {
            ("rows", "Down", "points down")
        };
        let number = Number {
            usual: 2.0,
            least: 2.0,
            #[expect(clippy::cast_precision_loss, reason = "it is 16")]
            most: FINEST as f64,
            ..Number::COUNT
        };
        self.worked_out(
            names,
            number,
            move |_, _, kind| match kind {
                PaintKind::Mesh { columns, rows, .. } => {
                    Some(f64::from(if is_across { *columns } else { *rows }))
                }
                _ => None,
            },
            move |_, _, kind, fill, new| {
                let PaintKind::Mesh { columns, rows, .. } = kind else {
                    return None;
                };
                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "from 2 to 16"
                )]
                let new = new as usize;
                if is_across {
                    resized(kind, fill, new, usize::from(*rows))
                } else {
                    resized(kind, fill, usize::from(*columns), new)
                }
            },
        )
    }
}

/// What a layer looks like that is painted with a picture or shader and
/// nothing else.
#[must_use]
pub fn sample(asset: &Arc<Asset>) -> Option<Fill> {
    let kind = match Sort::made_of(asset)? {
        Sort::Shader => FillKind::Shader {
            asset: Arc::clone(asset),
            inputs: Arc::default(),
            pictures: Arc::from([]),
        },
        _ => FillKind::Image {
            asset: Arc::clone(asset),
            fit: Fit::Cover,
            crop: [0.0, 0.0, 1.0, 1.0],
        },
    };
    Some(Fill {
        kind,
        opacity: 1.0,
        blend: Blend::Normal,
    })
}

/// The colours that are used most on the page somebody works on, without those
/// of variables.
#[must_use]
pub fn used(hand: &Hand, most: usize) -> Vec<Color> {
    let doc = hand.view().doc();
    let mut counts: HashMap<Color, (usize, usize)> = HashMap::new();
    let mut note = |color: &Bind<Color>| {
        if let Bind::Is(color) = color
            && color.a > 0
        {
            let next = counts.len();
            counts.entry(*color).or_insert((0, next)).0 += 1;
        }
    };
    let mut see = |paints: &Paints| {
        for paint in paints.0.iter() {
            match &paint.kind {
                PaintKind::Solid(color) => note(color),
                PaintKind::Mesh { colors, .. } => colors.iter().for_each(&mut note),
                kind => {
                    let all = stops(kind).into_iter().flatten();
                    all.for_each(|stop| note(&stop.color));
                }
            }
        }
    };
    let mut layer = |layer: &Layer| {
        if let Some(Value::Paints(paints)) = layer.get(Key::Fill) {
            see(paints);
        }
        if let Some(Value::Strokes(borders)) = layer.get(Key::Stroke) {
            borders.iter().for_each(|border| see(&border.paint));
        }
    };
    doc.walk(&hand.page().into(), &mut |own, _| {
        layer(own);
        true
    });
    let mut all: Vec<_> = counts.into_iter().collect();
    // Of those that are used as often, the first on the page comes first.
    all.sort_by_key(|(_, (count, first))| (std::cmp::Reverse(*count), *first));
    all.truncate(most);
    all.into_iter().map(|(color, _)| color).collect()
}

#[cfg(test)]
#[path = "pot_tests.rs"]
mod tests;
