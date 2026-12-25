//
//  Zoba
//  wishes.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What snippets wish for: pictures that have to be found or made first.
//!
//! A wish can stand wherever a paint goes, such as `fill: {photo: "bread"}`,
//! and `image` gives one to a layer that is there. Either way a stand-in takes
//! the place, and the easel gets to work once the snippet's changes are made.

use serde_json::{Value as Json, json};
use zoba_doc::{At, Rect, VarTable};
use zoba_file::{
    Asset, AssetId, Bind, Color, JsonMap, Key, Kind as LayerKind, Path, Theme, Value, alias,
};

use super::{
    host::{Given, Hands, nothing_left, read_picture, said},
    pictures::picture_of,
};
use crate::{
    args::{Answer, Args},
    easel::{Kind, Place, Source, Tint, Wish, capital, is_address, is_wish, lift},
};

/// The variables a drawing gets its colours from, when the design has them.
const PALETTE: [&str; 5] = ["ink", "accent", "second", "accent-soft", "surface"];

/// How large a drawing is when nobody says so.
const DRAWN: f64 = 400.0;

/// Keys of a layer that name a picture.
const PICTURES: [&str; 4] = ["src", "image", "imageUrl", "backgroundImage"];

/// A wish, and the pictures that stand in for it.
#[derive(Debug)]
pub(super) struct Wished {
    wish: Wish,
    stand_ins: Vec<AssetId>,
    /// Whether it is wanted although no layer shows it.
    is_loose: bool,
}

/// A wish with the place it is for, once the snippet has ended.
#[derive(Debug)]
pub(crate) struct Errand {
    pub wish: Wish,
    pub stand_ins: Vec<(AssetId, Option<(f64, f64)>)>,
    /// The colours that shapes will be seen on.
    pub on: Vec<Color>,
    pub is_loose: bool,
}

/// What a name or an object is used as, by the key it stands under.
#[derive(Clone, Copy, PartialEq)]
enum As {
    /// A layer, or what is changed about one.
    Layer { is_new: bool },
    /// Changes to the parts of a component, by their names.
    Parts,
    /// A paint, or several.
    Paint,
    /// The picture of a paint.
    Picture,
    /// Values of a component's properties.
    Values,
}

/// Where a wish of a snippet finds what it names.
struct Here<'h, 'a> {
    hands: &'h Hands<'a>,
    /// The layer it is for.
    layer: Option<&'h Path>,
}

impl Place for Here<'_, '_> {
    fn picture(&self, name: Option<&str>) -> Answer<Source> {
        let hands = self.hands;
        let asset = match (name, self.layer) {
            (Some(name), _) if is_address(name) => return Ok(Source::At(name.trim().into())),
            (Some(name), _) => hands.picture_named(name)?,
            (None, Some(layer)) => hands.picture_on(layer)?,
            (None, None) => {
                return Err(
                    "say which picture: a file, an asset, an address or a layer that shows it"
                        .to_owned(),
                );
            }
        };
        if asset.wish().is_some() {
            return Err(format!(
                "`{}` isn't there yet, so nothing can be done with it. Wait until it has landed, or \
                 say both at once, as in {{photo: \"a mug\", cut: true}}",
                asset.id
            ));
        }
        Ok(Source::Is(asset.into()))
    }

    fn color(&self, text: &str) -> Answer<Tint> {
        let text = text.trim();
        let Some(name) = text.strip_prefix('$') else {
            let color = text.parse();
            let color = color.map_err(|_| format!("\"{text}\" isn't a colour"))?;
            return Ok(Tint { color, name: None });
        };
        let table = VarTable::new(self.hands.draft.doc());
        let theme = table.theme(&Theme::default());
        let color = table.color(&Bind::Var(name.into()), &theme);
        let color = color.ok_or_else(|| format!("the design has no colour called `{text}`"))?;
        Ok(Tint {
            color,
            name: Some(name.into()),
        })
    }

    fn palette(&self) -> Vec<Tint> {
        let named = PALETTE.iter().map(|name| self.color(&format!("${name}")));
        let mut tints: Vec<Tint> = named.filter_map(Result::ok).collect();
        // A design with one of these names may mean something else by it.
        if tints.len() < 3 {
            tints.clear();
        }
        tints
    }
}

