//
//  Zoba
//  names.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What to call the layers of a page, and what they were in its code.

use crate::{piece::Name, tree::Element};

/// How much each kind of name says. The code's own names say most.
const COMPONENT: u8 = 90;
const SLOT: u8 = 80;
const LABEL: u8 = 70;
/// What the class of a section says: "Hero", "Pricing".
const SECTION: u8 = 65;
const TOPIC: u8 = 60;
const ID: u8 = 55;
const LANDMARK: u8 = 50;
const CLASS: u8 = 40;
const KIND: u8 = 30;
/// Words that could be said of any box.
const VAGUE: u8 = 16;
const PART: u8 = 15;

/// The most letters of a name.
const LONGEST: usize = 40;

/// What a page's builder calls its classes: `p-4`, `md:flex`, `bg-[#fff]`.
fn is_utility(class: &str) -> bool {
    const WHOLE: [&str; 36] = [
        "flex",
        "grid",
        "block",
        "inline",
        "hidden",
        "relative",
        "absolute",
        "fixed",
        "sticky",
        "static",
        "container",
        "truncate",
        "underline",
        "uppercase",
        "lowercase",
        "capitalize",
        "italic",
        "antialiased",
        "shadow",
        "border",
        "rounded",
        "transition",
        "group",
        "peer",
        "contents",
        "table",
        "visible",
        "invisible",
        "isolate",
        "grow",
        "shrink",
        "prose",
        "row",
        "col",
        "clearfix",
        "active",
    ];
    const STARTS: [&str; 86] = [
        "p",
        "px",
        "py",
        "pt",
        "pb",
        "pl",
        "pr",
        "ps",
        "pe",
        "m",
        "mx",
        "my",
        "mt",
        "mb",
        "ml",
        "mr",
        "ms",
        "me",
        "w",
        "h",
        "min",
        "max",
        "size",
        "text",
        "font",
        "leading",
        "tracking",
        "bg",
        "from",
        "via",
        "to",
        "border",
        "rounded",
        "shadow",
        "ring",
        "outline",
        "divide",
        "space",
        "gap",
        "flex",
        "grid",
        "col",
        "row",
        "justify",
        "items",
        "content",
        "self",
        "place",
        "order",
        "z",
        "top",
        "right",
        "bottom",
        "left",
        "inset",
        "opacity",
        "overflow",
        "object",
        "aspect",
        "transition",
        "duration",
        "ease",
        "delay",
        "animate",
        "scale",
        "rotate",
        "translate",
        "transform",
        "origin",
        "cursor",
        "select",
        "pointer",
        "sr",
        "whitespace",
        "break",
        "line",
        "align",
        "list",
        "backdrop",
        "blur",
        "fill",
        "stroke",
        "snap",
        "scroll",
        "not",
        "d",
    ];
    let class = class.trim_start_matches(['-', '!']);
    if class.contains([':', '[', '/', '.', '%', '(', '@']) || WHOLE.contains(&class) {
        return true;
    }
    let mut parts = class.split('-');
    let first = parts.next().unwrap_or_default();
    parts.next().is_some() && STARTS.contains(&first)
}

/// Whether a word was made by a machine, such as `x7Gh2`, `css` or `sc`.
fn is_noise(word: &str) -> bool {
    const TOOLS: [&str; 8] = [
        "css", "sc", "jsx", "svelte", "styles", "module", "js", "astro",
    ];
    let letters = word.chars().filter(char::is_ascii_alphabetic).count();
    let digits = word.chars().filter(char::is_ascii_digit).count();
    let turns = word
        .chars()
        .zip(word.chars().skip(1))
        .filter(|(a, b)| a.is_lowercase() && b.is_uppercase())
        .count();
    let vowels = word
        .chars()
        .filter(|own| "aeiouyAEIOUY".contains(*own))
        .count();
    word.len() < 2
        || TOOLS.contains(&word.to_lowercase().as_str())
        || (digits > 0 && letters > 0 && !word.ends_with(|own: char| own.is_ascii_digit()))
        || (digits > 1 && letters > 0)
        || (word.len() >= 5 && turns * 3 >= word.len())
        || (letters >= 4 && vowels == 0)
}

