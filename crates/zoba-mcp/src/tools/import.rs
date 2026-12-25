//
//  Zoba
//  import.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Lets an agent bring in what was made elsewhere: designs made with Pen,
//! HTML, SVGs and pictures.

use std::path::{Path as FilePath, PathBuf};

use serde_json::json;
use zoba_engine::Design;
use zoba_file::JsonMap;

use super::{Run, Tool, edit, read::overview};
use crate::{
    Agent, Reply,
    args::{Answer, Args},
    easel::is_address,
    html::is_html,
};

/// The most notes about what came out different.
const MOST: usize = 30;

pub(super) const TOOL: Tool = Tool {
    name: "import",
    title: "Bring in a file",
    about: "\
Brings in what was made elsewhere. A .pen file becomes a .zob design with its pages, components, \
variables, pictures, scripts and shaders. HTML becomes layers that can be edited, with layouts, \
texts, icons and pictures: a file, the address of a page, or HTML that you write in `html`. An SVG \
becomes shapes, gradients, shadows, masks and text. A picture (PNG, JPEG, WebP, GIF, HEIC, TIFF, \
AVIF) becomes a layer that shows it. With `file`, all but .pen files go into that design, on the \
page the user sees or `into` a layer. Without it there is a new design next to the file, or at \
`to`. What you bring in stays as it is. In `edit`, html(…), svg(…) and picture(…) do the same.",
    takes: r#"{
  "type": "object",
  "properties": {
    "from": {"description": "The file or the address of a page, or a list of them", "anyOf": [{"type": "string"}, {"type": "array", "items": {"type": "string"}}]},
    "html": {"type": "string", "description": "HTML to turn into layers, instead of `from`: a whole page, or a piece such as <div style=…>. Files it names are looked for in your project"},
    "file": {"type": "string", "description": "The design it goes into"},
    "into": {"type": "string", "description": "The layer or page there to put it in"},
    "x": {"type": "number", "description": "Where in there. On a page without x and y, it goes where there is room"},
    "y": {"type": "number", "description": "How far down"},
    "w": {"type": "number", "description": "How wide it should be. For HTML that is how wide its window is, such as 402. Without w and h it is as large as it says"},
    "h": {"type": "number", "description": "How high it should be"},
    "device": {"type": "string", "enum": ["desktop", "tablet", "tablet-landscape", "phone", "phone-landscape"], "description": "What HTML is seen on. desktop without this"},
    "name": {"type": "string", "description": "What to call the layer"},
    "as": {"type": "string", "enum": ["layers", "picture"], "description": "For an SVG. layers without this"},
    "to": {"type": "string", "description": "The .zob file to make"}
  }
}"#,
    only_reads: false,
    run: Run::Alone(run),
};

/// What something is, by its name.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Sort {
    Pen,
    Html,
    Svg,
    Picture,
}

/// Something to bring in.
#[derive(Clone, Debug)]
struct Brought {
    /// A path, an address, or HTML itself.
    text: String,
    /// Where it is on this computer. What isn't there gets a place in the
    /// project.
    path: PathBuf,
    sort: Sort,
}

impl Brought {
    fn of(agent: &Agent, text: &str) -> Answer<Self> {
        let is_far = is_address(text);
        let path = if is_far {
            // Without what is asked for there, the name says what it is.
            let end = text.find(['?', '#']).unwrap_or(text.len());
            let (_, path) = text[..end].split_once("://").unwrap_or_default();
            agent
                .folder()
                .join(path.trim_matches('/').replace('/', " "))
        } else {
            agent.place(text)
        };
        let ending = path.extension().unwrap_or_default().to_string_lossy();
        let sort = match &*ending.to_lowercase() {
            "pen" if !is_far => Sort::Pen,
            "svg" | "svgz" => Sort::Svg,
            "png" | "jpg" | "jpeg" | "webp" | "gif" | "heic" | "heif" | "avif" | "tif" | "tiff"
            | "bmp" | "ico" | "psd" => Sort::Picture,
            _ if is_far => Sort::Html,
            "html" | "htm" | "xhtml" => Sort::Html,
            "zob" => {
                return Err(format!(
                    "{} is a design of Zoba's already. Use it with its path as `file`",
                    path.display()
                ));
            }
            _ => {
                return Err(format!(
                    "{} isn't a .pen file, HTML, an SVG or a picture",
                    path.display()
                ));
            }
        };
        Ok(Self {
            text: text.to_owned(),
            path,
            sort,
        })
    }

