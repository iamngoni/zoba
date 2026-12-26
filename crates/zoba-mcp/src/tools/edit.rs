//
//  Zoba
//  edit.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Lets an agent change a design with a snippet of JavaScript.

use std::{collections::HashSet, mem, sync::Arc, time::Duration};

use serde_json::Value as Json;
use zoba_doc::{Delta, Document};
use zoba_engine::{Design, Done, NotMade, Stopped};
use zoba_file::{AssetId, Id, Layer, Path};
use zoba_script::{ScriptErrorKind, ScriptNoteKind};
use zoba_view::{Finding, View, Views, Weight};

use super::{Run, Tool, count, fresh};
use crate::{
    Agent, Order, Reply,
    args::{Answer, Args},
    desk::{Surroundings, lock},
    export,
    news::told,
    snippet::{Bench, Errand, Hands, Stash, Work, line_of},
};

/// The most new layers whose names and IDs are given.
const NAMED: usize = 70;

/// The most mistakes and warnings that are told at once.
const TOLD: usize = 10;

/// The most things that are told that aren't in layers as on their page.
const NOTED: usize = 20;

/// The most things that are told that may be meant the way they are.
const DOUBTED: usize = 3;

/// How long to wait for fonts before looking for mistakes.
const PATIENCE: Duration = Duration::from_secs(3);

pub(super) const TOOL: Tool = Tool {
    name: "edit",
    title: "Change a design",
    about: include_str!("edit.txt"),
    takes: r#"{
  "type": "object",
  "required": ["file"],
  "properties": {
    "file": {"type": "string", "description": "The design: a path to a .zob file, or the name of one that is open"},
    "code": {"type": "string", "description": "The JavaScript to run"},
    "what": {"type": "string", "description": "What it does, in a few words the user will see, such as \"Adding the Bills screen\""},
    "fix": {
      "type": "object",
      "description": "Runs a snippet that failed again with small changes, instead of `code`",
      "required": ["changes"],
      "properties": {
        "edit": {"type": "number", "description": "The number the failed snippet was given. The last one without this"},
        "changes": {"type": "array", "items": {"type": "object", "required": ["find", "replace"], "properties": {"find": {"type": "string"}, "replace": {"type": "string"}, "all": {"type": "boolean"}}}}
      }
    },
    "check": {"type": "boolean", "description": "Whether to look for mistakes afterwards. true without this"}
  }
}"#,
    only_reads: false,
    run: Run::OnDesign(run),
};

/// What went wrong in a snippet.
struct Failed {
    message: String,
    line: Option<usize>,
    log: Vec<String>,
    /// Whether everything that earlier snippets kept is gone.
    has_lost_all: bool,
}

impl From<String> for Failed {
    fn from(message: String) -> Self {
        Self {
            message,
            line: None,
            log: Vec::new(),
            has_lost_all: false,
        }
    }
}

/// What came of a snippet that worked.
struct Ended {
    from: Document,
    work: Work,
    result: Option<Json>,
    log: Vec<String>,
    odd: Option<String>,
}

/// What a snippet led to.
#[derive(Default)]
pub(super) struct Edited {
    pub reply: Reply,
    /// The stand-ins for pictures that are on their way.
    pub coming: Vec<AssetId>,
}

impl From<Reply> for Edited {
    fn from(reply: Reply) -> Self {
        Self {
            reply,
            coming: Vec::new(),
        }
    }
}

fn run(agent: &Agent, design: &Design, args: &mut Args) -> Answer<Reply> {
    carry_out(agent, design, args).map(|edited| edited.reply)
}

/// Runs the snippet somebody gives.
pub(super) fn carry_out(agent: &Agent, design: &Design, args: &mut Args) -> Answer<Edited> {
    carry_out_with(agent, design, args, Stash::default())
}

