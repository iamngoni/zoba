//
//  Zoba
//  file.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Whole files: every line, in order, and what to do when one is damaged.

use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64};
use serde_json::{Value as Json, json};
use thiserror::Error;

use crate::{
    AssetId, Axis, Comment, Expected, Id, JsonMap, Layer, Name, Page, Path, Var, json::text, size,
    svg::whole_svg,
};

/// The version of the format this code writes.
pub const VERSION: u64 = 1;

/// The deepest layers may be nested. Anything deeper is moved to the
/// Recovered page, so no file can exhaust the stack.
pub const DEEPEST: usize = 200;

/// The first line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Header {
    /// The version of the format it was written in.
    pub version: u64,
    /// The file's own ID, which its history is kept under.
    pub id: Id,
    /// The design's name.
    pub name: Name,
    /// Keys this version doesn't know.
    pub extra: Option<Arc<JsonMap>>,
}

/// Another file whose components and variables this one uses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Library {
    /// What this file calls it.
    pub name: Name,
    /// Where it is, relative to this file.
    pub file: Arc<str>,
    /// Keys this version doesn't know.
    pub extra: Option<Arc<JsonMap>>,
}

/// Why a file can't be a picture in a design.
#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum NotAPicture {
    /// It is damaged, or something else.
    #[error("it isn't a picture")]
    Unknown,
    /// It is a drawing that can't be read.
    #[error("it isn't text")]
    NotText,
    /// Nothing here knows how to read it.
    #[error("it is a kind of picture Zoba can't read")]
    Unreadable,
}

/// What an asset is made of.
#[derive(Clone, PartialEq, Eq)]
pub enum AssetData {
    /// A picture's bytes.
    Bytes(Arc<[u8]>),
    /// A script's, shader's or SVG's text.
    Text(Arc<str>),
    /// A picture kept beside the design, by its path.
    File(Arc<str>),
    /// A picture whose bytes Zoba keeps elsewhere under this name. Only its
    /// own history has these, never a design's file.
    Stored(Arc<str>),
}

impl std::fmt::Debug for AssetData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Bytes(bytes) => write!(f, "Bytes({})", bytes.len()),
            Self::Text(text) => write!(f, "Text({})", text.len()),
            Self::File(path) => write!(f, "File({path})"),
            Self::Stored(name) => write!(f, "Stored({name})"),
        }
    }
}

/// A picture, script or shader the design uses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asset {
    /// Its ID, named after its content.
    pub id: AssetId,
    /// What kind of file it is.
    pub mime: Arc<str>,
    /// Its size in pixels, for a picture.
    pub size: Option<(u32, u32)>,
    /// What it is made of.
    pub data: AssetData,
    /// Keys this version doesn't know, credits for stock pictures, and what a
    /// picture stands in for.
    pub extra: Option<Arc<JsonMap>>,
}

impl Asset {
    /// The key under which a picture keeps what it only stands in for.
    pub const WISH: &str = "wish";

    /// A script, shader or SVG.
    #[must_use]
    pub fn text(name: &str, mime: &str, content: &str) -> Self {
        Self {
            id: AssetId::for_content(name, content.as_bytes()),
            mime: mime.into(),
            size: None,
            data: AssetData::Text(content.into()),
            extra: None,
        }
    }

    /// A picture.
    #[must_use]
    pub fn picture(
        name: &str,
        mime: &str,
        size: (u32, u32),
        content: impl Into<Arc<[u8]>>,
    ) -> Self {
        let content = content.into();
        Self {
            id: AssetId::for_content(name, &content),
            mime: mime.into(),
            size: Some(size),
            data: AssetData::Bytes(content),
            extra: None,
        }
    }

