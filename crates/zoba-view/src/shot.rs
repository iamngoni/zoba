//
//  Zoba
//  shot.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Pictures of what is in a design.

use std::{borrow::Cow, sync::Arc};

use skia_safe::{Canvas, Image};
use thiserror::Error;
use zoba_doc::{Node, Rect, VarTable};
use zoba_draw::{Artist, CantExport, Letters, Look, Page, Shot};
use zoba_file::{Color, Id, Path};

use crate::{Affine, Laid, View};

/// What layers that aren't on any screen are shown on.
pub(crate) const CANVAS: Color = Color::rgb(0xF2, 0xF2, 0xF0);

/// How many pixels a unit takes when nobody says. Small things are easier to
/// judge when they are bigger than life.
const SCALE: f32 = 2.0;

/// What a picture shows.
#[derive(Clone, Debug, PartialEq)]
pub enum Subject {
    /// Everything on a page.
    Page(Id),
    /// A part of a page.
    Area(Id, Rect),
    /// Layers, as they are in the design: with what is behind them and on
    /// them.
    InPlace(Vec<Path>),
    /// Layers by themselves.
    Alone(Vec<Path>),
}

/// What a picture should be like.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wish {
    /// How many pixels a unit takes. Without it, two, or as many as fit.
    pub scale: Option<f32>,
    /// The most pixels its longest side may have.
    pub most: u32,
    /// What is behind it.
    pub behind: Behind,
    /// How much of what is around the layers is shown too, in units.
    pub margin: f64,
    /// Whether it is as big as what is drawn, with its shadows, rather than
    /// as the layers' boxes.
    pub with_shadows: bool,
}

/// What is behind the layers of a picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Behind {
    /// What the page has.
    Page,
    /// Nothing, so the picture is see-through.
    Nothing,
    /// A colour.
    Color(Color),
}

impl Default for Wish {
    fn default() -> Self {
        Self {
            scale: None,
            most: 2_000,
            behind: Behind::Page,
            margin: 0.0,
            with_shadows: false,
        }
    }
}

/// A picture that was taken.
#[derive(Clone, Debug)]
pub struct Taken {
    /// The picture.
    pub image: Image,
    /// The part of the page it shows.
    pub area: Rect,
    /// How many pixels a unit takes.
    pub scale: f32,
}

/// Why a picture couldn't be taken.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum NoPicture {
    /// A layer that isn't there, or is hidden.
    #[error("{0} isn't there to be drawn. It may be hidden")]
    NotThere(Path),
    /// A page with nothing on it.
    #[error("there is nothing on the page")]
    Blank,
    /// It couldn't be drawn or written.
    #[error(transparent)]
    CantExport(#[from] CantExport),
}

/// Something to draw, and the way to the space it is in.
struct Piece {
    laid: Arc<Laid>,
    /// The layer in it, unless it is all of it.
    path: Option<Path>,
}

impl Piece {
    /// The way from the space of the layer's parent to the page.
    fn way(&self) -> Affine {
        let Some(placed) = self.path.as_ref().and_then(|path| self.laid.find(path)) else {
            return Affine::HERE;
        };
        // Back out of the layer itself.
        let own = Affine::of(placed.node).back();
        own.map_or(placed.way, |own| placed.way.after(&own))
    }

    fn draw(&self, artist: &mut Artist, canvas: &Canvas, look: &Look<'_>) {
        let placed = self.path.as_ref().and_then(|path| self.laid.find(path));
        let node = placed.map_or(&self.laid.node, |placed| placed.node);
        canvas.save();
        canvas.concat(&self.way().matrix());
        artist.draw(canvas, node, look);
        canvas.restore();
    }

