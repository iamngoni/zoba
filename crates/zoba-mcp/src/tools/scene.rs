//
//  Zoba
//  scene.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What a tool is asked to look at, with the pictures in it that are still
//! being made.

use std::time::Duration;

use zoba_doc::Document;
use zoba_engine::Design;
use zoba_file::{AssetId, Path};

use super::{layers, page_in_sight, tops, version};
use crate::{
    Agent, Reply,
    args::{Answer, Args},
    easel::stand_ins,
};

/// A design the way somebody asked for it.
pub(super) struct Scene {
    pub doc: Document,
    /// The layers and pages that matter.
    pub layers: Vec<Path>,
    /// The pictures in them that aren't there yet.
    coming: Vec<String>,
}

impl Scene {
    /// Reads what a tool is asked about. Pictures that are on their way get
    /// some time to arrive, and when somebody is in a hurry only those that
    /// take seconds.
    pub fn read(
        agent: &Agent,
        design: &Design,
        args: &mut Args,
        (is_hurried, most): (bool, Duration),
    ) -> Answer<Self> {
        let (doc, is_old) = version(design, args)?;
        let layers = layers(&doc, args)?;
        let mut scene = Self {
            doc,
            layers,
            coming: Vec::new(),
        };
        if is_old {
            return Ok(scene);
        }
        let ids: Vec<AssetId> = scene.waiting(agent, design).map(|(id, _)| id).collect();
        if !ids.is_empty() {
            agent.desk().easel().wait(design, &ids, is_hurried, most);
            scene.doc = design.now().doc;
            scene.coming = scene
                .waiting(agent, design)
                .map(|(_, title)| title)
                .collect();
        }
        Ok(scene)
    }

    /// Says what isn't there yet.
    pub fn tell(&self, reply: &mut Reply) {
        reply.list(
            "Still on their way, with stand-ins in their places so far:",
            &self.coming,
        );
    }

    /// The stand-ins that can be seen, each with what it will be.
    fn waiting(
        &self,
        agent: &Agent,
        design: &Design,
    ) -> impl Iterator<Item = (AssetId, String)> + use<> {
        let coming = agent.desk().easel().under_way(design);
        let mut seen: Vec<AssetId> = Vec::new();
        if !coming.is_empty() {
            let page = [page_in_sight(design, &self.doc).into()];
            let is_page = self.layers.is_empty();
            let shown = if is_page { &page[..] } else { &self.layers };
            let view = agent.desk().views(design).of(&self.doc);
            let laid = view.tops(&tops(&self.doc, shown));
            seen.extend(laid.iter().flat_map(|top| stand_ins(&top.node)));
        }
        let coming = coming.into_iter();
        coming.filter(move |(id, _)| seen.contains(id))
    }
}

#[cfg(test)]
#[path = "scene_tests.rs"]
mod tests;