    /// Reads the file of a picture. An SVG is kept as text.
    ///
    /// # Errors
    ///
    /// Says why it can't be a picture here.
    pub fn from_picture(name: &str, content: Vec<u8>) -> Result<Self, NotAPicture> {
        let is_svg = std::path::Path::new(name)
            .extension()
            .is_some_and(|ending| ending.eq_ignore_ascii_case("svg"));
        let start = String::from_utf8_lossy(&content[..content.len().min(1000)]).into_owned();
        if is_svg || start.contains("<svg") {
            let text = String::from_utf8(content).map_err(|_| NotAPicture::NotText)?;
            let text = whole_svg(&text);
            return Ok(Self {
                size: size::of_svg(&text),
                ..Self::text(name, "image/svg+xml", &text)
            });
        }
        let kind = imagesize::image_type(&content).map_err(|_| NotAPicture::Unknown)?;
        let mime = match kind {
            imagesize::ImageType::Png => "image/png",
            imagesize::ImageType::Jpeg => "image/jpeg",
            imagesize::ImageType::Webp => "image/webp",
            imagesize::ImageType::Gif => "image/gif",
            imagesize::ImageType::Bmp => "image/bmp",
            imagesize::ImageType::Ico => "image/x-icon",
            imagesize::ImageType::Tiff => "image/tiff",
            _ => return Err(NotAPicture::Unreadable),
        };
        let size = imagesize::blob_size(&content).map_err(|_| NotAPicture::Unknown)?;
        let side = |side: usize| u32::try_from(side).map_err(|_| NotAPicture::Unknown);
        let (w, h) = (side(size.width)?, side(size.height)?);
        let size = if size::is_on_its_side(&content) {
            (h, w)
        } else {
            (w, h)
        };
        Ok(Self::picture(name, mime, size, content))
    }

    /// How large a picture is by itself. Some SVGs only say so in their text.
    #[must_use]
    pub fn natural(&self) -> Option<(u32, u32)> {
        self.size.or_else(|| match &self.data {
            AssetData::Text(text) => size::of_svg(text),
            _ => None,
        })
    }

    /// What is to take its place once that is found or made. `None` for a
    /// picture that is there for itself.
    #[must_use]
    pub fn wish(&self) -> Option<&Json> {
        self.extra.as_ref()?.get(Self::WISH)
    }

    /// The same asset, with an ID that no different one among `known` has.
    ///
    /// An ID holds only the start of its content's hash, so in a very rare
    /// case something else has it already.
    #[must_use]
    pub fn among<'a>(mut self, known: impl Fn(&AssetId) -> Option<&'a Self>) -> Self {
        let first = self.id.clone();
        let mut count = 1;
        while known(&self.id).is_some_and(|there| there.data != self.data) {
            count += 1;
            self.id = first.numbered(count);
        }
        self
    }

    fn from_json(map: &JsonMap) -> Result<Self, Expected> {
        let id = &map["asset"];
        let words = |key: &str| map.get(key).and_then(Json::as_str);
        let side = |key: &str| {
            map.get(key)
                .and_then(Json::as_u64)
                .and_then(|side| u32::try_from(side).ok())
        };
        let data = if let Some(data) = words("data") {
            let bytes = BASE64
                .decode(data)
                .map_err(|_| Expected::missing("a picture in base64").at("data"))?;
            AssetData::Bytes(bytes.into())
        } else if let Some(content) = words("text") {
            AssetData::Text(content.into())
        } else if let Some(file) = words("file") {
            AssetData::File(file.into())
        } else if let Some(name) = words("stored") {
            AssetData::Stored(name.into())
        } else {
            return Err(Expected::missing("`data`, `text` or `file`"));
        };
        Ok(Self {
            id: text(id, "an asset's ID")
                .map_err(|error| error.at("asset"))?
                .parse()
                .map_err(|_| Expected::new("an asset's ID", id).at("asset"))?,
            mime: words("mime").unwrap_or("application/octet-stream").into(),
            size: side("w").zip(side("h")),
            data,
            extra: extra(
                map,
                &["asset", "mime", "w", "h", "data", "text", "file", "stored"],
            ),
        })
    }

    fn to_json(&self) -> JsonMap {
        let mut map = JsonMap::new();
        map.insert("asset".into(), json!(self.id.as_str()));
        map.insert("mime".into(), json!(*self.mime));
        if let Some((w, h)) = self.size {
            map.insert("w".into(), json!(w));
            map.insert("h".into(), json!(h));
        }
        put_extra(&mut map, self.extra.as_ref());
        // The content comes last, so the rest can be read at a glance.
        match &self.data {
            AssetData::Bytes(bytes) => map.insert("data".into(), json!(BASE64.encode(bytes))),
            AssetData::Text(content) => map.insert("text".into(), json!(**content)),
            AssetData::File(path) => map.insert("file".into(), json!(**path)),
            AssetData::Stored(name) => map.insert("stored".into(), json!(**name)),
        };
        map
    }
}

