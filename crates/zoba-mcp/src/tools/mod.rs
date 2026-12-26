//
//  Zoba
//  mod.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The tools agents have.

mod asset;
mod check;
mod comments;
mod edit;
mod export;
mod files;
mod guide;
mod history;
mod image;
mod import;
mod read;
mod scene;
mod screenshot;
mod selection;
mod style;

pub use import::on_the_web;
use jiff::{Timestamp, tz::TimeZone};
use zoba_doc::{Document, Draft};
use zoba_engine::Design;
use zoba_file::{Id, Path};
use zoba_view::Finding;

use crate::{
    Agent, Reply,
    args::{Answer, Args},
};

/// Something an agent can do.
#[derive(Clone, Copy)]
pub struct Tool {
    /// What it is called.
    pub name: &'static str,
    /// Its name for people.
    pub title: &'static str,
    /// What it does and how to use it, for agents.
    pub about: &'static str,
    /// What it takes, as the text of a JSON schema.
    pub takes: &'static str,
    /// Whether it leaves everything as it is.
    pub only_reads: bool,
    pub(crate) run: Run,
}

/// How a tool does its work.
#[derive(Clone, Copy)]
pub(crate) enum Run {
    /// By itself.
    Alone(fn(&Agent, &mut Args) -> Answer<Reply>),
    /// On a design, which `file` names.
    OnDesign(fn(&Agent, &Design, &mut Args) -> Answer<Reply>),
}

impl std::fmt::Debug for Tool {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Tool")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

impl Tool {
    /// Every tool there is, in the order agents should see them.
    pub const ALL: &[Self] = &[
        guide::TOOL,
        style::TOOL,
        files::TOOL,
        selection::TOOL,
        read::TOOL,
        edit::TOOL,
        screenshot::TOOL,
        check::TOOL,
        image::TOOL,
        asset::TOOL,
        comments::TOOL,
        history::TOOL,
        import::TOOL,
        export::TOOL,
    ];
}

/// The design, or an earlier version of it when that is what is asked for, and
/// which of these it is.
fn version(design: &Design, args: &mut Args) -> Answer<(Document, bool)> {
    let Some(revision) = args.count(&["version", "revision"])? else {
        return Ok((design.now().doc, false));
    };
    let revision = u64::try_from(revision).unwrap_or(u64::MAX);
    let mut doc = design
        .version(revision)
        .map_err(|error| error.to_string())?;
    // Libraries have no versions here.
    doc.link(design.now().doc.linked().clone().into());
    Ok((doc, true))
}

/// The layers or pages a tool is asked about.
fn layers(doc: &Document, args: &mut Args) -> Answer<Vec<Path>> {
    let names = ["layers", "layer", "ids", "id", "nodes", "nodeIds", "page"];
    let wanted = args.list(&names)?;
    let draft = Draft::new(doc);
    let found = wanted.iter().map(|wanted| draft.find(wanted));
    found.collect::<Result<_, _>>().map_err(|error| error.what)
}

/// What of all that looks wrong didn't look wrong before.
pub(crate) fn fresh(known: &[Finding], found: Vec<Finding>) -> Vec<Finding> {
    let new = found.into_iter().filter_map(|mut finding| {
        let same = known
            .iter()
            .filter(|known| known.problem == finding.problem);
        let old: Vec<&Path> = same
            .flat_map(|known| &known.places)
            .map(|spot| &spot.path)
            .collect();
        let had_places = !finding.places.is_empty();
        finding.places.retain(|spot| !old.contains(&&spot.path));
        let is_new = if had_places {
            !finding.places.is_empty()
        } else {
            !known.contains(&finding)
        };
        is_new.then_some(finding)
    });
    new.collect()
}

/// The page the user sees, or the first.
fn page_in_sight(design: &Design, doc: &Document) -> Id {
    let seen = design.selection().page;
    let seen = seen.filter(|page| doc.page(*page).is_some());
    seen.or_else(|| doc.pages().first().map(|page| page.id))
        .unwrap_or_else(|| doc.id())
}

/// The layers on pages that some layers are in. A page is everything on it.
fn tops(doc: &Document, paths: &[Path]) -> Vec<Id> {
    let mut tops: Vec<Id> = Vec::new();
    for path in paths {
        let own = match doc.page(path.first()) {
            Some(page) => doc.children(&page.id.into()).to_vec(),
            None => doc.top_of(path.first()).into_iter().collect(),
        };
        for id in own {
            if !tops.contains(&id) {
                tops.push(id);
            }
        }
    }
    tops
}

/// "1 layer" or "3 layers".
fn count(many: usize, one: &str) -> String {
    if many == 1 {
        format!("1 {one}")
    } else {
        format!("{many} {one}s")
    }
}

/// A moment the way people write it, where they are.
fn when(at: i64) -> String {
    Timestamp::from_millisecond(at).map_or_default(|at| {
        let here = at.to_zoned_datetime(TimeZone::system());
        here.strftime("%-d %b %H:%M").to_string()
    })
}

#[cfg(test)]
#[path = "tools_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "library_tests.rs"]
mod library_tests;