/// `site-header__inner` and `PriceCard` as people write: "Site header inner".
fn spoken(name: &str) -> String {
    let mut words: Vec<String> = Vec::new();
    for part in name.split(|own: char| !own.is_alphanumeric()) {
        if part.is_empty() || is_noise(part) {
            continue;
        }
        let mut word = String::new();
        let mut before = ' ';
        for letter in part.chars() {
            if letter.is_uppercase() && before.is_lowercase() {
                words.push(std::mem::take(&mut word));
            }
            word.push(letter);
            before = letter;
        }
        words.push(word);
    }
    let mut spoken = String::new();
    for word in words {
        if spoken.is_empty() {
            let mut letters = word.chars();
            spoken.extend(letters.next().into_iter().flat_map(char::to_uppercase));
            spoken.push_str(letters.as_str());
            continue;
        }
        spoken.push(' ');
        let is_short = word.chars().all(char::is_uppercase);
        spoken.push_str(&if is_short { word } else { word.to_lowercase() });
    }
    short(&spoken)
}

/// Words that fit into a name.
fn short(words: &str) -> String {
    let words = words.split_whitespace().collect::<Vec<_>>().join(" ");
    let Some((end, _)) = words.char_indices().nth(LONGEST) else {
        return words;
    };
    let cut = &words[..end];
    let cut = cut.rsplit_once(' ').map_or(cut, |(own, _)| own);
    format!("{}…", cut.trim_end_matches([',', '.', ':', ' ', '-']))
}

/// The classes that somebody gave a meaning.
fn classes(own: &Element) -> Vec<&str> {
    let all: Vec<&str> = own
        .attribute("class")
        .unwrap_or_default()
        .split_whitespace()
        .collect();
    let plain = all.iter().filter(|class| !is_utility(class)).count();
    // Among many that only say how it looks, the others do that too.
    if all.len() > 4 && plain * 3 < all.len() {
        return Vec::new();
    }
    all.into_iter()
        .filter(|class| !is_utility(class) && !spoken(class).is_empty())
        .collect()
}

/// Whether a name could be said of any box.
fn is_vague(name: &str) -> bool {
    const WORDS: [&str; 34] = [
        "section",
        "container",
        "wrapper",
        "wrap",
        "content",
        "contents",
        "inner",
        "outer",
        "box",
        "block",
        "item",
        "main",
        "page",
        "root",
        "app",
        "layout",
        "body",
        "left",
        "right",
        "top",
        "bottom",
        "center",
        "column",
        "columns",
        "cell",
        "element",
        "component",
        "module",
        "area",
        "holder",
        "group",
        "view",
        "bg",
        "light",
    ];
    let mut words = name.split(' ').map(str::to_lowercase);
    words.all(|word| WORDS.contains(&word.as_str()))
}

/// What the heading of something says. Several that weigh the same are those
/// of its parts, and none is its own.
fn heading(own: &Element) -> Option<String> {
    let mut all: Vec<(&str, String)> = Vec::new();
    own.walk(&mut |one| {
        if matches!(one.tag.as_str(), "h1" | "h2" | "h3" | "h4") {
            all.push((&one.tag, short(&one.words(80))));
        }
    });
    let highest = all.iter().map(|(tag, _)| *tag).min()?;
    let mut own = all.iter().filter(|(tag, _)| *tag == highest);
    let first = own.next().filter(|_| own.next().is_none())?;
    Some(first.1.clone()).filter(|own| !own.is_empty())
}

/// What a tag is called when it says more than that it is a box.
fn landmark(own: &Element) -> Option<Name> {
    let role = own.attribute("role").unwrap_or_default();
    let name = match (own.tag.as_str(), role) {
        ("header", _) | (_, "banner") => "Header",
        ("nav", _) | (_, "navigation") => "Navigation",
        ("main", _) | (_, "main") => "Main",
        ("footer", _) | (_, "contentinfo") => "Footer",
        ("aside", _) | (_, "complementary") => "Aside",
        ("dialog", _) | (_, "dialog" | "alertdialog") => "Dialog",
        (_, "tablist") => "Tabs",
        (_, "toolbar") => "Toolbar",
        (_, "search") | ("search", _) => "Search",
        (_, "alert" | "status") => "Notice",
        _ => return None,
    };
    Some(Name::new(name, LANDMARK))
}