/// One line of a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Line {
    /// The first line.
    Header(Header),
    /// Another file it uses.
    Library(Library),
    /// An axis.
    Axis(Axis),
    /// A variable.
    Var(Var),
    /// A page.
    Page(Page),
    /// A layer.
    Layer(Layer),
    /// A comment.
    Comment(Comment),
    /// A picture, script or shader.
    Asset(Asset),
    /// A kind this version doesn't know.
    Unknown(JsonMap),
}

impl Line {
    /// Reads a line. `odd` is told about values that don't fit their key,
    /// which are kept but not used.
    ///
    /// # Errors
    ///
    /// Says what is missing or can't be understood.
    pub fn from_json(map: JsonMap, odd: impl FnMut(Expected)) -> Result<Self, Expected> {
        Ok(match map.keys().next().map_or("", String::as_str) {
            "zob" => Self::Header(
                header_from(&map, || {})
                    .ok_or_else(|| Expected::new("the version of the format", &map["zob"]))?,
            ),
            "library" => Self::Library(read_library(&map)?),
            "axis" => Self::Axis(Axis::from_json(&map)?),
            "var" => Self::Var(Var::from_json(&map)?),
            "page" => Self::Page(Page::from_json(&map)?),
            "layer" => Self::Layer(Layer::from_json(&map, odd)?),
            "comment" => Self::Comment(Comment::from_json(&map)?),
            "asset" => Self::Asset(Asset::from_json(&map)?),
            _ => Self::Unknown(map),
        })
    }

    /// The line as JSON.
    #[must_use]
    pub fn to_json(&self) -> JsonMap {
        match self {
            Self::Header(header) => header.to_json(),
            Self::Library(library) => library.to_json(),
            Self::Axis(axis) => axis.to_json(),
            Self::Var(var) => var.to_json(),
            Self::Page(page) => page.to_json(),
            Self::Layer(layer) => layer.to_json(),
            Self::Comment(comment) => comment.to_json(),
            Self::Asset(asset) => asset.to_json(),
            Self::Unknown(map) => map.clone(),
        }
    }
}

/// A page and everything on it, parents before children.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageLines {
    /// The page.
    pub page: Page,
    /// Its layers.
    pub layers: Vec<Layer>,
    /// Its comments.
    pub comments: Vec<Comment>,
}

/// A design, as its file holds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    /// The first line.
    pub header: Header,
    /// Other files it uses.
    pub libraries: Vec<Library>,
    /// Its axes.
    pub axes: Vec<Axis>,
    /// Its variables.
    pub vars: Vec<Var>,
    /// Its pages.
    pub pages: Vec<PageLines>,
    /// Its pictures, scripts and shaders.
    pub assets: Vec<Asset>,
    /// Lines of kinds this version doesn't know.
    pub unknown: Vec<JsonMap>,
}

impl File {
    /// An empty design with one page.
    #[must_use]
    pub fn new(id: Id, name: &str, page: Id) -> Self {
        Self {
            header: Header {
                version: VERSION,
                id,
                name: name.into(),
                extra: None,
            },
            libraries: Vec::new(),
            axes: Vec::new(),
            vars: Vec::new(),
            pages: vec![PageLines {
                page: Page::new(page, "Page 1"),
                layers: Vec::new(),
                comments: Vec::new(),
            }],
            assets: Vec::new(),
            unknown: Vec::new(),
        }
    }
}

/// Something wrong with one line of a file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    /// The line, counting from 1.
    pub line: usize,
    /// What is wrong, and what was done about it.
    pub what: String,
}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "line {}: {}", self.line, self.what)
    }
}

/// A file, and what was wrong with it.
#[derive(Clone, Debug)]
pub struct Reading {
    /// The design, with everything that could be read.
    pub file: File,
    /// What couldn't.
    pub problems: Vec<Problem>,
}

/// Why nothing at all could be read.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum NotZob {
    /// The first line isn't a Zoba header.
    #[error("this isn't a Zoba design: its first line should start with {{\"zob\":1")]
    NoHeader,
}

/// Everything in `map` that `known` doesn't list.
pub(crate) fn extra(map: &JsonMap, known: &[&str]) -> Option<Arc<JsonMap>> {
    let mut rest: JsonMap = map
        .iter()
        .filter(|(key, _)| !known.contains(&key.as_str()))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    rest.sort_keys();
    (!rest.is_empty()).then(|| rest.into())
}

pub(crate) fn put_extra(map: &mut JsonMap, extra: Option<&Arc<JsonMap>>) {
    for (key, value) in extra.iter().flat_map(|extra| extra.iter()) {
        map.insert(key.clone(), value.clone());
    }
}

