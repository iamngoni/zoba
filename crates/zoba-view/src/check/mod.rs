//
//  Zoba
//  mod.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Finds what looks wrong in a design, before somebody else does.
//!
//! Agents can't see a whole design at once, and they make mistakes that a
//! person spots in a second: text that runs out of its card, grey on grey, a
//! shape drawn over its own label. A picture shows those too, but only to
//! whoever looks closely. This looks at everything, each time.

mod contrast;
mod fit;
mod in_line;
mod problem;
mod refs;
mod sight;
mod words;

use std::{
    collections::HashMap,
    fmt,
    mem::{Discriminant, discriminant},
    sync::{Arc, Mutex, PoisonError},
};

use zoba_doc::Node;
use zoba_draw::{Artist, Look};
use zoba_file::{Color, Id};

use crate::{Laid, View, shot::CANVAS};

pub(crate) use contrast::faded;
pub use problem::{Edge, Line, Problem, Spot, Weight};

/// Something that looks wrong, and where.
#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    /// The layers it is about. There are several when they all have it for
    /// the same reason, and none when it isn't about a layer.
    pub places: Vec<Spot>,
    /// What is wrong.
    pub problem: Problem,
}

impl Finding {
    pub(crate) fn new(node: &Node, problem: Problem) -> Self {
        Self {
            places: vec![node.into()],
            problem,
        }
    }

    /// How sure it is that this is wrong.
    #[must_use]
    pub const fn weight(&self) -> Weight {
        self.problem.weight()
    }
}

impl fmt::Display for Finding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(first) = self.places.first() {
            write!(f, "{first}")?;
            match &self.places[1..] {
                [] => {}
                [second] => write!(f, " and {second}")?,
                more => write!(f, " and {} others", more.len())?,
            }
            f.write_str(": ")?;
        }
        self.problem.fmt(f)
    }
}

/// What was found in one layer on a page, and the colour it was looked at on.
#[derive(Debug, Default)]
pub(crate) struct Kept(Mutex<Option<(Color, Arc<[Finding]>)>>);

impl Laid {
    /// What looks wrong in it. Found once, for as long as nothing in it
    /// changes.
    fn findings(&self, artist: &mut Artist, look: &Look<'_>, behind: Color) -> Arc<[Finding]> {
        let mut kept = self.kept.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some((_, found)) = kept.as_ref().filter(|(color, _)| *color == behind) {
            return Arc::clone(found);
        }
        let mut found = Vec::new();
        refs::look(self, artist, &mut found);
        let seen = sight::Walk::through(self, artist, &mut found);
        words::look(&seen, &mut found);
        contrast::look(self, &seen, artist, look, behind, &mut found);
        in_line::look(self, &mut found);
        let found: Arc<[Finding]> = found.into();
        *kept = Some((behind, Arc::clone(&found)));
        found
    }
}

/// What makes two findings one.
#[derive(PartialEq, Eq, Hash)]
enum Alike {
    /// The very same is wrong.
    Same(String),
    /// The same part of a component has it.
    Part(Id, Discriminant<Problem>),
    /// Layers with the same name have it, such as cells of a table.
    Name(Arc<str>, Discriminant<Problem>, Weight),
    /// They go past the same side of the same frame, as a long list does.
    Side(Spot, Edge),
    /// They are the same colour on nearly the same colour.
    Paint(Color, [u8; 3]),
}

impl Alike {
    fn of(finding: &Finding) -> Self {
        let kind = discriminant(&finding.problem);
        match &finding.problem {
            Problem::Contrast { ink, ground, .. } => {
                let near = [ground.r, ground.g, ground.b].map(|part| part / 16);
                return Self::Paint(*ink, near);
            }
            Problem::TextOut { of, side, .. } => return Self::Side(of.clone(), *side),
            _ => {}
        }
        if let Some(Spot { path, name }) = finding.places.first() {
            if finding.problem.is_about_size() && !name.is_empty() {
                return Self::Name(name.clone(), kind, finding.weight());
            }
            if path.as_id().is_none() {
                return Self::Part(path.last(), kind);
            }
        }
        Self::Same(finding.problem.to_string())
    }
}

/// Puts findings together that have one reason, and the worst first.
fn tidied(all: impl IntoIterator<Item = Finding>) -> Vec<Finding> {
    let mut tidy: Vec<Finding> = Vec::new();
    let mut known: HashMap<Alike, usize> = HashMap::new();
    for finding in all {
        let next = tidy.len();
        let at = *known.entry(Alike::of(&finding)).or_insert(next);
        match tidy.get_mut(at) {
            Some(first) => {
                first.problem.worsen(finding.problem);
                for spot in finding.places {
                    if !first.places.contains(&spot) {
                        first.places.push(spot);
                    }
                }
            }
            None => tidy.push(finding),
        }
    }
    tidy.sort_by_key(Finding::weight);
    tidy
}

impl View {
    /// What looks wrong in layers on pages, and with where they are. What is
    /// surely wrong comes first.
    #[must_use]
    pub fn check(&self, tops: &[Id], look: &Look<'_>) -> Vec<Finding> {
        let all = self.tops(tops);
        let found = self.studio().each(&all, |artist, laid| {
            let page = self.doc().page_of(laid.node.path.first());
            let behind = page.and_then(|page| self.behind(page));
            laid.findings(artist, look, behind.unwrap_or(CANVAS))
        });
        let mut found: Vec<Finding> = found.iter().flat_map(|found| found.to_vec()).collect();
        let mut pages: Vec<Id> = Vec::new();
        for page in tops.iter().filter_map(|top| self.doc().page_of(*top)) {
            if !pages.contains(&page) {
                pages.push(page);
            }
        }
        for page in pages {
            fit::screens(&self.page(page), tops, &mut found);
        }
        self.check_links(tops, &mut found);
        tidied(found)
    }

    /// Variables, pictures, scripts and shaders that nothing in the design
    /// uses.
    #[must_use]
    pub fn leftovers(&self) -> Vec<Finding> {
        let used = self.doc().references();
        let vars = self.doc().vars().iter();
        let vars = vars.filter(|var| !used.vars.contains(&var.name));
        let assets = self.doc().assets();
        let assets = assets.filter(|asset| !used.assets.contains(&asset.id));
        let vars = vars.map(|var| Problem::UnusedVariable(var.name.clone()));
        let assets = assets.map(|asset| Problem::UnusedAsset(asset.id.clone()));
        vars.chain(assets)
            .map(|problem| Finding {
                places: Vec::new(),
                problem,
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
