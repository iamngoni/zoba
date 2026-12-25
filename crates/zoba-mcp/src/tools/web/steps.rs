//
//  Zoba
//  steps.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What an agent does on a page, one thing after the other.

use std::{fmt, path::Path, thread, time::Duration};

use serde_json::{Value as Json, json};
use zoba_file::JsonMap;
use zoba_web::{Button, CantBrowse, Combo, Found, Page};

use crate::{
    args::{Answer, Args, short},
    pages::shown_at,
};

/// How long something may take to be there that a step is about.
const TO_COME: Duration = Duration::from_secs(4);

/// The same when a step does nothing but wait for it.
const TO_WAIT: Duration = Duration::from_secs(20);

/// How long a page may take that a step goes to.
const TO_GO: Duration = Duration::from_secs(25);

/// How long a page gets to show what became of something small.
const A_MOMENT: Duration = Duration::from_millis(300);

/// The most letters of what a script gives.
const LONGEST: usize = 8_000;

/// The names of the keys that say what a step is about, when its name is given
/// by itself.
const ABOUT: [&str; 12] = [
    "on", "what", "target", "selector", "element", "at", "coordinate", "to", "url", "text",
    "value", "key",
];

/// A kind of step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Verb {
    Go,
    Back,
    Forward,
    Reload,
    Click,
    Double,
    Right,
    Fill,
    Write,
    Press,
    Scroll,
    Hover,
    Drag,
    Wait,
    Run,
    Command,
}

/// Every kind with the names for it. The first is the one agents are told.
const VERBS: [(Verb, &[&str]); 16] = [
    (Verb::Go, &["go", "goto", "navigate", "open", "url"]),
    (Verb::Back, &["back", "goBack"]),
    (Verb::Forward, &["forward", "goForward"]),
    (Verb::Reload, &["reload", "refresh"]),
    (Verb::Click, &["click", "tap"]),
    (Verb::Double, &["doubleClick", "dblclick", "double_click"]),
    (Verb::Right, &["rightClick", "contextClick", "right_click"]),
    (Verb::Fill, &["fill", "select", "choose"]),
    (Verb::Drag, &["drag"]),
    (Verb::Press, &["press", "key", "keys"]),
    (Verb::Scroll, &["scroll", "scrollTo"]),
    (Verb::Hover, &["hover", "move"]),
    (Verb::Wait, &["wait", "waitFor", "wait_for"]),
    (Verb::Run, &["run", "evaluate", "eval", "js", "script"]),
    (Verb::Command, &["cdp", "command", "method"]),
    (Verb::Write, &["type", "write"]),
];

impl Verb {
    fn of(name: &str) -> Option<Self> {
        let is_it = |own: &&str| own.eq_ignore_ascii_case(name.trim());
        let found = VERBS.iter().find(|(_, names)| names.iter().any(|own| is_it(&own)));
        found.map(|(verb, _)| *verb)
    }

    const fn is_alone(self) -> bool {
        matches!(self, Self::Back | Self::Forward | Self::Reload)
    }
}

/// Something on a page.
#[derive(Clone, Debug, PartialEq)]
enum Spot {
    /// What fits a selector, or some words.
    What(String),
    /// A place on what is seen.
    At(f64, f64),
}

impl Spot {
    fn read(json: &Json) -> Answer<Self> {
        let point = |x: &Json, y: &Json| Some(Self::At(x.as_f64()?, y.as_f64()?));
        let own = match json {
            Json::String(words) if !words.trim().is_empty() => Some(Self::What(words.clone())),
            Json::Array(both) if both.len() == 2 => point(&both[0], &both[1]),
            Json::Object(map) => point(&map["x"], &map["y"]),
            _ => None,
        };
        own.ok_or_else(|| {
            format!(
                "{} is no place on the page. That is a selector, words that are on it, or [x, y]",
                short(json)
            )
        })
    }
}

impl fmt::Display for Spot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::What(what) => write!(f, "`{what}`"),
            Self::At(x, y) => write!(f, "{x}, {y}"),
        }
    }
}

/// One thing to do on a page.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Step {
    Go(String),
    Turn { is_back: bool },
    Reload,
    Click { on: Spot, button: Button, times: u8 },
    Fill { field: String, with: String },
    Write { text: String, into: Option<Spot> },
    Press { keys: String, combo: Combo },
    Scroll(Json),
    Hover(Spot),
    Drag { from: Spot, to: Spot },
    Pause(Duration),
    Await(String),
    Run(String),
    Command { method: String, params: Json },
}

