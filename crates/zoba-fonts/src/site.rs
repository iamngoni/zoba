//
//  Zoba
//  site.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Fetches fonts.
//!
//! Google serves them without an account. What it learns is which family is
//! wanted, and nothing about Zoba or the design.

use std::{path::Path, sync::Arc, time::Duration};

use serde_json::Value as Json;
use thiserror::Error;
use ureq::Agent;

/// The most bytes one file may have. The largest fonts, with all of Chinese in
/// them, take about 20 MB.
const MOST: u64 = 128 * 1024 * 1024;

/// Why something couldn't be fetched.
#[derive(Debug, Error)]
pub(crate) enum CantFetch {
    /// There may be no network, so it is worth trying again.
    #[error("couldn't reach the fonts: {0}")]
    Unreachable(ureq::Error),
    /// It answered, but not with fonts.
    #[error("there are no fonts for that name")]
    Nothing,
}

impl From<ureq::Error> for CantFetch {
    fn from(error: ureq::Error) -> Self {
        match error {
            ureq::Error::StatusCode(400..=499) => Self::Nothing,
            error => Self::Unreachable(error),
        }
    }
}

/// A file of a family.
#[derive(Debug)]
pub(crate) struct File {
    pub name: String,
    pub bytes: Arc<[u8]>,
}

/// Where fonts are fetched from.
#[derive(Clone, Debug)]
pub struct Site {
    /// Where the list of families is.
    pub list: String,
    /// What to ask, with a family's name after `family=`, for where its files
    /// are.
    pub family: String,
}

impl Default for Site {
    fn default() -> Self {
        Self {
            list: "https://fonts.google.com/metadata/fonts".to_owned(),
            family: "https://fonts.google.com/download/list".to_owned(),
        }
    }
}

/// Fetches from a site.
#[derive(Clone)]
pub(crate) struct Fetcher {
    site: Site,
    agent: Agent,
}

impl Fetcher {
    pub fn new(site: Site) -> Self {
        let config = Agent::config_builder()
            .timeout_connect(Some(Duration::from_secs(10)))
            .timeout_global(Some(Duration::from_secs(120)))
            .build();
        Self {
            site,
            agent: config.into(),
        }
    }

    /// The list of families, as Google writes it.
    pub fn list(&self) -> Result<Vec<u8>, CantFetch> {
        let mut answer = self.agent.get(&self.site.list).call()?;
        Ok(answer.body_mut().with_config().limit(MOST).read_to_vec()?)
    }

    /// The font files of a family, and its licence.
    pub fn family(&self, name: &str) -> Result<Vec<File>, CantFetch> {
        let mut answer = self
            .agent
            .get(&self.site.family)
            .query("family", name)
            .call()?;
        let answer = answer
            .body_mut()
            .with_config()
            .limit(MOST)
            .read_to_string()?;
        // It starts with `)]}'`, so it can't be run as a script.
        let json = answer.find('{').map_or("", |start| &answer[start..]);
        let json: Json = serde_json::from_str(json).map_err(|_| CantFetch::Nothing)?;
        let manifest = &json["manifest"];
        let mut files = Vec::new();
        for (name, url) in wanted(&manifest["fileRefs"]) {
            let mut answer = self.agent.get(url).call()?;
            let bytes = answer.body_mut().with_config().limit(MOST).read_to_vec()?;
            files.push(File {
                name,
                bytes: bytes.into(),
            });
        }
        if files.is_empty() {
            return Err(CantFetch::Nothing);
        }
        let licences = manifest["files"].as_array().into_iter().flatten();
        files.extend(licences.filter_map(|file| {
            let name = plain_name(file["filename"].as_str()?)?;
            let is_licence = has_ending(&name, &["txt", "md"]) && !name.starts_with("README");
            is_licence.then(|| File {
                name,
                bytes: file["contents"]
                    .as_str()
                    .unwrap_or_default()
                    .as_bytes()
                    .into(),
            })
        }));
        Ok(files)
    }
}

/// Which files of a family to fetch: the ones that can have any weight, when it
/// has those, or else one for each style.
fn wanted(files: &Json) -> Vec<(String, &str)> {
    let all: Vec<_> = files
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|file| {
            let name = plain_name(file["filename"].as_str()?)?;
            is_font(&name).then_some((name, file["url"].as_str()?))
        })
        .collect();
    let varies = |name: &str| name.contains("VariableFont") || name.contains('[');
    if all.iter().any(|(name, _)| varies(name)) {
        all.into_iter().filter(|(name, _)| varies(name)).collect()
    } else {
        all
    }
}

pub(crate) fn is_font(name: &str) -> bool {
    has_ending(name, &["ttf", "otf", "ttc"])
}

fn has_ending(name: &str, endings: &[&str]) -> bool {
    let own = Path::new(name).extension();
    own.is_some_and(|own| {
        endings
            .iter()
            .any(|ending| own.eq_ignore_ascii_case(ending))
    })
}

/// The last part of a path, when it can only be the name of a file.
fn plain_name(path: &str) -> Option<String> {
    let name = path.rsplit(['/', '\\']).next()?;
    let is_plain = !name.starts_with('.')
        && !name.is_empty()
        && name
            .chars()
            .all(|letter| letter.is_alphanumeric() || " ._-+,[]()".contains(letter));
    is_plain.then(|| name.to_owned())
}

#[cfg(test)]
#[path = "site_tests.rs"]
mod tests;
