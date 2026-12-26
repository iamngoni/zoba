//
//  Zoba
//  import.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Lets an agent bring in what was made elsewhere: designs made with Pen, web
//! pages, SVGs and pictures.

use std::{
    path::{Path as FilePath, PathBuf},
    thread::{self, ScopedJoinHandle},
};

use serde_json::json;
use zoba_engine::{Design, EngineError};
use zoba_file::JsonMap;
use zoba_html::Layers;
use zoba_web::address_of;

use super::{Run, Tool, edit, read::overview};
use crate::{
    Agent, Desk, Reply, WebPage,
    args::{Answer, Args},
    easel::is_address,
    html::is_html,
    name_of,
    snippet::Stash,
};

/// The most notes about what came out different.
const MOST: usize = 30;

/// How many pages are read at once.
const AT_ONCE: usize = 4;

pub(super) const TOOL: Tool = Tool {
    name: "import",
    title: "Bring in a file or a web page",
    about: "\
Brings in what was made elsewhere. A web page becomes layers that can be edited, with its \
layouts, texts, icons and pictures: an address, an HTML file, or HTML that you write in `html`. \
Zoba opens it in a browser that nobody sees, as somebody who isn't signed in, and that takes up to \
a minute. A .pen file becomes a .zob design with its pages, components, variables, pictures, \
scripts and shaders. An SVG becomes shapes, gradients, shadows, masks and text. A picture (PNG, \
JPEG, WebP, GIF, HEIC, TIFF, AVIF) becomes a layer that shows it. With `file`, all but .pen files \
go into that design, on the page the user sees or `into` a layer. Without it there is a new design \
next to the file, or in your project, or at `to`. What you bring in stays as it is. In `edit`, \
html(…), svg(…) and picture(…) do the same.",
    takes: r#"{
  "type": "object",
  "properties": {
    "from": {"description": "The file, or the address of a web page such as stripe.com or localhost:3000, or a list of them", "anyOf": [{"type": "string"}, {"type": "array", "items": {"type": "string"}}]},
    "html": {"type": "string", "description": "HTML to turn into layers, instead of `from`: a whole page, or a piece such as <div style=…>. Files it names are looked for in your project"},
    "part": {"type": "string", "description": "Only this part of a web page, as a CSS selector such as header or #pricing"},
    "device": {"type": "string", "enum": ["desktop", "tablet", "tablet-landscape", "phone", "phone-landscape"], "description": "What a web page is seen on. desktop without this"},
    "dark": {"type": "boolean", "description": "Whether to ask a web page for its dark look"},
    "file": {"type": "string", "description": "The design it goes into"},
    "into": {"type": "string", "description": "The layer or page there to put it in"},
    "x": {"type": "number", "description": "Where in there. On a page without x and y, it goes where there is room"},
    "y": {"type": "number", "description": "How far down"},
    "w": {"type": "number", "description": "How wide it should be. For a web page that is how wide its window is, such as 402. Without w and h it is as large as it says"},
    "h": {"type": "number", "description": "How high it should be, or the window of a web page"},
    "name": {"type": "string", "description": "What to call the layer"},
    "as": {"type": "string", "enum": ["layers", "picture"], "description": "For an SVG. layers without this"},
    "to": {"type": "string", "description": "The .zob file to make"}
  }
}"#,
    only_reads: false,
    run: Run::Alone(run),
};

/// What something is.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Sort {
    Pen,
    Page,
    Svg,
    Picture,
}

impl Sort {
    /// What a file is, by its name.
    fn of(path: &FilePath) -> Option<Self> {
        let ending = path.extension().unwrap_or_default().to_string_lossy();
        Some(match &*ending.to_lowercase() {
            "pen" => Self::Pen,
            "html" | "htm" | "xhtml" => Self::Page,
            "svg" | "svgz" => Self::Svg,
            "png" | "jpg" | "jpeg" | "webp" | "gif" | "heic" | "heif" | "avif" | "tif" | "tiff"
            | "bmp" | "ico" | "psd" => Self::Picture,
            _ => return None,
        })
    }
}

/// The address of what some words mean on the web, such as `stripe.com`.
/// `None` when they mean something on this computer. `folder` is where files
/// are that they name.
#[must_use]
pub fn on_the_web(words: &str, folder: &FilePath) -> Option<String> {
    let is_far = |own: &str| is_address(own) || own.starts_with("data:");
    let words = words.trim();
    if is_far(words) {
        return Some(words.to_owned());
    }
    // A name alone that ends like a file is one, even if it isn't there.
    let path = FilePath::new(words);
    let is_file = Sort::of(path).is_some() || path.extension().is_some_and(|own| own == "zob");
    if is_file && !words.contains('/') {
        return None;
    }
    // This looks for files, too.
    address_of(words, folder).filter(|own| is_far(own))
}

