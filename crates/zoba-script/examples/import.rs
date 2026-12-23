//
//  Zoba
//  import.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Brings in a design from Pen and draws some of it, to check by eye.
//!
//! `cargo run -p zoba-script --example import -- design.pen out fonts [scale] [id…]`
//!
//! `out` gets the new file and a picture of each node named by the ID it has
//! in Pen, or of everything on the pages when none is. `fonts` is a folder to
//! keep Google's fonts in.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a tool for whoever works on Zoba"
)]

use std::{
    env,
    fmt::Write as _,
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use zoba_doc::{Document, Node, Resolver, Shape};
use zoba_draw::{Artist, Format, Look, Shot, Stock, encode};
use zoba_file::Id;
use zoba_fonts::Library;
use zoba_pen::{Beside, import};
use zoba_script::{ScriptNoteKind, Scripted, Scripts};

/// The ID a node has once it is here.
fn new_id(id: &str) -> Id {
    let tail = &"00000pen"[id.len().min(8)..];
    format!("{id}{tail}")
        .parse()
        .unwrap_or_else(|_| Id::from_hash(id))
}

fn find(node: &Node, id: Id) -> Option<&Node> {
    if node.path.last() == id {
        return Some(node);
    }
    node.children.iter().find_map(|child| find(child, id))
}

/// Everything on the pages, laid out, and whatever is wrong with it.
fn lay_out(doc: &Document, artist: &mut Artist, scripts: &Scripts) -> (Vec<Node>, Vec<String>) {
    let mut resolver = Resolver::new(doc);
    let tops: Vec<Id> = doc
        .pages()
        .iter()
        .flat_map(|page| doc.children(&page.id.into()).to_vec())
        .collect();
    let mut nodes: Vec<Node> = tops.iter().filter_map(|id| resolver.resolve(*id)).collect();
    scripts.draw_ahead(&nodes);
    let mut ruler = Scripted::new(artist, scripts);
    for node in &mut nodes {
        zoba_layout::place(node, &mut ruler);
    }
    let said = ruler.notes.iter().map(|note| match &note.kind {
        ScriptNoteKind::Broken(error) => format!("{} draws nothing: {error}", note.path),
        ScriptNoteKind::Odd(what) => format!("{}: {what}", note.path),
        ScriptNoteKind::Wrote(line) => format!("{} wrote: {line}", note.path),
    });
    let troubles = resolver.troubles.iter();
    let troubles = troubles.map(|trouble| format!("{}: {}", trouble.path, trouble.kind));
    (nodes, troubles.chain(said).collect())
}

/// Where every text layer is, so its words can be compared one by one.
fn texts(node: &Node, x: f64, y: f64, lines: &mut String) {
    if let Shape::Text(words) = &node.shape {
        let first = &words.runs[0].style;
        let what = format!(
            "{} | {} {} {:?} {:?}",
            words.text(),
            first.size,
            first.weight,
            first.line_height,
            words.align
        );
        let what = what.replace('"', "'").replace(['\n', '\\'], " ");
        let place = [x, y, node.rect.w, node.rect.h];
        writeln!(
            lines,
            "{{\"box\": {place:?}, \"font\": \"{}\", \"what\": \"{what}\"}}",
            first.font
        )
        .unwrap();
    }
    for child in &node.children {
        texts(child, x + child.rect.x, y + child.rect.y, lines);
    }
}

/// Shows where everything in a layer is.
fn tree(node: &Node, depth: usize) {
    let rect = node.rect;
    let shape = format!("{:?}", node.shape);
    println!(
        "  {:indent$}{} {} {} {} {} {}",
        "",
        node.name,
        rect.x,
        rect.y,
        rect.w,
        rect.h,
        shape.chars().take(60).collect::<String>(),
        indent = depth * 2
    );
    for child in &node.children {
        tree(child, depth + 1);
    }
}

fn main() {
    let mut args = env::args().skip(1);
    let from = PathBuf::from(args.next().expect("a .pen file"));
    let out = PathBuf::from(args.next().expect("a folder for what comes out"));
    let fonts = PathBuf::from(args.next().expect("a folder of fonts"));
    let scale = args.next().map_or(1.0, |scale| scale.parse().unwrap());
    let ids: Vec<String> = args.collect();
    fs::create_dir_all(&out).unwrap();

    let library = Library::open(fonts);
    let stock = Stock {
        fonts: library.fonts().clone(),
        ..Stock::default()
    };
    let mut artist = Artist::new(&stock);
    let scripts = Scripts::default();
    let name = from.file_stem().unwrap().to_string_lossy().into_owned();
    let bytes = fs::read(&from).unwrap();
    let start = Instant::now();
    let folder = Beside(from.parent().unwrap_or(Path::new(".")).to_owned());
    let mut made = import(&name, &bytes, &folder, &mut artist).unwrap();
    // Laying it all out asks for the fonts it is set in.
    lay_out(
        &Document::from_file(made.file.clone()),
        &mut artist,
        &scripts,
    );
    if !stock.fonts.coming().is_empty() {
        println!("  fetching {}", stock.fonts.coming().join(", "));
        assert!(stock.fonts.wait(Duration::from_mins(3)), "no fonts");
        made = import(&name, &bytes, &folder, &mut artist).unwrap();
    }
    println!("{name}: brought in, {:?}", start.elapsed());
    for note in &made.report.notes {
        println!("  {note}");
    }
    let written = zoba_file::write(&made.file);
    fs::write(out.join(format!("{name}.zob")), &written).unwrap();
    let again = zoba_file::read(&written).unwrap();
    for problem in again.problems.iter().take(5) {
        println!("  line {}: {}", problem.line, problem.what);
    }

    let start = Instant::now();
    let doc = Document::from_file(again.file);
    if let Err(broken) = doc.check() {
        println!("  broken: {}", broken.0);
    }
    let (nodes, troubles) = lay_out(&doc, &mut artist, &Scripts::default());
    println!(
        "  {} on the pages, resolved and laid out in {:?}",
        nodes.len(),
        start.elapsed()
    );
    for trouble in troubles.iter().take(10) {
        println!("  {trouble}");
    }

    let shown: Vec<(String, &Node)> = if ids.is_empty() {
        nodes
            .iter()
            .map(|node| (node.path.to_string(), node))
            .collect()
    } else {
        ids.iter()
            .filter_map(|id| {
                let found = nodes.iter().find_map(|node| find(node, new_id(id)));
                if found.is_none() {
                    println!("  no {id}");
                }
                Some((id.clone(), found?))
            })
            .collect()
    };
    if let Ok(id) = env::var("TREE") {
        let id = new_id(&id);
        if let Some(node) = nodes.iter().find_map(|node| find(node, id)) {
            tree(node, 0);
        }
    }
    for (id, node) in shown {
        let start = Instant::now();
        let shot = Shot {
            area: node.rect,
            scale,
            background: None,
        };
        match artist.picture(&[node], &shot, &Look::default()) {
            Ok(picture) => {
                let png = encode(&picture, Format::Png).unwrap();
                fs::write(out.join(format!("{id}.png")), png).unwrap();
                let mut lines = String::new();
                texts(node, 0.0, 0.0, &mut lines);
                fs::write(out.join(format!("{id}.texts")), lines).unwrap();
                println!("  {id} in {:?}", start.elapsed());
            }
            Err(error) => println!("  {id}: {error}"),
        }
    }
    let missing = stock.fonts.missing();
    if !missing.is_empty() {
        println!("  no font called {}", missing.join(", "));
    }
}