impl Hands<'_> {
    /// Puts stand-ins where a layer wants pictures that have to be found or
    /// made.
    pub(super) fn stand_in(&mut self, layer: &mut JsonMap, is_new: bool) -> Answer<()> {
        let mut json = Json::Object(std::mem::take(layer));
        self.seek(&mut json, As::Layer { is_new }, None)?;
        if let Json::Object(own) = json {
            *layer = own;
        }
        Ok(())
    }

    fn seek(&mut self, json: &mut Json, used: As, size: Option<(f64, f64)>) -> Answer<()> {
        match (used, json) {
            (_, Json::Array(all)) => all
                .iter_mut()
                .try_for_each(|own| self.seek(own, used, size)),
            (As::Layer { is_new }, Json::Object(map)) => self.seek_in_layer(map, is_new),
            (As::Parts, Json::Object(map)) => map
                .values_mut()
                .try_for_each(|own| self.seek(own, As::Layer { is_new: false }, None)),
            (As::Values, Json::Object(map)) => map.values_mut().try_for_each(|own| {
                let is_about_a_picture = matches!(&own, Json::Object(map) if is_wish(map));
                if is_about_a_picture {
                    self.seek(own, As::Paint, None)
                } else {
                    Ok(())
                }
            }),
            (As::Paint, Json::Object(map)) => self.seek_in_paint(map, size),
            (As::Paint, json) => {
                let words = json.as_str().unwrap_or_default().trim();
                let within = words
                    .strip_prefix("url(")
                    .and_then(|own| own.strip_suffix(')'));
                let name = within.unwrap_or(words).trim_matches(['"', '\'']);
                if within.is_some() || is_address(name) {
                    let id = self.brought(name, size)?;
                    *json =
                        json!({"paint": "image", "asset": id.unwrap_or_else(|| name.to_owned())});
                }
                Ok(())
            }
            (As::Picture, json) => {
                if let Some(id) = self.brought(json.as_str().unwrap_or_default(), size)? {
                    *json = json!(id);
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    fn seek_in_layer(&mut self, map: &mut JsonMap, is_new: bool) -> Answer<()> {
        lift_layer(map, is_new);
        let side = |names: [&str; 2]| names.iter().find_map(|name| map.get(*name)?.as_f64());
        let size = side(["w", "width"]).zip(side(["h", "height"]));
        for (key, value) in map.iter_mut() {
            let used = match alias(key).unwrap_or(key) {
                "children" => As::Layer { is_new: true },
                "runs" => As::Layer { is_new: false },
                "override" => As::Parts,
                "set" => As::Values,
                "fill" | "stroke" => As::Paint,
                key if PICTURES.contains(&key) => As::Picture,
                _ => continue,
            };
            self.seek(value, used, size)?;
        }
        Ok(())
    }

    fn seek_in_paint(&mut self, map: &mut JsonMap, size: Option<(f64, f64)>) -> Answer<()> {
        if is_wish(map) {
            // It may be about the picture that the paint has.
            let own = ["asset", "src", "url"].iter();
            let own: Vec<Json> = own.filter_map(|name| map.shift_remove(*name)).collect();
            let mut own = own.into_iter().rev();
            let mut wish = lift(map);
            if let Some(own) = own.next().filter(|_| !wish.contains_key("of")) {
                wish.insert("of".to_owned(), own);
            }
            let id = self.stand_in_for(wish, None, size)?;
            // How it is painted stays.
            map.shift_remove("type");
            map.shift_insert(0, "paint".to_owned(), json!("image"));
            map.shift_insert(1, "asset".to_owned(), json!(id.as_str()));
            return Ok(());
        }
        // A paint that was read keeps its old picture beside the new one.
        if let Some(Json::String(url)) = map.get("url")
            && let Some(id) = self.known(url)
        {
            map.insert("asset".to_owned(), json!(id.as_str()));
            map.shift_remove("url");
        }
        let kind = map.get("type").or_else(|| map.get("paint"));
        let is_picture = kind.is_none_or(|kind| kind == "image");
        for (key, value) in map.iter_mut() {
            match key.as_str() {
                "asset" | "src" | "url" | "image" if is_picture => {
                    self.seek(value, As::Picture, size)?;
                }
                // What a border is painted with.
                "paint" | "fill" => self.seek(value, As::Paint, size)?,
                _ => {}
            }
        }
        Ok(())
    }

    /// An asset by its ID, or by the one it had before.
    pub(super) fn known(&self, name: &str) -> Option<AssetId> {
        let id = name.trim().parse::<AssetId>().ok()?;
        if self.draft.doc().asset(&id).is_some() {
            return Some(id);
        }
        let new = self.agent.desk().easel().became(&id)?;
        self.draft.doc().asset(&new).map(|_| new)
    }

    /// Brings in a picture that is named by its file or address. `None` when
    /// it is an asset, which is there already.
    fn brought(&mut self, name: &str, size: Option<(f64, f64)>) -> Answer<Option<String>> {
        let name = name.trim();
        if is_address(name) {
            let wish = JsonMap::from_iter([("of".to_owned(), json!(name))]);
            let id = self.stand_in_for(wish, None, size)?;
            return Ok(Some(id.as_str().to_owned()));
        }
        // An ID has neither of these.
        if name.contains(['/', '.']) && !name.starts_with("data:") {
            let asset = read_picture(&self.agent.place(name))?;
            return Ok(Some(self.draft.add_asset(asset).as_str().to_owned()));
        }
        Ok(self.known(name).map(|id| id.as_str().to_owned()))
    }

    /// Reads a wish.
    fn wish(&self, map: JsonMap, layer: Option<&Path>) -> Answer<Wish> {
        let mut args = Args::new(map);
        let wish = Wish::read(&mut args, &Here { hands: self, layer })?;
        nothing_left(
            &args,
            "a picture",
            "photo, art, new, drawing, icons, cut, background, change or trace with of, pick, \
             painter, colors, style and holes",
        )?;
        Ok(wish)
    }

    /// The picture that stands in for a wish, or the picture itself when it is
    /// here already.
    fn stand_in_for(
        &mut self,
        map: JsonMap,
        layer: Option<&Path>,
        size: Option<(f64, f64)>,
    ) -> Answer<AssetId> {
        let wish = self.wish(map, layer)?;
        if let Kind::Icons { .. } = wish.kind {
            return Err(
                "icons need a layer each, as in image([cart, bell], {icons: [\"cart\", \"bell\"]})"
                    .to_owned(),
            );
        }
        if let (Kind::Is(Source::Is(asset)), false) = (&wish.kind, wish.is_cut) {
            return Ok(self.draft.add_asset(Asset::clone(asset)));
        }
        let id = self.draft.add_asset(wish.stand_in(0, size));
        self.wishes.push(Wished {
            wish,
            stand_ins: vec![id.clone()],
            is_loose: false,
        });
        Ok(id)
    }

    /// A picture by its file, its ID, or the name of a layer that shows it.
    fn picture_named(&self, name: &str) -> Answer<Asset> {
        if let Some(id) = self.known(name) {
            return self.asset(id.as_str()).map(|own| Asset::clone(&own));
        }
        if name.contains(['/', '.']) {
            return read_picture(&self.agent.place(name));
        }
        match self.draft.find(name) {
            Ok(path) => self.picture_on(&path),
            Err(_) => self.asset(name).map(|own| Asset::clone(&own)),
        }
    }

    /// The picture a layer shows.
    fn picture_on(&self, path: &Path) -> Answer<Asset> {
        let part = self.draft.part(path).map_err(said)?;
        let shown = picture_of(&part.layer);
        let shown = shown.and_then(|id| self.draft.doc().asset_anywhere(&id));
        shown
            .map(|own| Asset::clone(own))
            .ok_or_else(|| format!("{} doesn't show a picture", self.draft.called(path)))
    }

    /// Has layers show pictures that are found or made, or something done to
    /// the ones they show. Without a layer it only makes the picture.
    pub(super) fn image(&mut self, mut given: Given) -> Answer<Json> {
        let paths = self.paths(&given.any())?;
        let map = given.map()?;
        if map.contains_key("icons") {
            return self.icons(&paths, map);
        }
        if paths.is_empty() {
            let id = self.stand_in_for(map, None, None)?;
            if let Some(own) = self.wishes.last_mut()
                && own.stand_ins.contains(&id)
            {
                own.is_loose = true;
            }
            return Ok(json!([id.as_str()]));
        }
        let mut made = Vec::new();
        for path in &paths {
            let mut id = self.cut_too(path, &map)?;
            if id.is_none() {
                let size = self.size_now(path);
                let new = self.stand_in_for(map.clone(), Some(path), size)?;
                self.hang(path, &new)?;
                id = Some(new);
            }
            made.extend(id.map(|id| json!(id.as_str())));
        }
        Ok(Json::Array(made))
    }

    fn icons(&mut self, paths: &[Path], map: JsonMap) -> Answer<Json> {
        let wish = self.wish(map, None)?;
        let Kind::Icons { show, .. } = &wish.kind else {
            return Err("`icons` takes a list of what they show".to_owned());
        };
        if show.len() != paths.len() {
            return Err(format!(
                "there are {} icons for {} layers. Give one layer for each icon, in the same order",
                show.len(),
                paths.len()
            ));
        }
        let mut stand_ins = Vec::new();
        for (it, path) in paths.iter().enumerate() {
            let stand_in = wish.stand_in(it, self.size_now(path));
            stand_ins.push(self.draft.add_asset(stand_in));
        }
        self.wishes.push(Wished {
            wish,
            stand_ins: stand_ins.clone(),
            is_loose: false,
        });
        for (path, id) in paths.iter().zip(&stand_ins) {
            self.hang(path, id)?;
        }
        Ok(stand_ins.iter().map(|id| json!(id.as_str())).collect())
    }

    /// Cuts out a picture that this very snippet wants, in one go with getting
    /// it. `None` when that isn't what is asked for.
    fn cut_too(&mut self, path: &Path, map: &JsonMap) -> Answer<Option<AssetId>> {
        let is_only_cut = map.get("cut") == Some(&json!(true))
            && map.keys().all(|key| key == "cut" || key == "holes");
        if !is_only_cut {
            return Ok(None);
        }
        let shown = self.picture_on(path)?;
        let own = self.wishes.iter_mut();
        let own = own.rev().find(|own| own.stand_ins.contains(&shown.id));
        let Some(own) = own.filter(|own| !own.wish.is_shapes()) else {
            return Ok(None);
        };
        own.wish.is_cut = true;
        own.wish.holes = map.get("holes").and_then(Json::as_bool);
        // The stand-in says what is wanted, so there has to be another.
        let size = shown.size.map(|(w, h)| (f64::from(w), f64::from(h)));
        let new = own.wish.stand_in(0, size);
        let (id, _) = self.draft.swap_asset(&shown.id, new).map_err(said)?;
        own.stand_ins = vec![id.clone()];
        Ok(Some(id))
    }

    /// Fills a layer with a picture. It takes the place of the one there is, or
    /// else of the lowest paint, and what is painted over that stays.
    fn hang(&mut self, path: &Path, id: &AssetId) -> Answer<()> {
        let part = self.draft.part(path).map_err(said)?;
        let is_group = part.layer.kind == LayerKind::Group;
        let now = part.layer.get(Key::Fill).map(Value::to_json);
        drop(part);
        let is_shapes = self.wishes.last().is_some_and(|own| own.wish.is_shapes());
        let is_other = self
            .wishes
            .last()
            .is_some_and(|own| own.wish.source().is_none());
        if is_group {
            return Err(format!(
                "{} is a group, which can't be filled. Give the layer in it that shows the \
                 picture, or a new rect",
                self.draft.called(path)
            ));
        }
        let paint = json!({"paint": "image", "asset": id.as_str()});
        // Shapes take the place of a layer, and whatever is in this one stays.
        let is_full = !self.draft.doc().children(path).is_empty();
        if is_shapes && is_full {
            let (w, h) = self.size_now(path).unwrap_or((DRAWN, DRAWN));
            let layer = json!({
                "type": "rect", "place": "free", "x": 0, "y": 0, "w": w, "h": h, "fill": paint,
            });
            self.draft
                .insert_json(path, At::Start, &layer)
                .map_err(said)?;
            return Ok(());
        }
        let mut fills = match now {
            None => Vec::new(),
            Some(Json::Array(all)) => all,
            Some(one) => vec![one],
        };
        let shown = fills.iter_mut().find(|own| own["paint"] == "image");
        if let Some(Json::Object(own)) = shown {
            own.insert("asset".to_owned(), json!(id.as_str()));
            if is_other {
                // Another picture has nothing there to cut off.
                own.shift_remove("crop");
            }
        } else if let Some(lowest) = fills.first_mut() {
            *lowest = paint;
        } else {
            fills.push(paint);
        }
        let keys = JsonMap::from_iter([("fill".to_owned(), Json::Array(fills))]);
        self.draft.update(path, &keys).map_err(said)
    }

    /// How large a layer is just now.
    fn size_now(&self, path: &Path) -> Option<(f64, f64)> {
        let view = self.views.of(self.draft.doc());
        let size = view.holder(path)?.find(path)?.node.rect;
        is_a_size(&size).then_some((size.w, size.h))
    }

    /// What the easel is to make, now that everything has its size.
    pub(super) fn errands(&mut self) -> Vec<Errand> {
        let wishes = std::mem::take(&mut self.wishes);
        if wishes.is_empty() {
            return Vec::new();
        }
        let doc = self.draft.doc();
        let used = doc.references().assets;
        let view = self.views.of(doc);
        let size = |id: &AssetId| {
            let places = doc.filled_with(id);
            let boxes = places.iter().filter_map(|path| {
                let laid = view.holder(path)?;
                Some(laid.find(path)?.node.rect)
            });
            let largest = boxes
                .filter(is_a_size)
                .max_by(|one, other| (one.w * one.h).total_cmp(&(other.w * other.h)));
            largest.map(|own| (own.w, own.h))
        };
        let grounds = |stand_ins: &[AssetId]| {
            let mut all: Vec<Color> = Vec::new();
            for id in stand_ins {
                for path in doc.filled_with(id) {
                    let color = view.ground(&path, id);
                    all.extend(color.filter(|color| !all.contains(color)));
                }
            }
            all
        };
        let errands = wishes.into_iter().filter_map(|own| {
            let is_used = own.stand_ins.iter().any(|id| used.contains(id));
            // Only who draws something new can mind what is behind it.
            let on = match own.wish.kind {
                Kind::Drawing(_) | Kind::Icons { .. } => grounds(&own.stand_ins),
                _ => Vec::new(),
            };
            let stand_ins = own.stand_ins.into_iter().map(|id| {
                let size = size(&id);
                (id, size)
            });
            // Somebody may have thought better of it.
            (is_used || own.is_loose).then(|| Errand {
                wish: own.wish,
                stand_ins: stand_ins.collect(),
                on,
                is_loose: own.is_loose,
            })
        });
        errands.collect()
    }
}

fn is_a_size(own: &Rect) -> bool {
    own.w >= 1.0 && own.h >= 1.0
}

/// Lets a wish be a layer, such as `{drawing: "a bicycle", w: 200}`: a
/// rectangle that is filled with it.
fn lift_layer(map: &mut JsonMap, is_new: bool) {
    const WISHES: [&str; 6] = ["photo", "art", "new", "drawing", "trace", "cut"];
    const MORE: [&str; 11] = [
        "of",
        "from",
        "clear",
        "transparent",
        "holes",
        "pick",
        "painter",
        "colors",
        "palette",
        "style",
        "source",
    ];
    const FILLED: [&str; 9] = [
        "image",
        "img",
        "picture",
        "photo",
        "rect",
        "rectangle",
        "frame",
        "drawing",
        "ellipse",
    ];
    let kind = map.get("type").and_then(Json::as_str);
    let is_filled = kind.map_or(is_new, |kind| FILLED.contains(&kind)) || !is_new;
    let has_fill = ["fill", "fills"].iter().any(|name| map.contains_key(*name));
    let says = |name: &&str| match map.get(*name) {
        Some(Json::String(words)) => !words.is_empty(),
        Some(Json::Bool(is_on)) => *is_on && *name == "cut",
        _ => false,
    };
    let Some(kind) = WISHES.iter().find(|name| says(name)).copied() else {
        return;
    };
    if !is_filled || has_fill {
        return;
    }
    let names = WISHES.iter().chain(&MORE);
    let wish = names.filter_map(|name| {
        let value = map.shift_remove(*name)?;
        Some(((*name).to_owned(), value))
    });
    let wish: JsonMap = wish.collect();
    if is_new {
        let is_frame = map.get("type").is_some_and(|kind| kind == "frame");
        let is_round = map.get("type").is_some_and(|kind| kind == "ellipse");
        if !is_frame && !is_round {
            map.shift_insert(0, "type".to_owned(), json!("rect"));
        }
        let words = wish.get(kind).and_then(Json::as_str);
        let words = words.filter(|own| !own.contains(['/', '.', '<']));
        if let Some(words) = words.filter(|_| !map.contains_key("name")) {
            let name = words.split_whitespace().take(6).collect::<Vec<_>>();
            map.insert("name".to_owned(), json!(capital(&name.join(" "))));
        }
        let is_shapes = kind == "drawing" || kind == "trace";
        let side = |names: [&str; 2]| names.iter().find_map(|name| map.get(*name)?.as_f64());
        let (w, h) = (side(["w", "width"]), side(["h", "height"]));
        let has = |names: [&str; 2]| names.iter().any(|name| map.contains_key(*name));
        let (has_w, has_h) = (has(["w", "width"]), has(["h", "height"]));
        if is_shapes && !has_w {
            map.insert("w".to_owned(), json!(h.unwrap_or(DRAWN)));
        }
        if is_shapes && !has_h {
            map.insert("h".to_owned(), json!(w.unwrap_or(DRAWN)));
        }
    }
    map.insert("fill".to_owned(), Json::Object(wish));
}

#[cfg(test)]
#[path = "wishes_tests.rs"]
mod tests;
