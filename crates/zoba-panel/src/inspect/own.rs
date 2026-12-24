//
//  Zoba
//  own.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Cells for something of the design itself, and not of a layer: the
//! background of a page, or what a variable is in a theme.

use std::{rc::Rc, sync::Arc};

use serde_json::{Value as Json, json};
use zoba_doc::{Document, Draft, EditError, VarTable, Why};
use zoba_file::{Color, JsonMap, Name, Theme};
use zoba_view::View;

use super::{
    Cell, Change, Did, Field, Lead, Line, Links, Offers, Opens, Room, Shows, Swatch, capital,
    cells::{
        Number, color_of, fitting, literal, plain, read_color, share_of, solid, swatch,
        variables_in,
    },
    pot::{Dab, Shade},
};
use crate::number;

/// Puts something there, or takes away what somebody has said.
type Put = Rc<dyn Fn(&mut Draft, Option<&Json>) -> Result<(), EditError>>;

/// What a colour starts from where there is none.
const FIRST: Color = Color::rgb(0xFF, 0xFF, 0xFF);

/// Something of the design itself.
#[derive(Clone)]
pub(super) struct Own {
    pub view: Arc<View>,
    /// The theme it is seen in, with a value for every axis.
    pub theme: Theme,
    /// Its name in code.
    pub id: Arc<str>,
    pub label: Arc<str>,
    /// What it is in a sentence, such as "background".
    pub about: Arc<str>,
    /// What a change of it is called in the history.
    pub what: Arc<str>,
    /// The type of variable it can follow, which says what it can be.
    pub kind: &'static str,
    /// What somebody has said, unless nobody has.
    pub now: Option<Json>,
    /// What counts as long as nobody says anything here.
    pub usual: Option<Json>,
    /// Whether it can go back to that.
    pub can_lapse: bool,
    /// The variable it is itself. It can't follow that.
    pub itself: Option<Name>,
    pub put: Put,
}

impl Own {
    fn doc(&self) -> &Document {
        self.view.doc()
    }

    fn put(&self, value: Json) -> Change {
        let put = Rc::clone(&self.put);
        Change::edit(Arc::clone(&self.what), move |draft| {
            put(draft, Some(&value).filter(|value| !value.is_null()))
        })
    }

    /// What counts there.
    fn value(&self) -> Option<&Json> {
        self.now.as_ref().or(self.usual.as_ref())
    }

    /// The variable that a value of this kind follows. Words can start with a
    /// `$` of their own.
    fn follows(&self, value: &Json) -> Option<Name> {
        let name = match value {
            Json::String(words) if self.kind != "text" => words.strip_prefix('$')?,
            Json::Object(map) => map.get("var")?.as_str()?,
            _ => return None,
        };
        Some(name.into())
    }

    fn follow(&self, name: &str) -> Json {
        if self.kind == "text" {
            json!({"var": name})
        } else {
            json!(format!("${name}"))
        }
    }

    /// What a value comes to, when it may be a variable's.
    fn comes_to(&self, value: &Json) -> Option<Json> {
        match self.follows(value) {
            Some(name) => {
                let table = VarTable::new(self.doc());
                Some(table.value(&name, &self.theme)?.to_json())
            }
            None => Some(value.clone()),
        }
    }

    fn color(&self) -> Option<Color> {
        color_of(&self.comes_to(self.value()?)?)
    }

    fn number(&self) -> Option<f64> {
        self.comes_to(self.value()?)?.as_f64()
    }

    /// Whether a variable is this one, or follows it.
    fn leads_here(&self, name: &str) -> bool {
        let Some(itself) = &self.itself else {
            return false;
        };
        let mut seen: Vec<Name> = Vec::new();
        let mut next: Option<Name> = Some(name.into());
        while let Some(name) = next.filter(|name| !seen.contains(name)) {
            if name == *itself {
                return true;
            }
            let var = self.doc().var(&name);
            next = var.and_then(|var| var.value_in(&self.theme).follows().cloned());
            seen.push(name);
        }
        false
    }