/// The same for one that puts in layers that are ready.
pub(super) fn carry_out_with(
    agent: &Agent,
    design: &Design,
    args: &mut Args,
    mut stash: Stash,
) -> Answer<Edited> {
    let what = args.text(&["what", "intent", "reason", "description", "title"])?;
    let is_checked = args.flag(&["check"])?;
    let bench = agent.bench(design);
    let mut bench = lock(&bench);
    let code = code(&bench, args)?;
    let around = agent.desk().surroundings(design);
    let snippet = (&*code, what.as_deref(), &mut stash);
    let done = attempt(agent, design, &mut bench, snippet, &around);
    let (done, mut ended) = match done {
        (Ok(done), Some(ended)) => (done, ended),
        (Err(NotMade::Failed(failed)), _) => {
            return Ok(mistake(&mut bench, code, &failed).into());
        }
        (Err(NotMade::Stopped(stopped)), _) => {
            return Ok(refusal(&mut bench, code, &stopped).into());
        }
        (Ok(_), None) => return Err("the snippet didn't run".to_owned()),
    };
    bench.keep();
    drop(bench);
    let mut edited = Edited::default();
    let reply = &mut edited.reply;
    said(&ended, reply);
    changed(&done, &ended, reply);
    if let Some(made) = &done.made {
        let errands = mem::take(&mut ended.work.errands);
        edited.coming = send(agent, design, made.note.revision, errands, reply);
    }
    match export::write(&ended.work.exports) {
        Ok(written) => reply.list("Written:", written),
        Err(error) => reply.say(&format!("Not written: {error}")),
    }
    let notes = &ended.work.notes;
    reply.list("What came out different:", notes.iter().take(NOTED));
    if notes.len() > NOTED {
        reply.say(&format!("… and {} more", notes.len() - NOTED));
    }
    let warnings = &ended.work.warnings;
    reply.list("Take note:", warnings.iter().take(TOLD));
    if warnings.len() > TOLD {
        reply.say(&format!("… and {} more", warnings.len() - TOLD));
    }
    if let Some(made) = &done.made {
        let (views, delta) = (agent.desk().views(design), &ended.work.delta);
        let tops = touched(&views, &ended.from, &done.now.doc, delta);
        design.work(agent.author(), tops.clone(), &made.note.what);
        // Somebody else's page is the way it is.
        if is_checked.unwrap_or(!ended.work.has_others) {
            checked(&views, &around, &ended.from, &done.now.doc, &tops, reply);
        }
    }
    if let Some(news) = &done.news {
        reply.list("Changed by others since you last looked:", told(news));
    }
    if reply.parts.is_empty() {
        reply.say("Done. Nothing was changed, printed or returned.");
    }
    reply.parts.extend(ended.work.shown.parts);
    Ok(edited)
}

/// Runs a snippet on the design as it is now. The design only changes when all
/// of it works.
fn attempt(
    agent: &Agent,
    design: &Design,
    bench: &mut Bench,
    (code, what, stash): (&str, Option<&str>, &mut Stash),
    around: &Surroundings,
) -> (Result<Done, NotMade<Failed>>, Option<Ended>) {
    let views = agent.desk().views(design);
    let folder = design.path().parent().map(ToOwned::to_owned);
    let mut ended = None;
    let done = design.edit_as(agent.author(), |now| -> Result<_, Failed> {
        let mut hands = Hands::new(
            agent,
            &now.doc,
            views.branch(),
            around,
            folder.clone().unwrap_or_default(),
            design.selection(),
            stash,
        );
        let ran = bench.run(code, &mut hands).map_err(|error| Failed {
            has_lost_all: true,
            ..error.to_string().into()
        })?;
        let result = ran.result.map_err(|error| Failed {
            has_lost_all: matches!(
                error.kind,
                ScriptErrorKind::Time | ScriptErrorKind::Memory | ScriptErrorKind::Engine
            ),
            message: error.message,
            line: error.line,
            log: ran.log.clone(),
        })?;
        let work = hands.finish()?;
        let label: Arc<str> = what
            .map_or_else(|| label(&now.doc, &work), ToOwned::to_owned)
            .into();
        let doc = work.doc.clone();
        // Whoever prints says by that what is worth seeing. And the layers
        // that were made are listed anyway.
        let is_worth_it = |result: &Json| ran.log.is_empty() && !is_made(result, &work.delta);
        let result = result.filter(|result| !ran.is_last || is_worth_it(result));
        ended = Some(Ended {
            from: now.doc.clone(),
            work,
            result,
            log: ran.log,
            odd: ran.odd,
        });
        Ok((doc, label))
    });
    (done, ended)
}

/// Has the pictures made that a snippet wants, and says how long that takes.
/// Gives their stand-ins.
fn send(
    agent: &Agent,
    design: &Design,
    revision: u64,
    errands: Vec<Errand>,
    reply: &mut Reply,
) -> Vec<AssetId> {
    let mut coming = Vec::new();
    let mut lines = Vec::new();
    for errand in errands {
        let wish = &errand.wish;
        let titles = (0..errand.stand_ins.len()).map(|it| wish.title(it));
        let titles = titles.collect::<Vec<_>>().join(", ");
        lines.push(format!("{titles}: {}", wish.takes()));
        coming.extend(errand.stand_ins.iter().map(|(id, _)| id.clone()));
        agent.desk().order(Order {
            design: design.clone(),
            by: agent.author().clone(),
            part_of: Some(revision),
            wish: errand.wish,
            stand_ins: errand.stand_ins,
            on: errand.on,
            is_loose: errand.is_loose,
        });
    }
    let is_any = !lines.is_empty();
    reply.list("On their way:", lines);
    if is_any {
        reply.say(
            "Each takes its place by itself, and until then a stand-in is there. Go on meanwhile. \
             The next answers about this design say how they turned out.",
        );
    }
    coming
}

