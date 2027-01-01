//
//  Zoba
//  testing.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Small designs and random edits, for tests here and in the crates above.
#![expect(
    clippy::expect_used,
    clippy::missing_panics_doc,
    reason = "a helper that breaks should fail its test"
)]

use proptest::{collection::vec, prelude::*, sample::Index};
use serde_json::{Value as Json, json};
use zoba_file::{Asset, Id, IdMaker, JsonMap, Key, Kind, Path, Reply};

use crate::{At, Delta, Document, Draft, EditError, NewComment, Spec, Users, expand};

/// The page every design from [`blank`] has.
pub const PAGE: &str = "page0001";

/// An ID that is known to be one.
#[must_use]
pub fn id(text: &str) -> Id {
    text.parse().expect("8 letters and digits")
}

/// The path to a layer or part.
#[must_use]
pub fn path(text: &str) -> Path {
    text.parse().expect("IDs with slashes between")
}

/// An empty design with one page.
#[must_use]
pub fn blank() -> Document {
    Document::new("Test", id("d3s1gn01"), id(PAGE))
}

/// A design with these layers on its page.
#[must_use]
pub fn design(layers: &[Json]) -> Document {
    design_with(&[], layers)
}

/// A design with these assets, and these layers on its page.
#[must_use]
pub fn design_with(assets: &[Asset], layers: &[Json]) -> Document {
    let mut draft = Draft::with_ids(&blank(), IdMaker::seeded(1));
    for asset in assets {
        draft.add_asset(asset.clone());
    }
    // Screens lead to each other, whichever of them is made first.
    let mut links = Vec::new();
    for layer in layers {
        let mut layer = layer.clone();
        take_links(&mut layer, &mut links);
        draft
            .insert_json(&path(PAGE), At::End, &layer)
            .expect("a layer that can be made");
    }
    for (layer, go) in links {
        let go = Key::Go.read(&go).expect("a link");
        draft
            .set(&layer, Key::Go, Some(go))
            .expect("a layer that is there");
    }
    assert_eq!(draft.warnings(), &[] as &[String]);
    draft.finish().0
}

/// Takes the links out of a layer and what is in it. Those that have one need
/// an ID.
fn take_links(layer: &mut Json, links: &mut Vec<(Path, Json)>) {
    let go = layer
        .as_object_mut()
        .and_then(|map| map.shift_remove("go"))
        .filter(|go| !go.is_null());
    if let (Some(go), Some(own)) = (go, layer["id"].as_str()) {
        links.push((path(own), go));
    }
    let children = layer.get_mut("children").and_then(Json::as_array_mut);
    for child in children.into_iter().flatten() {
        take_links(child, links);
    }
}

/// The object inside some JSON.
#[must_use]
pub fn map(json: &Json) -> JsonMap {
    json.as_object().expect("an object").clone()
}

/// Something somebody might do to a design.
#[derive(Clone, Debug)]
pub enum Edit {
    /// Adds a layer, perhaps with one inside it.
    Insert(Index, usize, Kind, bool),
    /// Sets a key, or clears it.
    Set(Index, Key, Option<Json>),
    /// Removes a layer.
    Remove(Index, Users),
    /// Moves a layer.
    Move(Index, Index, usize),
    /// Copies a layer.
    Copy(Index, Index),
    /// Puts something in a layer's place.
    Replace(Index, Kind),
    /// Makes a frame a component, or stops it being one.
    Component(Index, bool),
    /// Uses a component.
    Use(Index, Index),
    /// Changes a part of a use.
    SetPart(Index, Index, Key, Option<Json>),
    /// Puts something in a part's place.
    ReplacePart(Index, Index),
    /// Puts a layer into a frame of a use.
    Fill(Index, Index),
    /// Shows another component in a use.
    Swap(Index, Index),
    /// Turns a use into plain layers.
    Detach(Index),
    /// Adds, copies, moves or removes a page.
    Page(Index, u8),
    /// Sets or removes a variable.
    Var(String, Option<Json>),
    /// Gives a variable another name.
    RenameVar(Index, String),
    /// Leaves, answers, resolves or removes a comment.
    Comment(Index, u8),
}

/// Keys that say something on most layers, so edits collide often.
const KEYS: &[Key] = &[
    Key::Name,
    Key::X,
    Key::W,
    Key::Fill,
    Key::Opacity,
    Key::Text,
    Key::Gap,
    Key::Layout,
    Key::Hidden,
    Key::Theme,
    Key::Slot,
    Key::About,
    Key::Stay,
    Key::Stroke,
];