/// Reads a design. A damaged line costs only what that line held.
///
/// # Errors
///
/// Fails when the text isn't a Zoba design at all.
pub fn read(content: &str) -> Result<Reading, NotZob> {
    let mut reader = Reader::default();
    let mut header = None;
    for (index, line) in content.lines().enumerate() {
        let line = line.trim_start_matches('\u{feff}');
        if line.trim().is_empty() {
            continue;
        }
        let number = index + 1;
        let map = match serde_json::from_str::<Json>(line) {
            Ok(Json::Object(map)) => map,
            _ if header.is_none() => return Err(NotZob::NoHeader),
            Ok(_) => {
                reader.problem(number, "isn't an object, so it was left out");
                continue;
            }
            Err(error) => {
                reader.problem(number, format!("isn't JSON ({error}), so it was left out"));
                continue;
            }
        };
        if header.is_none() {
            let read = header_from(&map, || {
                let what = "the design has no proper `id`, so it was given one";
                reader.problem(number, what);
            });
            header = Some(read.ok_or(NotZob::NoHeader)?);
        } else {
            reader.line(number, map);
        }
    }
    let header = header.ok_or(NotZob::NoHeader)?;
    Ok(reader.finish(header))
}

/// Reads the first line. `on_no_id` is told when the design has no proper ID.
fn header_from(map: &JsonMap, on_no_id: impl FnOnce()) -> Option<Header> {
    let version = map.get("zob")?.as_u64()?;
    let id = map
        .get("id")
        .and_then(Json::as_str)
        .and_then(|id| id.parse().ok());
    if id.is_none() {
        on_no_id();
    }
    let name = map.get("name").and_then(Json::as_str).unwrap_or("Untitled");
    Some(Header {
        version,
        id: id.unwrap_or_else(|| Id::from_hash(name)),
        name: name.into(),
        extra: extra(map, &["zob", "id", "name"]),
    })
}

/// Collects lines, then puts the layers back into trees.
#[derive(Default)]
struct Reader {
    libraries: Vec<Library>,
    axes: Vec<Axis>,
    vars: Vec<Var>,
    pages: Vec<Page>,
    layers: Vec<(usize, Layer)>,
    comments: Vec<(usize, Comment)>,
    assets: Vec<Asset>,
    unknown: Vec<JsonMap>,
    problems: Vec<Problem>,
    taken: HashSet<Id>,
}

impl Reader {
    fn problem(&mut self, line: usize, what: impl Into<String>) {
        self.problems.push(Problem {
            line,
            what: what.into(),
        });
    }

    /// Keeps `id` for one thing only. A second use of it gets another ID,
    /// always the same one for the same file.
    fn claim(&mut self, line: usize, id: Id) -> Id {
        if self.taken.insert(id) {
            return id;
        }
        let mut fresh = Id::from_hash(&format!("{id}:{line}"));
        while !self.taken.insert(fresh) {
            fresh = Id::from_hash(fresh.as_str());
        }
        self.problem(
            line,
            format!("the ID {id} was already taken, so this one became {fresh}"),
        );
        fresh
    }

    fn line(&mut self, number: usize, map: JsonMap) {
        let kind = map.keys().next().map_or("", String::as_str).to_owned();
        let name = map.get(&kind).cloned().unwrap_or_default();
        let mut odd = Vec::new();
        let error = match Line::from_json(map, |error| odd.push(error)) {
            Ok(Line::Axis(axis)) if self.axes.iter().any(|known| known.name == axis.name) => {
                Expected::new("an axis name of its own", &name)
            }
            Ok(Line::Var(var)) if self.vars.iter().any(|known| known.name == var.name) => {
                Expected::new("a variable name of its own", &name)
            }
            Ok(line) => {
                for error in odd {
                    self.problem(number, format!("{error}, so it was kept but not used"));
                }
                return self.keep(number, line);
            }
            Err(error) => error,
        };
        self.problem(number, format!("{error}, so this {kind} was left out"));
    }