/// Whether this is only the ID of a layer that was made, or a list of them.
fn is_made(result: &Json, delta: &Delta) -> bool {
    let is_new = |json: &Json| {
        let id = json.as_str().and_then(|id| id.parse::<Id>().ok());
        id.is_some_and(|id| {
            let mut layers = delta.layers();
            layers.any(|(own, change)| own == id && change.before.is_none())
        })
    };
    match result {
        Json::Array(all) => !all.is_empty() && all.iter().all(is_new),
        one => is_new(one),
    }
}

/// The snippet to run, or an earlier one with changes.
fn code(bench: &Bench, args: &mut Args) -> Answer<String> {
    let fix = args.map(&["fix"])?;
    // As Pen has it.
    let number = args.count(&["editId"])?;
    let edits = args.take_whole(&["edits"]);
    let code = args.text(&["code", "js", "javascript", "script", "snippet"])?;
    if let Some(fix) = fix {
        let mut fix = Args::new(fix);
        let number = fix.count(&["edit", "editId", "id"])?;
        let changes = fix.take_whole(&["changes", "edits"]);
        return bench.mended(number, &changes.unwrap_or(Json::Array(Vec::new())));
    }
    if number.is_some() || edits.is_some() {
        return bench.mended(number, &edits.unwrap_or(Json::Array(Vec::new())));
    }
    let code = code.ok_or_else(|| {
        "`code` is missing: the JavaScript to run, such as \
         insert({type: \"frame\", name: \"Home\", w: 402, h: 874})"
            .to_owned()
    })?;
    // Some agents write code the way they do in a chat.
    let bare = code.trim();
    let bare = bare.strip_prefix("```").and_then(|rest| {
        let (_, rest) = rest.split_once('\n')?;
        rest.trim_end().strip_suffix("```")
    });
    Ok(bare.map_or_else(|| code.clone(), ToOwned::to_owned))
}

/// What a snippet does, when the agent doesn't say.
fn label(before: &Document, work: &Work) -> String {
    let tally = Tally::of(before, &work.doc, &work.delta);
    // What it wants says more than the names of layers that were there.
    if let Some(errand) = work.errands.first().filter(|_| tally.made.is_empty()) {
        let more = match work.errands.len() - 1 {
            0 => String::new(),
            many => format!(" and {}", count(many, "more picture")),
        };
        return format!("Asked for {}{more}", errand.wish.title(0));
    }
    let first = tally.made.first().map(|id| (&work.doc, *id));
    let first = first.or_else(|| tally.changed.first().map(|id| (&work.doc, *id)));
    let first = first.or_else(|| tally.removed.first().map(|id| (before, *id)));
    let verb = if !tally.made.is_empty() {
        "Made"
    } else if !tally.changed.is_empty() {
        "Changed"
    } else if !tally.removed.is_empty() {
        "Removed"
    } else {
        return "Changed the design".to_owned();
    };
    let name = first.and_then(|(doc, id)| {
        let layer = doc.layer(id)?;
        doc.title(layer)
            .map(|title| title.chars().take(40).collect::<String>())
    });
    let all = tally.made.len() + tally.changed.len() + tally.removed.len();
    match (name, all) {
        (Some(name), 1) => format!("{verb} \"{name}\""),
        (Some(name), all) => format!("{verb} \"{name}\" and {} more", all - 1),
        (None, all) => format!("{verb} {}", count(all, "layer")),
    }
}

/// What was made, changed and removed, without what is in something that was
/// made or removed.
#[derive(Debug, Default)]
struct Tally {
    made: Vec<Id>,
    changed: Vec<Id>,
    removed: Vec<Id>,
    /// How many layers were made, with everything in them.
    all_made: usize,
    all_removed: usize,
}