/// Something to bring in.
#[derive(Clone, Debug)]
struct Brought {
    /// A path, an address, or HTML itself.
    text: String,
    sort: Sort,
    /// What it is called, for people.
    name: String,
    /// Where a new design goes that is made of it.
    beside: PathBuf,
}

impl Brought {
    fn of(agent: &Agent, text: &str) -> Answer<Self> {
        if is_html(text) {
            return Ok(Self::html(agent, text.to_owned()));
        }
        let text = text.trim();
        if let Some(address) = on_the_web(text, agent.folder()) {
            return Ok(Self::far(agent, address));
        }
        // What comes after these is a place on a page, unless a file is called
        // so.
        let end = text.find(['?', '#']).unwrap_or(text.len());
        let (path, rest) = match agent.place(text) {
            path if path.exists() => (path, ""),
            _ => (agent.place(&text[..end]), &text[end..]),
        };
        if path.extension().is_some_and(|ending| ending == "zob") {
            return Err(format!(
                "{} is a design of Zoba's already. Use it with its path as `file`",
                path.display()
            ));
        }
        let is_site = || path.join("index.html").is_file().then_some(Sort::Page);
        let sort = Sort::of(&path)
            .or_else(is_site)
            .ok_or_else(|| format!("{text} isn't a .pen file, a web page, an SVG or a picture"))?;
        let name = path.file_name().unwrap_or_default();
        Ok(Self {
            text: format!("{}{rest}", path.display()),
            sort,
            name: name.to_string_lossy().into_owned(),
            beside: path.with_extension("zob"),
        })
    }

    /// What is somewhere on the web.
    fn far(agent: &Agent, address: String) -> Self {
        let end = address.find(['?', '#']).unwrap_or(address.len());
        let (_, own) = address[..end].split_once("://").unwrap_or_default();
        // The end of a site's name isn't the ending of a file.
        let (_, own) = own.split_once('/').unwrap_or_default();
        let file = FilePath::new(own.rsplit('/').next().unwrap_or_default());
        let sort = Sort::of(file).filter(|own| *own != Sort::Pen);
        let sort = sort.unwrap_or(Sort::Page);
        let (name, beside) = if sort == Sort::Page {
            let name = name_of(&address);
            let beside = agent.folder().join(&name).with_added_extension("zob");
            (name, beside)
        } else {
            let beside = agent.folder().join(file).with_extension("zob");
            (file.to_string_lossy().into_owned(), beside)
        };
        Self {
            text: address,
            sort,
            name,
            beside,
        }
    }

    /// HTML that somebody wrote.
    fn html(agent: &Agent, text: String) -> Self {
        Self {
            text,
            sort: Sort::Page,
            name: "HTML".to_owned(),
            beside: agent.folder().join("page.zob"),
        }
    }
}

