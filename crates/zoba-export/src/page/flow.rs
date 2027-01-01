//
//  Zoba
//  flow.rs
//
//  Created by Ngonidzashe Mangudya on 02/01/2027.
//  Copyright (c) 2027 Codecraft Solutions.
//

//! A page of the design as one web page that somebody can click through. All
//! screens are in it, and so is every variant that a click can show. A small
//! script shows them one at a time.

use std::{
    collections::{HashMap, HashSet},
    fmt::Write as _,
    sync::Arc,
};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use zoba_doc::{Node, expand};
use zoba_draw::Look;
use zoba_file::{Go, Id, Motion, Path, Theme};
use zoba_view::{Laid, NoPicture, View, Views, turn};

use super::{
    Writer,
    element::{Element, Inside},
    sheet::{Rules, block, reset},
    style::{Style, px},
    vars::Vars,
    whole::{Faces, Head, hoist, indented, main_font, themes},
};
use crate::{
    CantMake,
    files::title,
    vars::{
        Tokens,
        css::{Flavour, Sheet},
    },
};

/// The attribute that says which layer an element is, while the page is made.
pub(super) const LAYER: &str = "data-layer";

/// The most variants that clicks can show of one use.
const MOST_STATES: usize = 16;

/// The most of them on a whole page. Each is drawn again with all it holds.
const MOST_TURNS: usize = 400;

const JOURNEY: &str = include_str!("flow/journey.js");
const PLAYER: &str = include_str!("flow/player.js");
const STYLES: &str = include_str!("flow/player.css");

/// A page to click through, in one piece.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Flow {
    pub text: String,
    /// How many screens are in it.
    pub count: usize,
    /// What isn't quite as it is in the design.
    pub notes: Vec<String>,
}

/// The uses in a screen that clicks change, each with all it can show.
type Turns = HashMap<Path, States>;

/// All that a use can show.
#[derive(Default)]
struct States {
    all: Vec<State>,
    /// Which of them it is after some clicks.
    known: Vec<(Option<Theme>, usize)>,
}

/// A use the way some clicks have left it.
struct State {
    /// What those have made of it. `None` is how it is in the design.
    theme: Option<Theme>,
    /// The design with it like that.
    view: Arc<View>,
    /// The uses in it that change too.
    turns: Turns,
}

/// A screen that is part of the page.
struct Screen {
    id: Id,
    /// The page of the design it is on.
    page: Id,
    /// Whether it is one of those that come one after another.
    is_in_order: bool,
    turns: Turns,
}

/// Something in a use that shows another variant of it.
struct Turner {
    link: Path,
    user: Path,
    to: Theme,
}

fn turners(laid: &Laid) -> Vec<Turner> {
    let links = laid.links().into_iter();
    let turner = |link: zoba_view::Link| match &*link.go {
        Go::Show(to) => Some(Turner {
            user: laid.use_around(&link.path)?,
            link: link.path.clone(),
            to: to.clone(),
        }),
        _ => None,
    };
    links.filter_map(turner).collect()
}

/// Whether a part of a screen is in another one.
fn is_in(laid: &Laid, path: &Path, holder: &Path) -> bool {
    path != holder && laid.line(path).iter().any(|own| own.node.path == *holder)
}

/// Finds out what clicks can make of a page.
struct Finder<'v> {
    views: Views,
    real: &'v View,
    left: usize,
    /// The screens that links lead to.
    leads: Vec<Id>,
    /// Whether something was left out because there was too much of it.
    is_cut: bool,
}