    /// The layer as if it were on the page itself, looking the way it does.
    fn on_page(&self) -> Cow<'_, Node> {
        let placed = self.path.as_ref().and_then(|path| self.laid.find(path));
        let Some(placed) = placed.filter(|placed| placed.parent.is_some()) else {
            return Cow::Borrowed(placed.map_or(&self.laid.node, |placed| placed.node));
        };
        let mut node = placed.node.clone();
        let (w, h) = (node.rect.w, node.rect.h);
        let (x, y) = placed.way.apply(w / 2.0, h / 2.0);
        (node.rotate, node.flip) = placed.way.turned(node.flip);
        node.rect = Rect::new(x - w / 2.0, y - h / 2.0, w, h);
        Cow::Owned(node)
    }

    /// Where it is on the page, with everything that is drawn of it or only
    /// its box.
    fn bounds(&self, artist: &mut Artist, with_shadows: bool) -> Rect {
        let placed = self.path.as_ref().and_then(|path| self.laid.find(path));
        let Some(placed) = placed else {
            let bounds = self.laid.node.bounds();
            return if with_shadows {
                bounds.union(&self.laid.reach)
            } else {
                bounds
            };
        };
        if with_shadows {
            let reach = artist.reach(placed.node);
            placed.bounds().union(&self.way().around(&reach))
        } else {
            placed.bounds()
        }
    }
}

impl View {
    /// The colour behind a page, when it has one.
    #[must_use]
    pub fn behind(&self, page: Id) -> Option<Color> {
        let background = self.doc().page(page)?.background.as_ref()?;
        let table = VarTable::new(self.doc());
        table.color(background, &table.theme(self.theme()))
    }

    /// The layers on pages that have to be laid out before a picture can be
    /// taken.
    #[must_use]
    pub fn needs(&self, subject: &Subject) -> Vec<Id> {
        let doc = self.doc();
        match subject {
            Subject::Page(page) | Subject::Area(page, _) => doc.children(&(*page).into()).to_vec(),
            Subject::InPlace(paths) | Subject::Alone(paths) => {
                let mut tops: Vec<Id> = Vec::new();
                for top in paths.iter().filter_map(|path| doc.top_of(path.first())) {
                    if !tops.contains(&top) {
                        tops.push(top);
                    }
                }
                tops
            }
        }
    }

    /// What has to be drawn, the part of the page to show, and what is behind
    /// it.
    fn pieces(
        &self,
        artist: &mut Artist,
        subject: &Subject,
        with_shadows: bool,
    ) -> Result<(Vec<Piece>, Rect, Option<Color>), NoPicture> {
        let whole = |laid| Piece { laid, path: None };
        let around = |artist: &mut Artist, pieces: &[Piece]| {
            let all = pieces
                .iter()
                .map(|piece| piece.bounds(artist, with_shadows));
            all.reduce(|all, one| all.union(&one))
                .ok_or(NoPicture::Blank)
        };
        match subject {
            Subject::Page(page) => {
                let pieces: Vec<Piece> = self.page(*page).into_iter().map(whole).collect();
                let area = around(artist, &pieces)?;
                Ok((pieces, area, Some(self.behind(*page).unwrap_or(CANVAS))))
            }
            Subject::Area(page, area) => {
                let tops = self.page(*page).into_iter();
                let near = tops.filter(|top| top.reach.grown(1.0).overlaps(area));
                let behind = Some(self.behind(*page).unwrap_or(CANVAS));
                Ok((near.map(whole).collect(), *area, behind))
            }
            Subject::InPlace(paths) | Subject::Alone(paths) => {
                let mut pieces = Vec::new();
                for path in paths {
                    let not_there = || NoPicture::NotThere(path.clone());
                    let laid = self.holder(path).ok_or_else(not_there)?;
                    laid.find(path).ok_or_else(not_there)?;
                    let path = Some(path.clone());
                    pieces.push(Piece { laid, path });
                }
                let area = around(artist, &pieces)?;
                let page = paths
                    .first()
                    .and_then(|path| self.doc().page_of(path.first()));
                let behind = page.and_then(|page| self.behind(page));
                if matches!(subject, Subject::Alone(_)) {
                    return Ok((pieces, area, behind));
                }
                // Each layer on the page once, in the order they are drawn.
                let tops = self.needs(subject);
                let all = page.map(|page| self.doc().children(&page.into()));
                let order = all.unwrap_or_default().iter();
                let tops: Vec<Id> = order.filter(|id| tops.contains(id)).copied().collect();
                Ok((
                    self.tops(&tops).into_iter().map(whole).collect(),
                    area,
                    behind,
                ))
            }
        }
    }