fn run(agent: &Agent, args: &mut Args) -> Answer<Reply> {
    let html = args.text(&["html"])?;
    let from = args.list(&["from", "path", "files", "url", "svg", "picture"])?;
    let from = from.iter().map(|from| Brought::of(agent, from));
    let mut from = from.collect::<Answer<Vec<_>>>()?;
    from.extend(html.map(|html| Brought::html(agent, html)));
    let to = args.text(&["to", "output"])?.map(|to| agent.place(&to));
    let is_pen = |from: &Brought| from.sort == Sort::Pen;
    match from.as_slice() {
        [] => Err("`from` is missing: the file or web page to bring in".to_owned()),
        [only] if is_pen(only) => pen(agent, FilePath::new(&only.text), to.as_deref()),
        all if all.iter().any(is_pen) => {
            Err("a .pen file is a design of its own, so bring in one at a time".to_owned())
        }
        _ => layers(agent, from, to, args),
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

/// Where things go: into a design that is there, or a new one.
enum Goal {
    There(Design),
    New(PathBuf),
}

impl Goal {
    fn of(
        agent: &Agent,
        file: Option<String>,
        to: Option<PathBuf>,
        first: &Brought,
    ) -> Answer<Self> {
        match (file, to) {
            (Some(file), None) => agent.open(&file).map(Self::There),
            (Some(_), Some(_)) => {
                Err("use `file` to put it into a design, or `to` for a new one".to_owned())
            }
            (None, to) => {
                let mut path = to.unwrap_or_else(|| first.beside.clone());
                if path.extension().is_none_or(|ending| ending != "zob") {
                    path.add_extension("zob");
                }
                // Better now than after a page was read.
                if path.exists() {
                    return Err(EngineError::Taken(path).to_string());
                }
                Ok(Self::New(path))
            }
        }
    }

    fn design(self, agent: &Agent) -> Answer<Design> {
        match self {
            Self::There(design) => Ok(design),
            Self::New(path) => {
                let made = agent.desk().engine().create(&path, None, agent.author());
                made.map_err(|error| error.to_string())
            }
        }
    }
}

/// Turns pages into layers, some of them at once.
fn turned(desk: &Desk, pages: &[WebPage]) -> Vec<Answer<Layers>> {
    let turn = |page| desk.layers(page).map_err(|error| error.to_string());
    let some = pages.chunks(AT_ONCE).flat_map(|some| {
        thread::scope(|scope| {
            let going = some.iter().map(|page| scope.spawn(move || turn(page)));
            let going: Vec<_> = going.collect();
            let done = going.into_iter().map(ScopedJoinHandle::join);
            let failed = |_| Err("Zoba failed at reading the page".to_owned());
            done.map(|own| own.unwrap_or_else(failed))
                .collect::<Vec<_>>()
        })
    });
    some.collect()
}

/// Puts all of it into a design the way a snippet does.
fn layers(
    agent: &Agent,
    mut from: Vec<Brought>,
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
    let name = args.text(&["name"])?;
    keys.extend(name.map(|name| ("name".to_owned(), json!(name))));
    let mut seen = args.rest();
    seen.extend(["w", "h"].into_iter().filter_map(|side| {
        let own = keys.get(side)?;
        Some((side.to_owned(), own.clone()))
    }));
    let wanted = WebPage::take(String::new(), agent.folder(), &mut seen)?;
    *args = Args::new(seen);
    let goal = Goal::of(agent, file, to, &from[0])?;
    let is_gone = |own: &&Brought| {
        own.sort != Sort::Page && !is_address(&own.text) && !FilePath::new(&own.text).exists()
    };
    if let Some(gone) = from.iter().find(is_gone) {
        let name = &gone.text;
        return Err(format!("{name} can't be read: there is no such file"));
    }

    // Reading pages takes a while, and nobody at the design waits for it.
    let pages: Vec<WebPage> = from
        .iter()
        .filter(|own| own.sort == Sort::Page)
        .map(|own| WebPage {
            from: own.text.clone(),
            ..wanted.clone()
        })
        .collect();
    let mut made = turned(agent.desk(), &pages).into_iter();
    let (mut given, mut lost) = (Vec::new(), Vec::new());
    from.retain(|own| {
        if own.sort != Sort::Page {
            return true;
        }
        match made.next() {
            Some(Ok(mut layers)) => {
                if pages.len() > 1 {
                    let notes = layers.notes.iter_mut();
                    notes.for_each(|note| *note = format!("{}: {note}", own.name));
                }
                given.push(layers);
                true
            }
            Some(Err(why)) => {
                lost.push(why);
                false
            }
            None => false,
        }
    });
    let Some(first) = from.first() else {
        return Err(lost.join("\n"));
    };

    let design = goal.design(agent)?;
    let into = json!(into);
    let mut at = 0..;
    let lines = from.iter().map(|own| {
        let mut keys = keys.clone();
        let call = match own.sort {
            Sort::Page => {
                keys.retain(|key, _| key != "w" && key != "h");
                format!("__given({}", at.next().unwrap_or_default())
            }
            Sort::Svg if !is_flat => format!("svg({}", json!(own.text)),
            _ => format!("picture({}", json!(own.text)),
        };
        format!("insert({into}, {call}, {}));", json!(keys))
    });
    let code: String = lines.collect();
    let what = match from.len() {
        1 => format!("Imported {}", first.name),
        many => format!("Imported {} and {} more", first.name, many - 1),
    };
    // Somebody else's page is the way it is.
    let is_own = |own: &Brought| own.sort != Sort::Page || is_html(&own.text);
    let work = JsonMap::from_iter([
        ("code".to_owned(), json!(code)),
        ("what".to_owned(), json!(what)),
        ("check".to_owned(), json!(from.iter().all(is_own))),
    ]);
    let mut reply = Reply::text(format!("In {}:", design.path().display()));
    let stash = Stash::with(given);
    let made = edit::carry_out_with(agent, &design, &mut Args::new(work), stash)?.reply;
    reply.is_error = made.is_error;
    if made.is_error {
        return Ok(made);
    }
    reply.say(&made.words());
    reply.list("These couldn't be brought in:", lost);
    Ok(reply)
}

#[cfg(test)]
#[path = "import_tests.rs"]
mod tests;
