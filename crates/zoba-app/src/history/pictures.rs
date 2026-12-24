//
//  Zoba
//  pictures.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Pictures of what a change did: how it was before, and how it is after.

use std::{path::PathBuf, sync::Arc, time::Duration};

use gpui_kit::RenderImage;
use zoba_doc::{Document, LibraryDocs, Rect};
use zoba_draw::Look as Drawing;
use zoba_engine::Design;
use zoba_file::{Color, Id};
use zoba_panel::sight::{Mark, Sight, sight};
use zoba_view::{Behind, Subject, View, Views, Wish};

use crate::picture;

/// How long to wait for fonts that are on their way.
const FONTS: Duration = Duration::from_millis(1_500);
/// How far two pictures are from each other.
pub(super) const GAP: f32 = 22.0;
/// How much room the word over a picture takes.
pub(super) const TITLE: f32 = 24.0;
/// How many points a unit takes at most, so that small things aren't huge.
const CLOSEST: f64 = 3.0;
/// The most pixels the longest side of a picture has.
const MOST: u32 = 6_000;

/// What to make pictures of, and how big they can be.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Wanted {
    /// The first version that the change made, and the last.
    pub versions: (u64, u64),
    /// Whether there is anything before it.
    pub has_before: bool,
    /// The room for the pictures, in points.
    pub room: (f32, f32),
    /// How many pixels a point has.
    pub scale: f32,
}

/// One of the pictures.
#[derive(Clone, Debug)]
pub(super) struct Side {
    /// What stands over it, when that isn't clear.
    pub title: Option<&'static str>,
    pub image: Arc<RenderImage>,
    /// How big it is, in points.
    pub size: (f32, f32),
    /// How far in the screens on it begin.
    pub margin: f64,
    /// Where on it something changed.
    pub marks: Vec<Mark>,
}

/// What there is to see of a change.
#[derive(Clone, Debug, Default)]
pub(super) struct Shown {
    /// The last version that the change made.
    pub of: u64,
    pub sides: Vec<Side>,
    /// Whether they are over each other, and not beside each other.
    pub is_stacked: bool,
    /// The page they are of, when there are several.
    pub page: Option<String>,
    /// The layers to go to, to see it in the design.
    pub tops: Vec<Id>,
    /// Why there is nothing to see.
    pub trouble: Option<String>,
}

/// Makes the pictures.
pub(super) struct Maker {
    pub design: Design,
    pub views: Arc<Views>,
    /// The page that somebody looks at now.
    pub page: Id,
    pub folder: Option<PathBuf>,
    /// What is behind pages without a colour of their own.
    pub ground: Color,
}

/// How many points a unit takes when something is shown this many times in a
/// room, as big as that goes. Says too whether one is over the other then.
pub(super) fn fit(area: (f64, f64), room: (f64, f64), count: usize) -> (f64, bool) {
    let (gap, title) = (f64::from(GAP), f64::from(TITLE));
    let scale = |across: f64, down: f64| {
        let wide = (room.0 - gap * (across - 1.0)) / across / area.0;
        let high = (room.1 - gap * (down - 1.0) - title * down) / down / area.1;
        wide.min(high)
    };
    let (beside, over) = if count > 1 {
        (scale(2.0, 1.0), scale(1.0, 2.0))
    } else {
        (scale(1.0, 1.0), 0.0)
    };
    (beside.max(over).clamp(0.001, CLOSEST), over > beside)
}

fn scale_of(seen: &Sight, wanted: &Wanted, count: usize) -> (f64, bool) {
    let room = (f64::from(wanted.room.0), f64::from(wanted.room.1));
    fit((seen.area.w, seen.area.h), room, count)
}