    /// The variables it can follow.
    fn variables(&self) -> Vec<super::Offer> {
        let mut all = variables_in(self.doc(), &self.theme, self.kind);
        all.retain(|offer| !self.leads_here(&offer.title));
        all
    }

    /// What somebody typed comes to. `null` goes back to what is usual.
    fn read(&self, words: &str) -> Option<Json> {
        let bare = words.trim();
        if bare.is_empty() {
            return match self.kind {
                _ if self.can_lapse => Some(Json::Null),
                "text" => Some(json!("")),
                _ => None,
            };
        }
        if let Some(name) = bare.strip_prefix('$').map(str::trim)
            && self.variables().iter().any(|own| *own.title == *name)
        {
            return Some(self.follow(name));
        }
        match self.kind {
            "color" => read_color(bare).map(|color| json!(color.to_string())),
            "number" => number::read(bare, self.number()).map(plain),
            "toggle" => match &*bare.to_lowercase() {
                "on" | "yes" | "true" | "1" => Some(json!(true)),
                "off" | "no" | "false" | "0" => Some(json!(false)),
                _ => None,
            },
            _ => Some(json!(words)),
        }
    }

    /// Makes a variable of what is there, and follows it.
    fn name(&self, name: &str) -> Option<Change> {
        let name: Name = name.trim().trim_start_matches('$').trim().into();
        if name.is_empty() {
            return None;
        }
        let value = self.comes_to(self.value()?)?;
        let (follow, put) = (self.follow(&name), Rc::clone(&self.put));
        let line = json!({"type": self.kind, "value": value});
        let what = format!("Made the variable {name}");
        Some(Change::edit(what, move |draft| {
            if draft.doc().var(&name).is_some() {
                let what = format!("There is a variable called {name} already");
                return Err(EditError::new(Why::Taken, what));
            }
            draft.set_vars(&JsonMap::from_iter([(name.to_string(), line.clone())]))?;
            put(draft, Some(&follow))
        }))
    }

    fn answer(&self, did: &Did) -> Option<Change> {
        let value = match (did, self.kind) {
            (Did::Typed(words), _) => self.read(words)?,
            (Did::Dyed(color), "color") => json!(color.to_string()),
            (Did::By(by), "number") => plain(self.number()? + by),
            (Did::Switched(on), "toggle") => json!(on),
            (Did::Follow(name), _) => self.follow(name),
            (Did::Unfollow, _) => self.comes_to(self.value()?)?,
            (Did::Reset | Did::Removed, _) if self.can_lapse => Json::Null,
            (Did::Named(name), _) => return self.name(name),
            _ => return None,
        };
        Some(self.put(value))
    }

    /// What a plain value looks like.
    fn says(&self, value: &Json) -> String {
        match self.kind {
            "color" => color_of(value).map(|own| own.to_string()),
            "number" => value.as_f64().map(number::show),
            "toggle" => value
                .as_bool()
                .map(|on| if on { "On" } else { "Off" }.to_owned()),
            _ => Some(literal(value)),
        }
        .unwrap_or_default()
    }

    fn field(&self) -> Field {
        let empty = Field {
            swatch: (self.kind == "color")
                .then(|| self.color().map_or_else(Swatch::default, swatch)),
            step: (self.kind == "number").then_some(1.0),
            ..Field::default()
        };
        let comes_to = |value: &Json| {
            let own = self.comes_to(value).map(|own| self.says(&own));
            own.unwrap_or_else(|| "not found".to_owned())
        };
        let Some(now) = &self.now else {
            let hint = self.usual.as_ref().map(comes_to);
            return Field {
                hint: hint.unwrap_or_else(|| "None".to_owned()).into(),
                ..empty
            };
        };
        if let Some(name) = self.follows(now) {
            return Field {
                typed: format!("${name}").into(),
                hint: comes_to(now).into(),
                text: name,
                ..empty
            };
        }
        let text: Arc<str> = self.says(now).into();
        Field {
            typed: Arc::clone(&text),
            text,
            ..empty
        }
    }