impl Finder<'_> {
    /// The uses that change in a screen, or in what one of its uses holds.
    /// `turned` is what was done to the design for that.
    fn turns(&mut self, laid: &Laid, within: Option<&Path>, turned: &[(Path, Theme)]) -> Turns {
        let screens = laid.links().into_iter().filter_map(|link| link.go.screen());
        self.leads.extend(screens);
        let mut users: Vec<Path> = turners(laid).into_iter().map(|own| own.user).collect();
        users.retain(|user| within.is_none_or(|within| is_in(laid, user, within)));
        let all = users.clone();
        // What is in another use that changes is drawn with each state of that.
        users.retain(|user| !all.iter().any(|other| is_in(laid, user, other)));
        let mut seen = HashSet::new();
        users.retain(|user| seen.insert(user.clone()));
        let states = users.into_iter().map(|user| {
            let states = self.states(laid, &user, turned);
            (user, states)
        });
        states.collect()
    }

    /// Everything clicks can have a use show.
    fn states(&mut self, laid: &Laid, user: &Path, turned: &[(Path, Theme)]) -> States {
        let screen = laid.node.path.first();
        let mut all = States::default();
        let mut seen: Vec<Arc<Laid>> = Vec::new();
        let mut themes: Vec<Option<Theme>> = vec![None];
        let mut at = 0;
        while let Some(theme) = themes.get(at).cloned() {
            at += 1;
            let mut wanted = turned.to_vec();
            wanted.extend(theme.clone().map(|theme| (user.clone(), theme)));
            let count = wanted.len();
            let view = self.views.turned(self.real.doc(), &mut wanted);
            let Some(own) = view.top(screen).filter(|_| wanted.len() == count) else {
                // The component has no such variant any more.
                continue;
            };
            // Different clicks can lead to the same thing.
            let node = |laid: &Arc<Laid>| laid.find(user).map(|own| own.node.clone());
            let same = seen.iter().position(|other| node(other) == node(&own));
            all.known.push((theme.clone(), same.unwrap_or(seen.len())));
            if same.is_some() {
                continue;
            }
            for turner in turners(&own).iter().filter(|own| own.user == *user) {
                let next = turn(theme.as_ref(), &turner.to, turner.link == *user);
                if themes.contains(&next) {
                    continue;
                }
                if themes.len() >= MOST_STATES || self.left == 0 {
                    self.is_cut = true;
                    continue;
                }
                self.left -= 1;
                themes.push(next);
            }
            let turns = self.turns(&own, Some(user), &wanted);
            all.all.push(State { theme, view, turns });
            seen.push(own);
        }
        all
    }
}

/// The screens of the pages that some layers are on, and all that links in
/// them lead to. Says too whether something was left out.
fn screens(view: &View, layers: &[Path]) -> (Vec<Screen>, bool) {
    let doc = view.doc();
    let mut views = Views::new(view.studio());
    views.see_in(view.theme().clone());
    let mut finder = Finder {
        views,
        real: view,
        left: MOST_TURNS,
        leads: Vec::new(),
        is_cut: false,
    };
    let tops: Vec<Id> = layers
        .iter()
        .filter_map(|layer| doc.top_of(layer.first()))
        .collect();
    let mut pages: Vec<Id> = Vec::new();
    let mut waiting: Vec<Id> = Vec::new();
    for page in tops.iter().filter_map(|top| doc.page_of(*top)) {
        if !pages.contains(&page) {
            pages.push(page);
            waiting.extend(view.screens(page));
        }
    }
    // One that isn't among those that come one after another can still be
    // where somebody begins.
    if let [only] = tops[..] {
        waiting.push(only);
    }
    let mut found: Vec<Screen> = Vec::new();
    let mut seen = HashSet::new();
    let mut at = 0;
    while let Some(id) = waiting.get(at).copied() {
        at += 1;
        let (Some(page), Some(laid)) = (doc.page_of(id), view.top(id)) else {
            continue;
        };
        if !seen.insert(id) || !view.can_show(id) {
            continue;
        }
        let order = view.screens(page);
        let is_in_order = order.contains(&id);
        // From there, the next one is the next of that page.
        waiting.extend(order);
        let turns = finder.turns(&laid, None, &[]);
        waiting.append(&mut finder.leads);
        found.push(Screen {
            id,
            page,
            is_in_order,
            turns,
        });
    }
    // They are in the order one reads them, page by page.
    let mut pages: Vec<Id> = found.iter().map(|own| own.page).collect();
    let mut seen = HashSet::new();
    pages.retain(|page| seen.insert(*page));
    let order: Vec<Id> = pages.iter().flat_map(|page| view.screens(*page)).collect();
    let place = |id: Id| order.iter().position(|own| *own == id);
    found.sort_by_key(|own| place(own.id).unwrap_or(usize::MAX));
    (found, finder.is_cut)
}

/// Writes the pages that layers are on as one page to click through.
pub(crate) fn flow(
    view: &View,
    layers: &[Path],
    name: &str,
    look: &Look<'_>,
) -> Result<Flow, CantMake> {
    let (screens, is_cut) = screens(view, layers);
    let start = first(view, layers, &screens).ok_or(CantMake::NoScreens)?;
    view.studio().draw(|artist| {
        let sheet = Sheet::new(Tokens::new(view.doc()), Flavour::Plain);
        let mut writer = Writer::new(artist, *look, Vars::new(sheet));
        writer.says_layers = true;
        let mut root = Element::new("div", "flow");
        root.put("data-flow", "");
        root.put("data-start", start.as_str());
        let mut uses = 0;
        for screen in &screens {
            let element = writer.screen(view, screen, &mut uses)?;
            root.inside.push(Inside::Element(element));
        }
        root.change(&mut |element| element.attributes.retain(|(name, _)| name != LAYER));
        if is_cut {
            writer.note("There are more variants to click through than fit in a page, so some clicks do nothing".to_owned());
        }
        let text = writer.clickable(view, name, root);
        Ok(Flow {
            text,
            count: screens.len(),
            notes: writer.notes,
        })
    })
}