impl fmt::Display for Step {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Go(to) => write!(f, "go to `{to}`"),
            Self::Turn { is_back: true } => f.write_str("back"),
            Self::Turn { is_back: false } => f.write_str("forward"),
            Self::Reload => f.write_str("reload"),
            Self::Click { on, .. } => write!(f, "click {on}"),
            Self::Fill { field, .. } => write!(f, "fill `{field}`"),
            Self::Write { text, .. } => write!(f, "type {}", short(&json!(text))),
            Self::Press { keys, .. } => write!(f, "press {keys}"),
            Self::Scroll(to) => write!(f, "scroll to {to}"),
            Self::Hover(on) => write!(f, "hover {on}"),
            Self::Drag { from, to } => write!(f, "drag {from} to {to}"),
            Self::Pause(most) => write!(f, "wait {} ms", most.as_millis()),
            Self::Await(what) => write!(f, "wait for `{what}`"),
            Self::Run(script) => write!(f, "run {}", short(&json!(script))),
            Self::Command { method, .. } => f.write_str(method),
        }
    }
}

/// Text, however it was given.
fn words(json: &Json) -> Option<String> {
    match json {
        Json::String(own) => Some(own.clone()),
        Json::Number(own) => Some(own.to_string()),
        Json::Bool(own) => Some(own.to_string()),
        _ => None,
    }
}

fn unknown(what: &str) -> String {
    let names: Vec<&str> = VERBS.iter().map(|(_, names)| names[0]).collect();
    format!("{what} is no step. There are {}", names.join(", "))
}

impl Step {
    /// Takes the steps somebody gives: a list, or only one. `notes` gets what
    /// means nothing in them.
    pub fn take(args: &mut Args, notes: &mut Vec<String>) -> Answer<Vec<Self>> {
        let all = match args.take_whole(&["do", "steps", "actions"]) {
            None => return Ok(Vec::new()),
            Some(Json::Array(all)) => all,
            Some(one) => vec![one],
        };
        let is_one = all.len() == 1;
        let mut steps = Vec::new();
        for (nth, json) in all.iter().enumerate() {
            let which = |why: &str| {
                if is_one {
                    format!("`do`: {why}")
                } else {
                    format!("`do`, step {}: {why}", nth + 1)
                }
            };
            let (own, left) = Self::read(json).map_err(|why| which(&why))?;
            steps.extend(own);
            notes.extend(left.iter().map(|name| which(&format!("`{name}` does nothing here"))));
        }
        Ok(steps)
    }

    /// Reads one, which can stand for several. Gives the names of what means
    /// nothing in it, too.
    fn read(json: &Json) -> Answer<(Vec<Self>, Vec<String>)> {
        let map = match json {
            Json::String(name) => {
                let verb = Verb::of(name).filter(|verb| verb.is_alone());
                let verb = verb.ok_or_else(|| unknown(&short(json)))?;
                return Ok((Self::with(verb, &Json::Null, &mut Args::new(JsonMap::new()))?, Vec::new()));
            }
            Json::Object(map) => map.clone(),
            _ => return Err(unknown(&short(json))),
        };
        // `{"action": "click", "selector": ".buy"}` is `{"click": ".buy"}`.
        let is_named = |name: &&str| {
            let own = map.get(*name).and_then(Json::as_str).and_then(Verb::of);
            own.is_some() && (*name == "action" || ABOUT.iter().any(|key| map.contains_key(*key)))
        };
        let name = ["action", "type"].into_iter().find(is_named);
        let mut args = Args::new(map.clone());
        let (verb, about) = if let Some(name) = name {
            let verb = args.text(&[name])?.as_deref().and_then(Verb::of);
            (verb, args.take(&ABOUT))
        } else {
            let found = VERBS.iter().find_map(|(verb, names)| Some((*verb, args.take(names)?)));
            found.map_or((None, None), |(verb, about)| (Some(verb), Some(about)))
        };
        let verb = verb.ok_or_else(|| unknown(&short(json)))?;
        let steps = Self::with(verb, &about.unwrap_or_default(), &mut args)?;
        let left = args.left().into_iter().map(ToOwned::to_owned).collect();
        Ok((steps, left))
    }