    fn links(&self) -> Links {
        let is_plain = self
            .now
            .as_ref()
            .is_some_and(|now| self.follows(now).is_none());
        Links {
            can_name: is_plain && self.itself.is_none(),
            ..Links::default()
        }
    }

    /// Whether it is on, as long as that doesn't come from a variable.
    fn is_on(&self) -> Option<bool> {
        let value = self.value().filter(|_| self.kind == "toggle")?;
        value.as_bool()
    }

    fn with(self, shows: Shows) -> Cell {
        let own = Rc::new(self);
        let (listed, linked, written) = (Rc::clone(&own), Rc::clone(&own), Rc::clone(&own));
        let variables: Offers = Rc::new(move |words| fitting(listed.variables(), words));
        let opens = (own.kind == "color").then(|| {
            let own = Rc::clone(&own);
            Opens::Dab(Rc::new(move || Some(own.dab())))
        });
        Cell {
            id: Arc::clone(&own.id),
            label: Arc::clone(&own.label),
            about: capital(&own.about).into(),
            room: Room::Whole,
            shows,
            follows: own.now.as_ref().and_then(|now| own.follows(now)),
            can_go: false,
            goes: None,
            note: None,
            offers: None,
            variables: Some(variables),
            opens,
            links: Rc::new(move || linked.links()),
            write: Rc::new(move |did| written.answer(did)),
        }
    }

    /// As a field.
    pub fn cell(self) -> Cell {
        let field = self.field();
        self.with(Shows::Field(field))
    }

    /// As one of a list, or a part of a table.
    pub fn line(self, lead: Lead) -> Cell {
        let line = Line {
            lead,
            field: self.field(),
            is_on: self.is_on(),
            is_faint: self.now.is_none(),
        };
        self.with(Shows::Line(line))
    }

    /// The colour, for the box in which somebody picks one.
    fn dab(&self) -> Dab {
        let shade = Shade {
            color: self.color().unwrap_or(FIRST),
            follows: self.now.as_ref().and_then(|now| self.follows(now)),
            at: (0.0, 0.0),
        };
        Dab::new(shade, [self.tint(), self.how_solid()])
    }

    /// Which colour it is. It stays as solid as it was, unless somebody says
    /// so.
    fn tint(&self) -> Cell {
        let own = self.clone();
        let mut cell = self.clone().cell();
        cell.label = "".into();
        cell.room = Room::Half;
        cell.opens = None;
        if let Shows::Field(field) = &mut cell.shows {
            field.swatch = None;
            if let Some(color) = read_color(&field.text) {
                field.text = color.with_alpha(u8::MAX).to_string().into();
                field.typed = Arc::clone(&field.text);
            }
        }
        cell.write = Rc::new(move |did| {
            if let Did::Typed(words) = did
                && let Some(color) = read_color(words).filter(|color| color.a == u8::MAX)
            {
                let old = own.color().unwrap_or(FIRST);
                return own.answer(&Did::Dyed(color.with_alpha(old.a)));
            }
            own.answer(did)
        });
        cell
    }

    fn how_solid(&self) -> Cell {
        let color = self.color().unwrap_or(FIRST);
        let now = share_of(color);
        let field = Number::SHARE.field(Some(Number::SHARE.show(now)));
        let own = self.clone();
        let mut cell = self.clone().with(Shows::Field(field));
        cell.label = "Solid".into();
        cell.about = "How solid it is".into();
        cell.room = Room::Half;
        cell.follows = None;
        cell.variables = None;
        cell.opens = None;
        cell.links = Rc::new(Links::default);
        cell.write = Rc::new(move |did| {
            let new = match did {
                Did::Typed(words) => Number::SHARE.read(words, Some(now))?,
                Did::By(by) => Number::SHARE.fit(now + by / Number::SHARE.per),
                _ => return None,
            };
            own.answer(&Did::Dyed(solid(color, new)))
        });
        cell
    }
}

#[cfg(test)]
#[path = "own_tests.rs"]
mod tests;