fn key_and_value() -> impl Strategy<Value = (Key, Option<Json>)> {
    proptest::sample::select(KEYS).prop_flat_map(|key| prop_oneof![5 => zoba_file::testing::value_for(key).prop_map(move |json| (key, Some(json))), 1 => Just((key, None))])
}

fn kind() -> impl Strategy<Value = Kind> {
    proptest::sample::select(
        &[
            Kind::Frame,
            Kind::Frame,
            Kind::Text,
            Kind::Rect,
            Kind::Group,
            Kind::Icon,
        ][..],
    )
}

/// One random edit.
pub fn edit() -> impl Strategy<Value = Edit> {
    let i = any::<Index>;
    let users = proptest::sample::select(&[Users::Refuse, Users::Detach, Users::Remove][..]);
    let name = "[a-c]";
    prop_oneof![
        6 => (i(), 0usize..6, kind(), any::<bool>()).prop_map(|(into, at, kind, nested)| Edit::Insert(into, at, kind, nested)),
        6 => (i(), key_and_value()).prop_map(|(layer, (key, json))| Edit::Set(layer, key, json)),
        2 => (i(), users).prop_map(|(layer, users)| Edit::Remove(layer, users)),
        4 => (i(), i(), 0usize..6).prop_map(|(layer, into, at)| Edit::Move(layer, into, at)),
        2 => (i(), i()).prop_map(|(layer, into)| Edit::Copy(layer, into)),
        1 => (i(), kind()).prop_map(|(layer, kind)| Edit::Replace(layer, kind)),
        3 => (i(), proptest::bool::weighted(0.8)).prop_map(|(layer, on)| Edit::Component(layer, on)),
        5 => (i(), i()).prop_map(|(component, into)| Edit::Use(component, into)),
        4 => (i(), i(), key_and_value()).prop_map(|(user, part, (key, json))| Edit::SetPart(user, part, key, json)),
        2 => (i(), i()).prop_map(|(user, part)| Edit::ReplacePart(user, part)),
        2 => (i(), i()).prop_map(|(user, part)| Edit::Fill(user, part)),
        2 => (i(), i()).prop_map(|(user, component)| Edit::Swap(user, component)),
        2 => i().prop_map(Edit::Detach),
        1 => (i(), 0u8..5).prop_map(|(page, what)| Edit::Page(page, what)),
        2 => (name, prop_oneof![4 => zoba_file::testing::value_for(Key::X).prop_map(Some), 1 => Just(None)]).prop_map(|(name, json)| Edit::Var(name, json)),
        1 => (i(), name).prop_map(|(var, name)| Edit::RenameVar(var, name)),
        2 => (i(), 0u8..5).prop_map(|(on, what)| Edit::Comment(on, what)),
    ]
}

/// Several random edits.
pub fn edits(most: usize) -> impl Strategy<Value = Vec<Edit>> {
    vec(edit(), 1..=most)
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "edits are matched by reference"
)]
fn pick<T: Clone>(all: &[T], index: &Index) -> Option<T> {
    (!all.is_empty()).then(|| all[index.index(all.len())].clone())
}

/// Makes an edit. `None` when it can't be made, such as moving a frame into
/// itself. Then nothing has changed.
#[must_use]
pub fn play(doc: &Document, edit: &Edit, seed: u64) -> Option<(Document, Delta)> {
    let mut draft = Draft::with_ids(doc, IdMaker::seeded(seed));
    try_edit(&mut draft, edit).ok().flatten()?;
    Some(draft.finish())
}