    /// Takes a picture.
    ///
    /// # Errors
    ///
    /// When a layer isn't there, or the picture would have no pixels or too
    /// many.
    pub fn picture(
        &self,
        subject: &Subject,
        wish: &Wish,
        look: &Look<'_>,
    ) -> Result<Taken, NoPicture> {
        // Everything is laid out side by side before one thread draws it.
        drop(self.tops(&self.needs(subject)));
        self.studio().draw(|artist| {
            let (pieces, area, page) = self.pieces(artist, subject, wish.with_shadows)?;
            let area = area.grown(wish.margin);
            let shot = Shot {
                area,
                scale: scale(&area, wish),
                background: match wish.behind {
                    Behind::Page => Some(page.unwrap_or(Color::WHITE)),
                    Behind::Nothing => None,
                    Behind::Color(color) => Some(color),
                },
            };
            let image = artist.image(&shot, &mut |artist, canvas| {
                for piece in &pieces {
                    piece.draw(artist, canvas, look);
                }
            })?;
            Ok(Taken {
                image,
                area,
                scale: shot.scale,
            })
        })
    }

    /// Writes layers as an SVG, in the places they have on the page. A wish's
    /// scale is of no use here.
    ///
    /// # Errors
    ///
    /// When a layer isn't there, or there are none.
    pub fn svg(
        &self,
        layers: &[Path],
        wish: &Wish,
        letters: Letters,
        look: &Look<'_>,
    ) -> Result<String, NoPicture> {
        let subject = Subject::Alone(layers.to_vec());
        drop(self.tops(&self.needs(&subject)));
        self.studio().draw(|artist| {
            let (pieces, area, page) = self.pieces(artist, &subject, wish.with_shadows)?;
            let nodes: Vec<Cow<'_, Node>> = pieces.iter().map(Piece::on_page).collect();
            let nodes: Vec<&Node> = nodes.iter().map(|node| &**node).collect();
            let page = Page {
                nodes: &nodes,
                area: area.grown(wish.margin),
                background: match wish.behind {
                    Behind::Page => page,
                    Behind::Nothing => None,
                    Behind::Color(color) => Some(color),
                },
            };
            Ok(artist.svg(&page, letters, look)?)
        })
    }

    /// Writes layers as a PDF with a page for each.
    ///
    /// # Errors
    ///
    /// When a layer isn't there, or there are none.
    pub fn pdf(
        &self,
        title: &str,
        layers: &[Path],
        behind: Behind,
        look: &Look<'_>,
    ) -> Result<Vec<u8>, NoPicture> {
        let subject = Subject::Alone(layers.to_vec());
        drop(self.tops(&self.needs(&subject)));
        self.studio().draw(|artist| {
            let (pieces, _, page) = self.pieces(artist, &subject, false)?;
            let background = match behind {
                Behind::Page => page,
                Behind::Nothing => None,
                Behind::Color(color) => Some(color),
            };
            let nodes: Vec<_> = pieces
                .iter()
                .zip(layers)
                .filter_map(|(piece, path)| Some([piece.laid.find(path)?.node]))
                .collect();
            let pages: Vec<Page<'_>> = nodes
                .iter()
                .map(|node| Page {
                    nodes: node,
                    area: node[0].bounds(),
                    background,
                })
                .collect();
            Ok(artist.pdf(title, &pages, look)?)
        })
    }
}

/// How many pixels a unit takes: what was asked for, unless that is too many.
#[expect(clippy::cast_possible_truncation, reason = "scales are small numbers")]
fn scale(area: &Rect, wish: &Wish) -> f32 {
    let longest = area.w.max(area.h).max(1.0);
    let most = (f64::from(wish.most) / longest) as f32;
    wish.scale.unwrap_or(SCALE).min(most)
}

#[cfg(test)]
#[path = "shot_tests.rs"]
mod tests;