/// Where somebody begins: at the layer they chose, when that is one, or else
/// at the first screen.
fn first(view: &View, layers: &[Path], screens: &[Screen]) -> Option<Id> {
    let tops: HashSet<Id> = layers
        .iter()
        .filter_map(|layer| view.doc().top_of(layer.first()))
        .collect();
    let chosen = screens.iter().find(|own| tops.contains(&own.id));
    chosen.or_else(|| screens.first()).map(|own| own.id)
}

/// The attribute of an element, as far as it has one.
fn said<'e>(element: &'e Element, name: &str) -> Option<&'e str> {
    let mut all = element.attributes.iter();
    all.find(|(own, _)| own == name)
        .map(|(_, value)| value.as_str())
}

fn find<'e>(element: &'e Element, path: &str) -> Option<&'e Element> {
    if said(element, LAYER) == Some(path) {
        return Some(element);
    }
    element.inside.iter().find_map(|inside| match inside {
        Inside::Element(inside) => find(inside, path),
        _ => None,
    })
}

/// Has an element lead somewhere, for those who can't see or use a mouse too.
fn lead(element: &mut Element, role: &str, attributes: Vec<(&str, String)>) {
    for (name, value) in attributes {
        element.put(name, value);
    }
    // There is nothing to press in a button but that.
    if !matches!(element.tag, "button" | "a" | "span") {
        element.put("role", role);
        element.put("tabindex", "0");
    }
}

/// Puts on every element where a click on it leads.
fn link(root: &mut Element, view: &View, laid: &Laid) {
    let links: HashMap<String, Arc<Go>> = laid
        .links()
        .into_iter()
        .map(|link| (link.path.to_string(), link.go))
        .collect();
    root.change(&mut |element| {
        let Some(go) = said(element, LAYER).and_then(|path| links.get(path)) else {
            return;
        };
        let (to, is_over, motion) = match &**go {
            Go::To {
                screen,
                is_over,
                motion,
            } if view.can_show(*screen) => (screen.as_str(), *is_over, *motion),
            Go::Back => ("back", false, Motion::None),
            Go::Next { motion } => ("next", false, *motion),
            // What is gone can't be shown, and variants come later.
            Go::To { .. } | Go::Show(_) => return,
        };
        let mut all = vec![("data-go", to.to_owned())];
        if is_over {
            all.push(("data-over", String::new()));
        }
        let name = match motion {
            Motion::None => None,
            Motion::Fade => Some("fade"),
            Motion::Push => Some("push"),
            Motion::Up => Some("up"),
        };
        all.extend(name.map(|name| ("data-move", name.to_owned())));
        lead(element, "link", all);
    });
}