    /// HTML that somebody wrote.
    fn html(agent: &Agent, text: String) -> Self {
        Self {
            text,
            path: agent.folder().join("page"),
            sort: Sort::Html,
        }
    }

    /// What it is called, for people.
    fn name(&self) -> String {
        if is_html(&self.text) {
            return "HTML".to_owned();
        }
        let name = self.path.file_name().unwrap_or_default();
        name.to_string_lossy().into_owned()
    }
}

fn run(agent: &Agent, args: &mut Args) -> Answer<Reply> {
    let html = args.text(&["html"])?;
    let from = args.list(&["from", "path", "files", "svg", "picture", "url"])?;
    let from = from.iter().map(|from| match is_html(from) {
        true => Ok(Brought::html(agent, from.clone())),
        false => Brought::of(agent, from),
    });
    let mut from = from.collect::<Answer<Vec<_>>>()?;
    from.extend(html.map(|html| Brought::html(agent, html)));
    let to = args.text(&["to", "output"])?.map(|to| agent.place(&to));
    let is_pen = |from: &Brought| from.sort == Sort::Pen;
    match from.as_slice() {
        [] => Err("`from` is missing: the file to bring in, or `html` with HTML itself".to_owned()),
        [only] if is_pen(only) => pen(agent, &only.path, to.as_deref()),
        all if all.iter().any(is_pen) => {
            Err("a .pen file is a design of its own, so bring in one at a time".to_owned())
        }
        all => layers(agent, all, to, args),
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

/// Puts all of it into a design the way a snippet does.
fn layers(agent: &Agent, from: &[Brought], to: Option<PathBuf>, args: &mut Args) -> Answer<Reply> {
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
    let name = args.text(&["name"])?;
    keys.extend(name.map(|name| ("name".to_owned(), json!(name))));
    let device = args.text(&["device"])?;
    let design = match (file, to) {
        (Some(file), None) => agent.open(&file)?,
        (Some(_), Some(_)) => {
            return Err("use `file` to put it into a design, or `to` for a new one".to_owned());
        }
        (None, to) => create(agent, &to.unwrap_or_else(|| beside(&from[0])))?,
    };
    let into = json!(into);
    let lines = from.iter().map(|from| {
        let mut keys = keys.clone();
        let who = match from.sort {
            Sort::Html => {
                let device = device
                    .as_ref()
                    .map(|name| ("device".to_owned(), json!(name)));
                keys.extend(device);
                "html"
            }
            Sort::Svg if !is_flat => "svg",
            _ => "picture",
        };
        let (text, keys) = (json!(from.text), json!(keys));
        format!("insert({into}, {who}({text}, {keys}));")
    });
    let code: String = lines.collect();
    let name = from[0].name();
    let what = match from.len() {
        1 => format!("Imported {name}"),
        many => format!("Imported {name} and {} more", many - 1),
    };
    // Somebody else's page is the way it is.
    let is_own = |from: &Brought| from.sort != Sort::Html || is_html(&from.text);
    let work = JsonMap::from_iter([
        ("code".to_owned(), json!(code)),
        ("what".to_owned(), json!(what)),
        ("check".to_owned(), json!(from.iter().all(is_own))),
    ]);
    let mut reply = Reply::text(format!("In {}:", design.path().display()));
    let made = edit::carry_out(agent, &design, &mut Args::new(work))?.reply;
    reply.is_error = made.is_error;
    if made.is_error {
        return Ok(made);
    }
    reply.say(&made.words());
    Ok(reply)
}

/// Where a new design goes that something is brought into.
fn beside(from: &Brought) -> PathBuf {
    // The name of a site has dots in it that aren't an ending.
    match from.sort {
        Sort::Html if is_address(&from.text) => from.path.with_added_extension("zob"),
        _ => from.path.with_extension("zob"),
    }
}

fn create(agent: &Agent, path: &FilePath) -> Answer<Design> {
    let made = agent.desk().engine().create(path, None, agent.author());
    made.map_err(|error| error.to_string())
}
