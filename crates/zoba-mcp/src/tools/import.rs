//
//  Zoba
//  import.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Lets an agent bring in what was made elsewhere: designs made with Pen,
//! SVGs and pictures.

use std::path::{Path as FilePath, PathBuf};

use serde_json::{Value as Json, json};
use zoba_engine::Design;
use zoba_file::JsonMap;

use super::{Run, Tool, edit, read::overview};
use crate::{
    Agent, Reply,
    args::{Answer, Args},
};

/// The most notes about what came out different.
const MOST: usize = 30;

pub(super) const TOOL: Tool = Tool {
    name: "import",
    title: "Bring in a file",
    about: "\
Brings in what was made elsewhere. A .pen file becomes a .zob design with its pages, components, \
variables, pictures, scripts and shaders. An SVG becomes layers that can be edited: shapes, \
gradients, shadows, masks and text. A picture (PNG, JPEG, WebP, GIF, HEIC, TIFF, AVIF) becomes a \
layer that shows it. With `file`, SVGs and pictures go into that design, on the page the user sees \
or `into` a layer. Without it there is a new design next to the file, or at `to`. The file itself \
stays as it is.",
    takes: r#"{
  "type": "object",
  "required": ["from"],
  "properties": {
    "from": {"description": "The file, or a list of SVGs and pictures", "anyOf": [{"type": "string"}, {"type": "array", "items": {"type": "string"}}]},
    "file": {"type": "string", "description": "The design that SVGs and pictures go into"},
    "into": {"type": "string", "description": "The layer or page there to put them in"},
    "x": {"type": "number", "description": "Where in there. On a page without x and y, it goes where there is room"},
    "y": {"type": "number", "description": "How far down"},
    "w": {"type": "number", "description": "How wide it should be. Without w and h it is as large as it says"},
    "h": {"type": "number", "description": "How high it should be"},
    "as": {"type": "string", "enum": ["layers", "picture"], "description": "For an SVG. layers without this"},
    "to": {"type": "string", "description": "The .zob file to make"}
  }
}"#,
    only_reads: false,
    run: Run::Alone(run),
};

/// What a file is, by its name.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Sort {
    Pen,
    Svg,
    Picture,
}

impl Sort {
    fn of(path: &FilePath) -> Answer<Self> {
        let ending = path.extension().unwrap_or_default().to_string_lossy();
        match &*ending.to_lowercase() {
            "pen" => Ok(Self::Pen),
            "svg" | "svgz" => Ok(Self::Svg),
            "png" | "jpg" | "jpeg" | "webp" | "gif" | "heic" | "heif" | "avif" | "tif" | "tiff"
            | "bmp" | "ico" | "psd" => Ok(Self::Picture),
            "zob" => Err(format!(
                "{} is a design of Zoba's already. Use it with its path as `file`",
                path.display()
            )),
            _ => Err(format!(
                "{} isn't a .pen file, an SVG or a picture",
                path.display()
            )),
        }
    }
}

fn run(agent: &Agent, args: &mut Args) -> Answer<Reply> {
    let from = args.list(&["from", "path", "files", "svg", "picture"])?;
    let from: Vec<PathBuf> = from.iter().map(|from| agent.place(from)).collect();
    let sorts = from.iter().map(|path| Sort::of(path));
    let sorts = sorts.collect::<Answer<Vec<Sort>>>()?;
    let to = args.text(&["to", "output"])?.map(|to| agent.place(&to));
    match (from.as_slice(), sorts.as_slice()) {
        ([], _) => Err("`from` is missing: the file to bring in".to_owned()),
        ([from], [Sort::Pen]) => pen(agent, from, to.as_deref()),
        (_, sorts) if sorts.contains(&Sort::Pen) => {
            Err("a .pen file is a design of its own, so bring in one at a time".to_owned())
        }
        (_, sorts) => pictures(agent, &from, sorts, to, args),
    }
}

fn pen(agent: &Agent, from: &FilePath, to: Option<&FilePath>) -> Answer<Reply> {
    let brought = agent
        .desk()
        .bring_in(from, to, agent.author())
        .map_err(|error| error.to_string())?;
    let mut reply = Reply::text(format!("Made {}.", brought.design.path().display()));
    let path = |path: &PathBuf| path.display().to_string();
    reply.list("Its libraries:", brought.libraries.iter().map(path));
    reply.list(
        "These libraries were there already, and stay as they are:",
        brought.kept.iter().map(path),
    );
    let notes = &brought.report.notes;
    reply.list("What came out different:", notes.iter().take(MOST));
    if notes.len() > MOST {
        reply.say(&format!("… and {} more", notes.len() - MOST));
    }
    reply.say("");
    overview(agent, &brought.design, &mut reply);
    Ok(reply)
}

/// Puts SVGs and pictures into a design the way a snippet does.
fn pictures(
    agent: &Agent,
    from: &[PathBuf],
    sorts: &[Sort],
    to: Option<PathBuf>,
    args: &mut Args,
) -> Answer<Reply> {
    let file = args.text(&["file", "design"])?;
    let into = args.text(&["into", "parent", "layer", "page"])?;
    let is_flat = match args.text(&["as"])?.as_deref() {
        None | Some("layers") => false,
        Some("picture" | "image") => true,
        Some(other) => return Err(format!("`as` is layers or picture, not `{other}`")),
    };
    let mut keys = JsonMap::new();
    for (name, own) in [("x", "x"), ("y", "y"), ("w", "width"), ("h", "height")] {
        let number = args.number(&[name, own])?;
        keys.extend(number.map(|number| (name.to_owned(), json!(number))));
    }
    let design = match (file, to) {
        (Some(file), None) => agent.open(&file)?,
        (Some(_), Some(_)) => {
            return Err("use `file` to put it into a design, or `to` for a new one".to_owned());
        }
        (None, to) => create(agent, &to.unwrap_or_else(|| from[0].with_extension("zob")))?,
    };
    let into = json!(into);
    let lines = from.iter().zip(sorts).map(|(path, sort)| {
        let who = if *sort == Sort::Svg && !is_flat {
            "svg"
        } else {
            "picture"
        };
        let (path, keys) = (json!(path), json!(keys));
        format!("insert({into}, {who}({path}, {keys}));")
    });
    let code: String = lines.collect();
    let name = from[0].file_name().unwrap_or_default().to_string_lossy();
    let what = match from.len() {
        1 => format!("Imported {name}"),
        many => format!("Imported {name} and {} more", many - 1),
    };
    let work =
        [("code", code), ("what", what)].map(|(key, own)| (key.to_owned(), Json::String(own)));
    let mut reply = Reply::text(format!("In {}:", design.path().display()));
    let work = &mut Args::new(work.into_iter().collect());
    let made = edit::carry_out(agent, &design, work)?.reply;
    reply.is_error = made.is_error;
    if made.is_error {
        return Ok(made);
    }
    reply.say(&made.words());
    Ok(reply)
}

fn create(agent: &Agent, path: &FilePath) -> Answer<Design> {
    let made = agent.desk().engine().create(path, None, agent.author());
    made.map_err(|error| error.to_string())
}