    fn with(verb: Verb, about: &Json, args: &mut Args) -> Answer<Vec<Self>> {
        let need = |what: &str| words(about).ok_or_else(|| format!("it takes {what}"));
        let step = match verb {
            Verb::Go => Self::Go(need("an address")?),
            Verb::Back => Self::Turn { is_back: true },
            Verb::Forward => Self::Turn { is_back: false },
            Verb::Reload => Self::Reload,
            Verb::Click | Verb::Double | Verb::Right => {
                let is_right = args.text(&["button"])?.is_some_and(|own| own == "right");
                let button = if is_right || verb == Verb::Right {
                    Button::Right
                } else {
                    Button::Left
                };
                let times = args.count(&["times", "count", "clickCount"])?;
                let usual = if verb == Verb::Double { 2 } else { 1 };
                Self::Click {
                    on: Spot::read(about)?,
                    button,
                    times: times.map_or(usual, |own| u8::try_from(own.clamp(1, 3)).unwrap_or(1)),
                }
            }
            Verb::Fill => return Self::fill(about, args),
            Verb::Write => {
                let into = args.take(&["into", "in", "on", "selector", "field"]);
                Self::Write {
                    text: need("the words to type")?,
                    into: into.as_ref().map(Spot::read).transpose()?,
                }
            }
            Verb::Press => return Self::press(about),
            Verb::Scroll => Self::Scroll(match about {
                Json::String(own) => own.trim().parse::<f64>().map_or_else(|_| about.clone(), |own| json!(own)),
                Json::Number(_) => about.clone(),
                _ => return Err("it takes units, `top`, `bottom`, or what to scroll to".to_owned()),
            }),
            Verb::Hover => Self::Hover(Spot::read(about)?),
            Verb::Drag => {
                let to = args.take(&["to", "onto", "into"]);
                let to = to.ok_or("it also takes `to`: where to drop it")?;
                Self::Drag {
                    from: Spot::read(about)?,
                    to: Spot::read(&to)?,
                }
            }
            Verb::Wait => {
                let own = need("milliseconds, or what to wait for")?;
                own.trim().parse::<f64>().map_or_else(
                    |_| Self::Await(own.clone()),
                    |ms| Self::Pause(Duration::try_from_secs_f64(ms / 1_000.0).unwrap_or_default()),
                )
            }
            Verb::Run => Self::Run(need("JavaScript")?),
            Verb::Command => Self::Command {
                method: need("the name of a DevTools command")?,
                params: args.map(&["params", "with", "args"])?.map_or_else(|| json!({}), Json::Object),
            },
        };
        Ok(vec![step])
    }

    /// `{"fill": "#name", "with": "Ada"}`, or several as `{"fill": {"#name":
    /// "Ada"}}`.
    fn fill(about: &Json, args: &mut Args) -> Answer<Vec<Self>> {
        let one = |field: &str, with: &Json| {
            let with = words(with).ok_or_else(|| {
                format!("`{field}` can be filled with words, not {}", short(with))
            })?;
            Ok(Self::Fill {
                field: field.to_owned(),
                with,
            })
        };
        if let Json::Object(all) = about {
            return all.iter().map(|(field, with)| one(field, with)).collect();
        }
        let field = words(about).ok_or("it takes a field, by a selector or its label")?;
        let with = args.take(&["with", "value", "text", "option"]);
        let with = with.ok_or("it also takes `with`: what to put in")?;
        Ok(vec![one(&field, &with)?])
    }

    fn press(about: &Json) -> Answer<Vec<Self>> {
        let one = |own: &Json| {
            let keys = words(own).ok_or("it takes keys, such as enter or cmd+a")?;
            let combo = Combo::read(&keys).map_err(|key| {
                format!("there is no key `{key}`. To write words, use `type`")
            })?;
            Ok(Self::Press { keys, combo })
        };
        match about {
            Json::Array(all) => all.iter().map(one).collect(),
            own => Ok(vec![one(own)?]),
        }
    }

    /// Does it, and says what came of it. Files it names are in `folder`.
    pub fn act(&self, page: &Page, folder: &Path, left: Duration) -> Answer<String> {
        let before = page.address();
        let mut line = self.done(page, folder, left)?;
        let now = page.address();
        if now != before && !matches!(self, Self::Go(_)) {
            line.push_str(". That went to ");
            line.push_str(&now);
        }
        Ok(line)
    }