    fn keep(&mut self, number: usize, line: Line) {
        match line {
            // Only the first line says what the design is.
            Line::Header(header) => self.unknown.push(header.to_json()),
            Line::Library(library) => self.libraries.push(library),
            Line::Axis(axis) => self.axes.push(axis),
            Line::Var(var) => self.vars.push(var),
            Line::Page(mut page) => {
                page.id = self.claim(number, page.id);
                self.pages.push(page);
            }
            Line::Layer(mut layer) => {
                layer.id = self.claim(number, layer.id);
                self.layers.push((number, layer));
            }
            Line::Comment(mut comment) => {
                comment.id = self.claim(number, comment.id);
                self.comments.push((number, comment));
            }
            Line::Asset(asset) => {
                // The same content under the same ID, twice, is one asset.
                if self.assets.iter().all(|known| known.id != asset.id) {
                    self.assets.push(asset);
                }
            }
            Line::Unknown(map) => self.unknown.push(map),
        }
    }

    /// Puts every layer under its parent, in line order. Layers whose parent
    /// is missing, that hold each other in a loop, or that are nested too
    /// deep go to a page of their own.
    fn finish(mut self, header: Header) -> Reading {
        if self.pages.is_empty() {
            let id = self.claim(1, Id::from_hash("Page 1"));
            self.pages.push(Page::new(id, "Page 1"));
        }
        let mut children: HashMap<Path, Vec<usize>> = HashMap::new();
        let mut slots: HashMap<Id, Vec<Path>> = HashMap::new();
        for (index, (_, layer)) in self.layers.iter().enumerate() {
            let inside = children.entry(layer.parent.clone()).or_default();
            if inside.is_empty() && layer.parent.as_id().is_none() {
                slots
                    .entry(layer.parent.first())
                    .or_default()
                    .push(layer.parent.clone());
            }
            inside.push(index);
        }
        let mut layers: Vec<Option<(usize, Layer)>> = std::mem::take(&mut self.layers)
            .into_iter()
            .map(Some)
            .collect();
        let mut pages: Vec<PageLines> = std::mem::take(&mut self.pages)
            .into_iter()
            .map(|page| PageLines {
                page,
                layers: Vec::new(),
                comments: Vec::new(),
            })
            .collect();
        let tree = Tree {
            children: &children,
            slots: &slots,
        };
        for page in &mut pages {
            let roots = children
                .get(&Path::from(page.page.id))
                .cloned()
                .unwrap_or_default();
            tree.collect(&roots, &mut layers, &mut page.layers);
        }
        if layers.iter().any(Option::is_some) {
            let recovered = self.claim(1, Id::from_hash("Recovered"));
            let mut page = PageLines {
                page: Page::new(recovered, "Recovered"),
                layers: Vec::new(),
                comments: Vec::new(),
            };
            while let Some(root) = first_orphan(&layers) {
                if let Some((line, layer)) = &mut layers[root] {
                    let what = format!(
                        "{} \"{}\" was in {}, which isn't there, so it is on the page Recovered",
                        layer.id,
                        layer.name(),
                        layer.parent
                    );
                    self.problems.push(Problem { line: *line, what });
                    layer.parent = recovered.into();
                }
                tree.collect(&[root], &mut layers, &mut page.layers);
            }
            pages.push(page);
        }
        self.place_comments(&mut pages);
        self.problems.sort_by_key(|problem| problem.line);
        Reading {
            file: File {
                header,
                libraries: self.libraries,
                axes: self.axes,
                vars: self.vars,
                pages,
                assets: self.assets,
                unknown: self.unknown,
            },
            problems: self.problems,
        }
    }

    fn place_comments(&mut self, pages: &mut [PageLines]) {
        let mut page_of = HashMap::new();
        for (index, page) in pages.iter().enumerate() {
            page_of.insert(page.page.id, index);
            page_of.extend(page.layers.iter().map(|layer| (layer.id, index)));
        }
        for (line, mut comment) in std::mem::take(&mut self.comments) {
            let page = page_of.get(&comment.on).copied().unwrap_or_else(|| {
                self.problems.push(Problem {
                    line,
                    what: format!(
                        "the comment was on {}, which isn't there, so it moved to the first page",
                        comment.on
                    ),
                });
                comment.on = pages[0].page.id;
                0
            });
            pages[page].comments.push(comment);
        }
    }
}

/// The first layer left over whose parent isn't left over too, or else the
/// first of a loop.
fn first_orphan(layers: &[Option<(usize, Layer)>]) -> Option<usize> {
    let left: HashSet<Id> = layers.iter().flatten().map(|(_, layer)| layer.id).collect();
    let mut remaining = layers
        .iter()
        .enumerate()
        .filter_map(|(index, layer)| layer.as_ref().map(|(_, layer)| (index, layer)));
    let first = remaining.clone().next()?.0;
    Some(
        remaining
            .find(|(_, layer)| !left.contains(&layer.parent.first()))
            .map_or(first, |(index, _)| index),
    )
}