impl Tally {
    fn of(before: &Document, after: &Document, delta: &Delta) -> Self {
        let mut tally = Self::default();
        let is_inside = |doc: &Document, other: &Document, layer: &Layer| {
            let parent = layer.parent.first();
            doc.layer(parent).is_some() && other.layer(parent).is_none()
        };
        for (id, change) in delta.layers() {
            match (&change.before, &change.after) {
                (None, Some(layer)) => {
                    tally.all_made += 1;
                    if !is_inside(after, before, layer) {
                        tally.made.push(id);
                    }
                }
                (Some(layer), None) => {
                    tally.all_removed += 1;
                    if !is_inside(before, after, layer) {
                        tally.removed.push(id);
                    }
                }
                _ => tally.changed.push(id),
            }
        }
        // The order they are drawn in says more than that of their IDs.
        let mut order = Vec::new();
        for page in after.pages() {
            after.walk(&page.id.into(), &mut |layer, _| {
                order.push(layer.id);
                true
            });
        }
        let in_order = |ids: &[Id]| -> Vec<Id> {
            let wanted: HashSet<Id> = ids.iter().copied().collect();
            let there = order.iter().filter(|id| wanted.contains(id));
            there.copied().collect()
        };
        tally.made = in_order(&tally.made);
        tally.changed = in_order(&tally.changed);
        tally
    }
}

/// What the snippet printed and returned.
fn said(ended: &Ended, reply: &mut Reply) {
    for line in &ended.log {
        reply.say(line);
    }
    match &ended.result {
        None | Some(Json::Null) => {}
        Some(Json::String(text)) => reply.say(text),
        Some(result) => reply.say(&result.to_string()),
    }
    if let Some(odd) = &ended.odd {
        reply.say(&format!("Take note: in what it returned, {odd}"));
    }
}

/// What is different now.
fn changed(done: &Done, ended: &Ended, reply: &mut Reply) {
    let Some(made) = &done.made else { return };
    let after = &ended.work.doc;
    let tally = Tally::of(&ended.from, after, &ended.work.delta);
    let mut parts = Vec::new();
    if tally.all_made > 0 {
        parts.push(format!("made {}", count(tally.all_made, "layer")));
    }
    if !tally.changed.is_empty() {
        parts.push(format!("changed {}", tally.changed.len()));
    }
    if tally.all_removed > 0 {
        parts.push(format!("removed {}", tally.all_removed));
    }
    let what = if parts.is_empty() {
        "Done".to_owned()
    } else {
        let line = parts.join(", ");
        let mut letters = line.chars();
        let first = letters.next().map(|first| first.to_uppercase().to_string());
        format!("{}{}", first.unwrap_or_default(), letters.as_str())
    };
    reply.say(&format!("{what}. This is version {}.", made.note.revision));
    // Each is named, and what is in it as far as there is room for all.
    let tops = tally.made.len().min(NAMED);
    let mut left = NAMED;
    for (id, others) in tally.made.iter().zip((0..tops).rev()) {
        let share = left / (others + 1);
        let mut own = share;
        reply.say(&format!("- {}", named(after, *id, &mut own)));
        left -= share - own;
    }
    if tally.made.len() > tops {
        reply.say("… and more. `read` lists them");
    }
}

/// A new layer with the ones in it that have names, so that an agent can find
/// them again.
fn named(doc: &Document, id: Id, left: &mut usize) -> String {
    let parent = doc.layer(id).map(|layer| doc.called(&layer.parent));
    let parent = parent.map_or_default(|parent| format!(" in {parent}"));
    *left = left.saturating_sub(1);
    let mut all = Vec::new();
    doc.walk_in(id, &mut |layer, depth| {
        if layer.get(zoba_file::Key::Name).is_some() {
            all.push((depth, format!("{} {}", layer.name(), layer.id)));
        }
        true
    });
    // Of too many, the outer ones say most about what there is.
    let mut depths: Vec<(usize, usize)> = all.iter().map(|own| own.0).zip(0..).collect();
    depths.sort_unstable();
    let told: HashSet<usize> = depths.iter().take(*left).map(|own| own.1).collect();
    let lost = all.len() - told.len();
    *left -= told.len();
    let told = all.into_iter().zip(0..).filter(|(_, at)| told.contains(at));
    let mut inside: Vec<String> = told.map(|((_, name), _)| name).collect();
    if lost > 0 {
        inside.push(format!("and {lost} more"));
    }
    let line = format!("{}{parent}", doc.called(&id.into()));
    if inside.is_empty() {
        line
    } else {
        format!("{line}: {}", inside.join(", "))
    }
}