/// What a tag is, for want of anything better.
fn kind(own: &Element) -> Option<Name> {
    let role = own.attribute("role").unwrap_or_default();
    let (name, rank) = match (own.tag.as_str(), role) {
        ("button", _) | (_, "button") => ("Button", KIND),
        ("input", _) if matches!(own.attribute("type"), Some("submit" | "button" | "reset")) => {
            ("Button", KIND)
        }
        ("input" | "textarea", _) => ("Field", KIND),
        ("select", _) => ("Select", KIND),
        ("form", _) => ("Form", KIND),
        ("table", _) => ("Table", KIND),
        ("article", _) => ("Article", KIND),
        ("section", _) => ("Section", KIND),
        ("figure", _) => ("Figure", KIND),
        ("blockquote", _) => ("Quote", KIND),
        ("ul" | "ol" | "menu", _) | (_, "list") => ("List", KIND),
        ("tr", _) => ("Row", PART),
        ("td" | "th", _) => ("Cell", PART),
        ("thead", _) => ("Head", PART),
        ("tbody", _) => ("Body", PART),
        ("li", _) => ("Item", PART),
        ("a", _) => ("Link", PART),
        ("label", _) => ("Label", PART),
        ("kbd", _) => ("Key", PART),
        ("code" | "pre", _) => ("Code", PART),
        ("html" | "body", _) => ("Page", PART),
        ("img" | "picture", _) => ("Picture", PART),
        ("video", _) => ("Video", PART),
        ("canvas", _) => ("Canvas", PART),
        ("iframe", _) => ("Embedded page", PART),
        ("svg", _) => ("Drawing", PART),
        ("hr", _) => ("Line", PART),
        _ => return None,
    };
    Some(Name::new(name, rank))
}

/// The best name for the layer of an element.
pub(crate) fn name(own: &Element) -> Name {
    let mut best = Name::default();
    let mut offer = |words: String, rank: u8| {
        if !words.is_empty() {
            best = std::mem::take(&mut best).or(Name::new(words, rank));
        }
    };
    if let Some(name) = &own.extra.component {
        offer(spoken(name), COMPONENT);
    }
    for attribute in ["data-slot", "data-component", "data-testid", "data-test"] {
        if let Some(name) = own.attribute(attribute) {
            offer(spoken(name), SLOT);
        }
    }
    // Custom elements have names of their own.
    if own.tag.contains('-') && !own.tag.starts_with("::") {
        offer(spoken(&own.tag), SLOT);
    }
    let is_field = matches!(own.tag.as_str(), "input" | "textarea" | "select");
    for attribute in ["aria-label", "alt", "placeholder", "title"] {
        let label = own.attribute(attribute).map_or_default(short);
        let is_name = label.split(' ').count() <= 6;
        if is_name && !label.is_empty() {
            let label = if is_field {
                format!("{label} field")
            } else {
                label
            };
            offer(label, LABEL);
        }
    }
    if is_field && let Some(name) = own.attribute("name") {
        let name = spoken(name);
        if !name.is_empty() {
            offer(format!("{name} field"), TOPIC);
        }
    }
    if matches!(own.tag.as_str(), "section" | "article" | "dialog" | "form") {
        offer(heading(own).unwrap_or_default(), TOPIC);
    }
    let is_section = own.tag == "section";
    let ranked = |name: &str, rank: u8| if is_vague(name) { VAGUE } else { rank };
    if let Some(id) = own.attribute("id") {
        let name = spoken(id);
        offer(name.clone(), ranked(&name, ID));
    }
    if let Some(class) = classes(own).first() {
        let name = spoken(class);
        let rank = if is_section { SECTION } else { CLASS };
        offer(name.clone(), ranked(&name, rank));
    }
    for found in [landmark(own), kind(own)].into_iter().flatten() {
        offer(found.words, found.rank);
    }
    best
}

/// What an element was in the code of its page, such as
/// `<PriceCard> article#pro.card`.
pub(crate) fn about(own: &Element) -> String {
    let mut about = own
        .extra
        .component
        .as_ref()
        .map_or_else(String::new, |name| format!("<{name}> "));
    about.push_str(&own.tag);
    if let Some(id) = own.attribute("id").filter(|id| id.len() <= LONGEST) {
        about.push('#');
        about.push_str(id);
    }
    for class in classes(own).into_iter().take(3) {
        about.push('.');
        about.push_str(class);
    }
    about
}

#[cfg(test)]
#[path = "names_tests.rs"]
mod tests;