impl Maker {
    /// Makes them. This takes a moment.
    pub fn make(&self, wanted: &Wanted) -> Shown {
        let (first, last) = wanted.versions;
        let mut shown = Shown {
            of: last,
            ..Shown::default()
        };
        let docs = if wanted.has_before {
            self.design.versions(first.saturating_sub(1), last)
        } else {
            let own = self.design.version(last);
            own.map(|own| (own.clone(), own))
        };
        let (before, after) = match docs {
            Ok(docs) => docs,
            Err(lost) => {
                shown.trouble = Some(crate::window::files::sentence(&lost.to_string()));
                return shown;
            }
        };
        let links: Arc<LibraryDocs> = self.design.now().doc.linked().clone().into();
        let docs = [before, after].map(|mut doc| {
            doc.link(Arc::clone(&links));
            doc
        });
        let Some((views, seen)) = self.see(&docs) else {
            shown.trouble = Some("There was nothing on the page then.".to_owned());
            return shown;
        };
        let pages = docs[1].pages();
        if pages.len() > 1 || docs[0].pages().len() > 1 {
            let own = docs[1].page(seen.page).or_else(|| docs[0].page(seen.page));
            shown.page = own.map(|page| page.name.to_string());
        }
        shown.tops.clone_from(&seen.tops);
        let is_there = seen.is_there;
        let both = is_there == [true, true];
        if both {
            let (scale, is_stacked) = scale_of(&seen, wanted, 2);
            let own = [0, 1].map(|at| self.picture(&views[at], &seen, at, scale, wanted));
            if let [Some(before), Some(after)] = own
                && before.image.as_bytes(0) != after.image.as_bytes(0)
            {
                shown.is_stacked = is_stacked;
                shown.sides = vec![before, after];
                return shown;
            }
        }
        // Without a difference that can be seen, one picture is enough.
        let at = usize::from(is_there[1]);
        let (scale, _) = scale_of(&seen, wanted, 1);
        let own = self.picture(&views[at], &seen, at, scale, wanted);
        shown.sides = own.into_iter().collect();
        for side in &mut shown.sides {
            side.title = side.title.filter(|_| at == 0);
        }
        shown
    }

    /// Finds where to look, with the fonts there.
    fn see(&self, docs: &[Document; 2]) -> Option<([Arc<View>; 2], Sight)> {
        let views = [self.views.of(&docs[0]), self.views.of(&docs[1])];
        let seen = sight(&views[0], &views[1], self.page)?;
        let is_waiting = views.iter().any(|view| {
            let laid = view.tops(&seen.tops);
            let families = laid.iter().flat_map(|top| &top.families);
            let fonts = &view.studio().stock().fonts;
            fonts.is_coming(families.map(|family| &**family))
        });
        if !is_waiting {
            return Some((views, seen));
        }
        let settled = |doc| self.views.settled(doc, &seen.tops, FONTS);
        let views = [settled(&docs[0]), settled(&docs[1])];
        let seen = sight(&views[0], &views[1], self.page)?;
        Some((views, seen))
    }

    fn picture(
        &self,
        view: &View,
        seen: &Sight,
        at: usize,
        points: f64,
        wanted: &Wanted,
    ) -> Option<Side> {
        let paper = view.behind(seen.page);
        let paper = paper.map_or(self.ground, |own| own.over(self.ground));
        #[expect(clippy::cast_possible_truncation, reason = "pictures aren't that big")]
        let scale = points as f32 * wanted.scale;
        let wish = Wish {
            scale: Some(scale),
            most: MOST,
            behind: Behind::Color(paper),
            margin: 0.0,
            with_shadows: false,
        };
        let look = Drawing {
            folder: self.folder.as_deref(),
            ..Drawing::default()
        };
        let subject = Subject::Area(seen.page, seen.area);
        let taken = view.picture(&subject, &wish, &look).ok()?;
        let image = picture::from_image(&taken.image)?;
        #[expect(clippy::cast_precision_loss, reason = "pictures aren't that big")]
        let points = |pixels: i32| pixels as f32 / wanted.scale;
        let unit = f64::from(taken.scale / wanted.scale);
        let marks = seen.marks[at].iter().map(|Mark { area, radius }| Mark {
            area: Rect {
                x: (area.x - taken.area.x) * unit,
                y: (area.y - taken.area.y) * unit,
                w: area.w * unit,
                h: area.h * unit,
            },
            radius: radius * unit,
        });
        Some(Side {
            title: Some(["Before", "After"][at]),
            image,
            size: (points(taken.image.width()), points(taken.image.height())),
            margin: seen.margin * unit,
            marks: marks.collect(),
        })
    }
}