/// The layers on pages that may look different now.
fn touched(views: &Views, before: &Document, after: &Document, delta: &Delta) -> Vec<Id> {
    let touched = delta.touched(before, after);
    let is_shared = touched.everything
        || !touched.vars.is_empty()
        || !touched.assets.is_empty()
        || touched.layers.iter().any(|id| {
            let own = |doc: &Document| doc.layer(*id).is_some_and(|layer| layer.is_component());
            own(before) || own(after)
        });
    let pages = after.pages().iter();
    let tops = pages.flat_map(|page| after.children(&page.id.into()));
    if !is_shared {
        return tops
            .filter(|id| touched.tops.contains(id))
            .copied()
            .collect();
    }
    let tops: Vec<Id> = tops.copied().collect();
    let laid = views.of(after).tops(&tops);
    let matters = laid.iter().filter(|top| {
        let id = top.node.path.first();
        touched.matters_to(id, &top.used)
    });
    matters.map(|top| top.node.path.first()).collect()
}

/// What script layers print while they draw, but for what is known.
fn printed(view: &View, tops: &[Id], known: &[(Path, String)]) -> Vec<(Path, String)> {
    let laid = view.tops(tops);
    let notes = laid.iter().flat_map(|top| &top.notes);
    let lines = notes.filter_map(|note| match &note.kind {
        ScriptNoteKind::Wrote(line) => Some((note.path.clone(), line.clone())),
        _ => None,
    });
    lines.filter(|line| !known.contains(line)).collect()
}

/// Looks for mistakes that weren't there before.
fn checked(
    views: &Views,
    around: &Surroundings,
    before: &Document,
    after: &Document,
    tops: &[Id],
    reply: &mut Reply,
) {
    let look = around.look();
    // The old version first, so that the new one is what is remembered.
    let old = views.branch().of(before);
    let known = old.check(tops, &look);
    let view = views.settled(after, tops, PATIENCE);
    let found = view.check(tops, &look);
    let printed = printed(&view, tops, &printed(&old, tops, &[]));
    let lines = printed.iter().take(TOLD);
    reply.list(
        "Scripts printed:",
        lines.map(|(path, line)| format!("{}: {line}", after.called(path))),
    );
    let new = fresh(&known, found);
    let (sure, maybe): (Vec<&Finding>, Vec<&Finding>) = new
        .iter()
        .partition(|finding| finding.weight() != Weight::Maybe);
    reply.list("This looks wrong now:", sure.iter().take(TOLD));
    if sure.len() > TOLD {
        reply.say(&format!(
            "… and {} more. `check` lists them all",
            sure.len() - TOLD
        ));
    }
    reply.list(
        "This may be wrong, or meant that way:",
        maybe.iter().take(DOUBTED),
    );
    if maybe.len() > DOUBTED {
        reply.say(&format!(
            "… and {} more like that. `check` lists them all",
            maybe.len() - DOUBTED
        ));
    }
}

/// Says why a snippet didn't work, and how to try again.
fn mistake(bench: &mut Bench, code: String, failed: &Failed) -> Reply {
    let mut reply = Reply::error(match failed.line {
        Some(line) => format!("Line {line}: {}", failed.message),
        None => failed.message.clone(),
    });
    let line = failed.line.and_then(|line| line_of(&code, line));
    reply.say(&line.unwrap_or_default());
    let number = bench.failed(code);
    reply.say(&format!(
        "Nothing was changed. To run it again with a small change, use \
         `fix: {{edit: {number}, changes: [{{find, replace}}]}}` instead of `code`."
    ));
    if failed.has_lost_all {
        reply.say("What earlier snippets kept in globals is gone too.");
    }
    reply.list("It printed:", &failed.log);
    reply
}

/// Says whose work a snippet would have undone.
fn refusal(bench: &mut Bench, code: String, stopped: &Stopped) -> Reply {
    let mut reply = match stopped {
        Stopped::Stale => Reply::error(
            "Nothing was changed, because others kept changing the same things meanwhile.",
        ),
        Stopped::Refused(refused) => {
            let mut reply = Reply::error("Nothing was changed, because it would undo this:");
            for clash in refused.clashes.iter().take(TOLD) {
                reply.say(&format!("- {clash}"));
            }
            if refused.clashes.len() > TOLD {
                reply.say(&format!("… and {} more", refused.clashes.len() - TOLD));
            }
            if let Some(news) = &refused.news {
                reply.list("Changed by others since you last looked:", told(news));
            }
            reply
        }
    };
    let number = bench.failed(code);
    reply.say(&format!(
        "Look at what is there now. If your change still makes sense, \
         `fix: {{edit: {number}, changes: []}}` runs it again as it is."
    ));
    reply
}