impl<'a> Writer<'a, '_> {
    /// A screen the way it is in a version of the design.
    fn version(&mut self, view: &'a View, screen: Id) -> Result<(Element, Arc<Laid>), CantMake> {
        let missing = || CantMake::Layer {
            called: view.doc().called(&screen.into()),
            why: NoPicture::NotThere(screen.into()),
        };
        let laid = view.top(screen).ok_or_else(missing)?;
        self.faces
            .join(Faces::in_layer(&laid.node, self.artist.fonts()));
        let whole = expand(view.doc(), screen);
        let mut root = self.top(&laid.node, whole.as_ref());
        // The page puts it in its place.
        root.style.take("margin");
        root.style.put("width", px(laid.node.rect.w));
        root.style.put("min-height", px(laid.node.rect.h));
        link(&mut root, view, &laid);
        Ok((root, laid))
    }

    /// One screen, with the bars that stay beside what scrolls.
    fn screen(
        &mut self,
        view: &'a View,
        screen: &'a Screen,
        uses: &mut usize,
    ) -> Result<Element, CantMake> {
        let (root, laid) = self.version(view, screen.id)?;
        let mut scroll = Element::new("div", "scroll");
        scroll.put("data-scroll", "");
        scroll.inside.push(Inside::Element(root));
        self.turned(&mut scroll, screen.id, &screen.turns, uses)?;
        let bars = match &mut scroll.inside[..] {
            [Inside::Element(root)] => bars(root, &laid.node),
            _ => Vec::new(),
        };
        let mut own = Element::new("section", "screen");
        own.put("data-screen", screen.id.as_str());
        own.put("data-page", screen.page.as_str());
        if !screen.is_in_order {
            own.put("data-apart", "");
        }
        own.put("data-w", super::style::number(laid.node.rect.w));
        own.put("data-h", super::style::number(laid.node.rect.h));
        own.put("aria-label", title(view, &screen.id.into()));
        own.put("tabindex", "-1");
        own.inside.push(Inside::Element(scroll));
        own.inside.extend(bars.into_iter().map(Inside::Element));
        Ok(own)
    }

    /// Puts every state of the uses that change beside each other, all but the
    /// first hidden.
    fn turned(
        &mut self,
        element: &mut Element,
        screen: Id,
        turns: &'a Turns,
        uses: &mut usize,
    ) -> Result<(), CantMake> {
        if turns.is_empty() {
            return Ok(());
        }
        for inside in std::mem::take(&mut element.inside) {
            let Inside::Element(mut own) = inside else {
                element.inside.push(inside);
                continue;
            };
            let path = said(&own, LAYER).and_then(|path| path.parse::<Path>().ok());
            let states = path.and_then(|path| turns.get_key_value(&path));
            let Some((user, states)) = states else {
                self.turned(&mut own, screen, turns, uses)?;
                element.inside.push(Inside::Element(own));
                continue;
            };
            if states.all.len() < 2 {
                let inner = states.all.first().map(|own| &own.turns);
                if let Some(inner) = inner {
                    self.turned(&mut own, screen, inner, uses)?;
                }
                element.inside.push(Inside::Element(own));
                continue;
            }
            *uses += 1;
            let number = uses.to_string();
            for (at, state) in states.all.iter().enumerate() {
                let (root, laid) = self.version(&state.view, screen)?;
                let Some(mut own) = find(&root, &user.to_string()).cloned() else {
                    continue;
                };
                turn_to(&mut own, &laid, user, state, states);
                // What is around a use is beside what is inside it here.
                let mut holder = Element::new("div", "holder");
                holder.inside = std::mem::take(&mut own.inside);
                self.turned(&mut holder, screen, &state.turns, uses)?;
                own.inside = holder.inside;
                own.put("data-use", number.clone());
                own.put("data-state", at.to_string());
                if at > 0 {
                    own.put("hidden", "");
                }
                element.inside.push(Inside::Element(own));
            }
        }
        Ok(())
    }

    /// The page with everything it needs in it.
    fn clickable(&mut self, view: &View, name: &str, mut root: Element) -> String {
        let mut body = Style::default();
        if let Some(font) = main_font(&root) {
            hoist(&mut root, &font);
            body.put("font-family", font);
        }
        body.put("-webkit-font-smoothing", "antialiased");
        let mut pictures = String::from("{");
        for (at, picture) in self.pictures.all.iter().enumerate() {
            let way = format!("{}/{}", super::FOLDER, picture.file);
            let number = at.to_string();
            root.change(&mut |element| {
                for (name, value) in &mut element.attributes {
                    if name == "src" && *value == way {
                        "data-picture".clone_into(name);
                        value.clone_from(&number);
                    }
                }
            });
            let comma = if at == 0 { "" } else { "," };
            let _ = write!(
                pictures,
                "{comma}\n\"{number}\":\"{}\"",
                inline(&picture.file, &picture.data)
            );
        }
        pictures.push_str("\n}");
        let mut rules = Rules::default();
        rules.dress(&mut root);
        let mut around = String::new();
        block(&mut around, "body", &body);
        let sheet = [self.variables(), reset(&root), around, rules.write()];
        let sheet = sheet.into_iter().filter(|text| !text.is_empty());
        let mut sheet = sheet.collect::<Vec<_>>().join("\n");
        // In a style sheet they are variables, which are only there once too.
        let mut shown = String::new();
        for (at, picture) in self.pictures.all.iter().enumerate() {
            let url = format!("url(\"{}/{}\")", super::FOLDER, picture.file);
            if sheet.contains(&url) {
                sheet = sheet.replace(&url, &format!("var(--picture-{at})"));
                let data = inline(&picture.file, &picture.data);
                let _ = writeln!(shown, "  --picture-{at}: url(\"{data}\");");
            }
        }
        if !shown.is_empty() {
            let _ = write!(sheet, "\n:root {{\n{shown}}}\n");
        }
        let _ = write!(sheet, "\n{}", without_header(STYLES));
        let head = Head {
            title: name.to_owned(),
            fonts: self.fonts(),
            themes: themes(view),
            tail: format!(
                "  <script type=\"application/json\" data-pictures>{pictures}</script>\n  \
                 <script>\n{}\n{}  </script>\n",
                without_header(JOURNEY),
                without_header(PLAYER)
            ),
        };
        if head.fonts.is_some() {
            self.note(
                "Its fonts come from Google Fonts. Without the internet, it shows others"
                    .to_owned(),
            );
        }
        head.page(
            &format!("  <style>\n{}  </style>\n", indented(&sheet)),
            "",
            &root,
        )
    }
}