fn try_edit(draft: &mut Draft, edit: &Edit) -> Result<Option<()>, EditError> {
    let doc = draft.doc().clone();
    let layers: Vec<Id> = doc.layers().map(|layer| layer.id).collect();
    let of_kind = |kind: Kind| {
        doc.layers()
            .filter(|layer| layer.kind == kind)
            .map(|layer| layer.id)
            .collect::<Vec<Id>>()
    };
    let holders: Vec<Id> = doc
        .pages()
        .iter()
        .map(|page| page.id)
        .chain(
            doc.layers()
                .filter(|layer| layer.kind.holds_layers())
                .map(|layer| layer.id),
        )
        .collect();
    let components: Vec<Id> = doc.components().iter().map(|layer| layer.id).collect();
    let part = |user: Id, index: &Index| {
        let mut parts = Vec::new();
        if let Some(whole) = expand(&doc, user) {
            whole.walk(&mut |part| parts.push(part.path.clone()));
        }
        pick(&parts, index)
    };
    macro_rules! some {
        ($value:expr) => {
            match $value {
                Some(value) => value,
                None => return Ok(None),
            }
        };
    }
    match edit {
        Edit::Insert(into, at, kind, nested) => {
            let mut spec = Spec::new(kind.clone());
            if *nested && kind.holds_layers() {
                spec = spec.containing([Spec::new(Kind::Text), Spec::new(Kind::Frame)]);
            }
            draft.insert(&some!(pick(&holders, into)).into(), At::Index(*at), &spec)?;
        }
        Edit::Set(layer, key, json) => {
            let layer = some!(pick(&layers, layer));
            draft.update(
                &layer.into(),
                &JsonMap::from_iter([(key.name().to_owned(), json.clone().unwrap_or_default())]),
            )?;
        }
        Edit::Remove(layer, users) => draft.remove(&some!(pick(&layers, layer)).into(), *users)?,
        Edit::Move(layer, into, at) => draft.move_to(
            &some!(pick(&layers, layer)).into(),
            &some!(pick(&holders, into)).into(),
            At::Index(*at),
        )?,
        Edit::Copy(layer, into) => {
            draft.copy(
                &some!(pick(&layers, layer)).into(),
                &some!(pick(&holders, into)).into(),
                At::End,
                &JsonMap::new(),
            )?;
        }
        Edit::Replace(layer, kind) => {
            draft.replace(
                &some!(pick(&layers, layer)).into(),
                &Spec::new(kind.clone()),
            )?;
        }
        Edit::Component(layer, on) => {
            let frames = of_kind(Kind::Frame);
            draft.update(
                &some!(pick(&frames, layer)).into(),
                &map(&json!({"component": on})),
            )?;
        }
        Edit::Use(component, into) => {
            let component = some!(pick(&components, component));
            draft.insert_json(
                &some!(pick(&holders, into)).into(),
                At::End,
                &json!({"type": "use", "of": component.as_str()}),
            )?;
        }
        Edit::SetPart(user, index, key, json) => {
            let user = some!(pick(&of_kind(Kind::Use), user));
            let target = some!(part(user, index));
            draft.update(
                &target,
                &JsonMap::from_iter([(key.name().to_owned(), json.clone().unwrap_or_default())]),
            )?;
        }
        Edit::ReplacePart(user, index) => {
            let user = some!(pick(&of_kind(Kind::Use), user));
            draft.replace(&some!(part(user, index)), &Spec::new(Kind::Rect))?;
        }
        Edit::Fill(user, index) => {
            let user = some!(pick(&of_kind(Kind::Use), user));
            draft.insert(&some!(part(user, index)), At::End, &Spec::new(Kind::Text))?;
        }
        Edit::Swap(user, component) => {
            let user = some!(pick(&of_kind(Kind::Use), user));
            let component = some!(pick(&components, component));
            draft.update(&user.into(), &map(&json!({"of": component.as_str()})))?;
        }
        Edit::Detach(user) => draft.detach(&some!(pick(&of_kind(Kind::Use), user)).into())?,
        Edit::Page(index, what) => {
            let page = some!(pick(doc.pages(), index)).id;
            match what {
                0 => {
                    draft.add_page("Another", Some(1));
                }
                1 => {
                    draft.copy_page(page, None)?;
                }
                2 => draft.move_page(page, 0)?,
                3 => draft.update_page(page, &map(&json!({"background": "#EEEEEE"})))?,
                _ => draft.remove_page(page, Users::Remove)?,
            }
        }
        Edit::Var(name, json) => draft.set_vars(&JsonMap::from_iter([(
            name.clone(),
            json.clone().unwrap_or_default(),
        )]))?,
        Edit::RenameVar(index, name) => {
            let var = some!(pick(doc.vars(), index));
            draft.rename_var(&var.name, name)?;
        }
        Edit::Comment(index, what) => {
            let comments: Vec<Id> = doc.comments().map(|comment| comment.id).collect();
            let reply = |text: &str| Reply {
                by: "Tariro".into(),
                agent: false,
                at: format!("2026-12-23T10:00:{:02}Z", comments.len() % 60).into(),
                text: text.into(),
            };
            match (what, pick(&comments, index)) {
                (1, Some(comment)) => draft.reply(comment, reply("Yes"))?,
                (2, Some(comment)) => draft.resolve(comment, true)?,
                (3, Some(comment)) => draft.reword(comment, "Never mind")?,
                (4, Some(comment)) => draft.remove_comment(comment)?,
                _ => {
                    let on = some!(pick(&layers, index).or_else(|| pick(&holders, index)));
                    draft.add_comment(NewComment {
                        on,
                        x: 4.0,
                        y: 2.0,
                        first: reply("Is this right?"),
                    })?;
                }
            }
        }
    }
    Ok(Some(()))
}