struct Tree<'a> {
    children: &'a HashMap<Path, Vec<usize>>,
    slots: &'a HashMap<Id, Vec<Path>>,
}

impl Tree<'_> {
    /// Takes `roots` and everything inside them out of `from`, parents first.
    fn collect(&self, roots: &[usize], from: &mut [Option<(usize, Layer)>], into: &mut Vec<Layer>) {
        let mut waiting: Vec<(usize, usize)> = roots.iter().rev().map(|root| (*root, 1)).collect();
        while let Some((index, depth)) = waiting.pop() {
            if depth > DEEPEST {
                continue;
            }
            let Some((_, layer)) = from[index].take() else {
                continue;
            };
            let id = layer.id;
            into.push(layer);
            let inside = self.children.get(&Path::from(id)).into_iter();
            let slots = self
                .slots
                .get(&id)
                .into_iter()
                .flatten()
                .filter_map(|slot| self.children.get(slot));
            let next: Vec<usize> = inside.chain(slots).flatten().copied().collect();
            waiting.extend(next.into_iter().rev().map(|child| (child, depth + 1)));
        }
    }
}

fn read_library(map: &JsonMap) -> Result<Library, Expected> {
    let words = |key: &'static str| {
        let json = map.get(key).unwrap_or(&Json::Null);
        json.as_str()
            .filter(|words| !words.is_empty())
            .ok_or_else(|| Expected::new("text", json).at(key))
    };
    let name = words("library")?;
    if name.contains([':', '/']) {
        return Err(Expected::new("a name without `:` or `/`", &map["library"]).at("library"));
    }
    Ok(Library {
        name: name.into(),
        file: words("file")?.into(),
        extra: extra(map, &["library", "file"]),
    })
}

impl Header {
    fn to_json(&self) -> JsonMap {
        let mut map = JsonMap::new();
        map.insert("zob".into(), json!(self.version));
        map.insert("id".into(), json!(self.id.as_str()));
        map.insert("name".into(), json!(*self.name));
        put_extra(&mut map, self.extra.as_ref());
        map
    }
}

impl Library {
    fn to_json(&self) -> JsonMap {
        let mut map = JsonMap::new();
        map.insert("library".into(), json!(*self.name));
        map.insert("file".into(), json!(*self.file));
        put_extra(&mut map, self.extra.as_ref());
        map
    }
}

fn put_line(out: &mut String, map: &JsonMap) {
    // Writing a map of plain JSON to a string can't fail.
    out.push_str(&serde_json::to_string(map).unwrap_or_default());
    out.push('\n');
}

/// Writes a design. The same design always gives the same text.
#[must_use]
pub fn write(file: &File) -> String {
    let mut out = String::new();
    put_line(&mut out, &file.header.to_json());
    for library in &file.libraries {
        put_line(&mut out, &library.to_json());
    }
    for axis in &file.axes {
        put_line(&mut out, &axis.to_json());
    }
    for var in &file.vars {
        put_line(&mut out, &var.to_json());
    }
    for page in &file.pages {
        put_line(&mut out, &page.page.to_json());
        for layer in &page.layers {
            put_line(&mut out, &layer.to_json());
        }
        for comment in &page.comments {
            put_line(&mut out, &comment.to_json());
        }
    }
    for line in &file.unknown {
        put_line(&mut out, line);
    }
    for asset in &file.assets {
        put_line(&mut out, &asset.to_json());
    }
    out
}

fn line(map: &JsonMap) -> String {
    serde_json::to_string(map).unwrap_or_default()
}

/// One layer's line, without the line ending.
#[must_use]
pub fn write_layer(layer: &Layer) -> String {
    line(&layer.to_json())
}

/// One page's line, without the line ending.
#[must_use]
pub fn write_page(page: &Page) -> String {
    line(&page.to_json())
}

/// One variable's line, without the line ending.
#[must_use]
pub fn write_var(var: &Var) -> String {
    line(&var.to_json())
}

/// One comment's line, without the line ending.
#[must_use]
pub fn write_comment(comment: &Comment) -> String {
    line(&comment.to_json())
}

#[cfg(test)]
#[path = "file_tests.rs"]
mod tests;