    fn done(&self, page: &Page, folder: &Path, left: Duration) -> Answer<String> {
        let line = match self {
            Self::Go(to) => {
                let address = next(page, to, folder)?;
                page.go(&address, left.min(TO_GO)).map_err(said)?;
                format!("Went to {}", page.address())
            }
            Self::Turn { is_back } => {
                let way = if *is_back { "back" } else { "forward" };
                if !page.turn(*is_back).map_err(said)? {
                    return Err(format!("there is no page to go {way} to"));
                }
                format!("Went {way}")
            }
            Self::Reload => {
                page.reload().map_err(said)?;
                "Loaded it again".to_owned()
            }
            Self::Click { on, button, times } => {
                let what = click(page, on, (*button, *times), left)?;
                match (button, times) {
                    (Button::Right, _) => format!("Clicked {what} with the right button"),
                    (_, 1) => format!("Clicked {what}"),
                    (_, times) => format!("Clicked {what} {times} times"),
                }
            }
            Self::Fill { field, with } => {
                page.await_it(field, left.min(TO_COME)).map_err(said)?;
                let found = page.fill(field, with).map_err(said)?;
                format!("Filled {} with {}", called(&found), short(&json!(with)))
            }
            Self::Write { text, into } => {
                if let Some(on) = into {
                    click(page, on, (Button::Left, 1), left)?;
                    // After what is there.
                    if let Ok(end) = Combo::read("end") {
                        page.press(&end).map_err(said)?;
                    }
                }
                page.write(text).map_err(said)?;
                page.settle(A_MOMENT).map_err(said)?;
                format!("Typed {}", short(&json!(text)))
            }
            Self::Press { keys, combo } => {
                page.press(combo).map_err(said)?;
                format!("Pressed {keys}")
            }
            Self::Scroll(to) => {
                if let Some(what) = to.as_str().filter(|own| !["top", "bottom"].contains(own)) {
                    page.await_it(what, left.min(TO_COME)).map_err(said)?;
                }
                let (top, most) = page.scroll(to).map_err(said)?;
                format!("Scrolled to {} of {}", near(top), near(most))
            }
            Self::Hover(on) => {
                let (at, what) = place(page, on, true, left)?;
                page.move_to(at).map_err(said)?;
                page.settle(A_MOMENT).map_err(said)?;
                format!("The mouse is on {what}")
            }
            Self::Drag { from, to } => {
                let (start, what) = place(page, from, true, left)?;
                let (end, onto) = place(page, to, false, left)?;
                page.drag(start, end).map_err(said)?;
                format!("Dragged {what} to {onto}")
            }
            Self::Pause(most) => {
                let most = (*most).min(TO_WAIT).min(left);
                thread::sleep(most);
                format!("Waited {} ms", most.as_millis())
            }
            Self::Await(what) => {
                let found = page.await_it(what, left.min(TO_WAIT)).map_err(said)?;
                page.settle(A_MOMENT).map_err(said)?;
                format!("There is {}", called(&found))
            }
            Self::Run(script) => {
                let given = page.run_for(script, left).map_err(said)?;
                format!("Ran it: {}", told(&given))
            }
            Self::Command { method, params } => {
                let given = page.command_for(method, params.clone(), left).map_err(said)?;
                format!("{method}: {}", told(&given))
            }
        };
        Ok(line)
    }
}

pub(super) fn said(error: CantBrowse) -> String {
    error.to_string()
}

/// A length without the digits that nobody needs.
pub(super) fn near(own: f64) -> f64 {
    (own * 10.0).round() / 10.0 + 0.0
}

/// What something found is, and whether it is the only one.
fn called(found: &Found) -> String {
    match found.others {
        0 => found.name.clone(),
        more => format!("{} (the first of {} that fit)", found.name, more + 1),
    }
}

/// What a script or a command gave.
fn told(given: &Json) -> String {
    let text = match given {
        Json::Null => return "nothing".to_owned(),
        Json::String(own) => own.clone(),
        other => other.to_string(),
    };
    cut(&text, LONGEST)
}

/// The start of a text that is too long.
pub(super) fn cut(text: &str, most: usize) -> String {
    match text.char_indices().nth(most) {
        None => text.to_owned(),
        Some((end, _)) => format!(
            "{}… and {} more letters",
            &text[..end],
            text[end..].chars().count()
        ),
    }
}

/// Where something is, once it is there, and what it is.
fn place(page: &Page, on: &Spot, comes: bool, left: Duration) -> Answer<((f64, f64), String)> {
    match on {
        Spot::At(x, y) => Ok(((*x, *y), on.to_string())),
        Spot::What(what) => {
            page.await_it(what, left.min(TO_COME)).map_err(said)?;
            let found = page.find(what, comes).map_err(said)?;
            Ok((found.at, called(&found)))
        }
    }
}

fn click(page: &Page, on: &Spot, (button, times): (Button, u8), left: Duration) -> Answer<String> {
    match on {
        Spot::At(x, y) => {
            page.click_at((*x, *y), button, times).map_err(said)?;
            Ok(on.to_string())
        }
        Spot::What(what) => {
            page.await_it(what, left.min(TO_COME)).map_err(said)?;
            let found = page.click(what, button, times).map_err(said)?;
            Ok(called(&found))
        }
    }
}

/// The address somebody means, who may mean another page of the site that is
/// open.
pub(super) fn next(page: &Page, to: &str, folder: &Path) -> Answer<String> {
    let to = to.trim();
    let is_part = to.starts_with(['?', '#']);
    let is_there = is_part || to.starts_with('/') && page.address().starts_with("http");
    if is_there && !Path::new(to).exists() {
        let script = format!("new URL({}, location.href).href", json!(to));
        let own = page.within(&script, TO_COME).map_err(said)?;
        if let Some(own) = own.as_str() {
            return Ok(own.to_owned());
        }
    }
    shown_at(to, folder).ok_or_else(|| {
        format!(
            "`{to}` isn't an address that can be opened. Give one such as https://example.com, \
             localhost:3000, or a file"
        )
    })
}

#[cfg(test)]
#[path = "steps_tests.rs"]
mod tests;