/// Has everything in one state of a use lead to the next one.
fn turn_to(own: &mut Element, laid: &Laid, user: &Path, state: &State, states: &States) {
    let turners: HashMap<String, usize> = turners(laid)
        .into_iter()
        .filter(|turner| turner.user == *user)
        .filter_map(|turner| {
            let next = turn(state.theme.as_ref(), &turner.to, turner.link == *user);
            let (_, at) = states.known.iter().find(|(own, _)| *own == next)?;
            Some((turner.link.to_string(), *at))
        })
        .collect();
    own.change(&mut |element| {
        let at = said(element, LAYER).and_then(|path| turners.get(path));
        if let Some(at) = at.copied() {
            lead(element, "button", vec![("data-turn", at.to_string())]);
        }
    });
}

/// Takes the bars that stay out of a screen. Something as big stays in their
/// place, where they took up room.
fn bars(root: &mut Element, node: &Node) -> Vec<Element> {
    let mut all = Vec::new();
    for child in node.children.iter().filter(|child| child.stays) {
        let path = child.path.to_string();
        let is_it = |inside: &Inside| matches!(inside, Inside::Element(own) if said(own, LAYER) == Some(&*path));
        let Some(at) = root.inside.iter().position(is_it) else {
            continue;
        };
        let mut bar = Element::new("div", "bar");
        let bounds = child.rect.moved(node.origin.0, node.origin.1);
        bar.put("data-bar", "");
        for (name, value) in [
            ("data-above", bounds.y),
            ("data-under", node.rect.h - bounds.bottom()),
            ("data-high", bounds.h),
        ] {
            bar.put(name, super::style::number(value));
        }
        bar.style.put("left", px(bounds.x));
        bar.style.put("width", px(bounds.w));
        let (taken, left) = std::mem::take(&mut root.inside)
            .into_iter()
            .partition(|inside| is_it(inside));
        root.inside = left;
        bar.inside = taken;
        for inside in &mut bar.inside {
            let Inside::Element(own) = inside else {
                continue;
            };
            let is_free = own.style.get("position") == Some("absolute");
            if is_first(own) && !is_free {
                root.inside.insert(at, Inside::Element(place_of(own)));
            }
            for property in [
                "position",
                "left",
                "right",
                "top",
                "bottom",
                "margin",
                "align-self",
                "width",
            ] {
                own.style.take(property);
            }
            own.style.put("width", "100%");
            own.style.put("height", px(bounds.h));
            own.style.put("position", "relative");
        }
        all.push(bar);
    }
    all
}

/// Whether an element is the state that is shown first, or has no others.
fn is_first(element: &Element) -> bool {
    said(element, "hidden").is_none()
}

/// Something that takes up as much room as an element, and is nothing.
fn place_of(element: &Element) -> Element {
    let mut own = element.clone();
    own.change(&mut |element| {
        element
            .attributes
            .retain(|(name, _)| !name.starts_with("data-") && name != "tabindex" && name != "role");
    });
    own.style.put("visibility", "hidden");
    own.put("inert", "");
    own
}

/// A file as an address that has all of it.
fn inline(name: &str, data: &[u8]) -> String {
    let kind = match name.rsplit('.').next().unwrap_or_default() {
        "jpg" | "jpeg" => "jpeg",
        "svg" => "svg+xml",
        other => other,
    };
    format!("data:image/{kind};base64,{}", STANDARD.encode(data))
}

/// A file of ours without what it says about itself. Nobody who opens a page
/// wants to know that.
fn without_header(text: &str) -> &str {
    let is_header = |line: &&str| {
        let line = line.trim_start();
        line.is_empty()
            || ["//", "/*", "*"]
                .iter()
                .any(|start| line.starts_with(start))
    };
    let length: usize = text
        .split_inclusive('\n')
        .take_while(|line| is_header(line))
        .map(str::len)
        .sum();
    &text[length..]
}

#[cfg(test)]
#[path = "flow_tests.rs"]
mod tests;
