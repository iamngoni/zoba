//
//  Zoba
//  document.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! A whole design, as a snapshot that is cheap to copy and compare.

use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet, HashSet},
    sync::Arc,
};

use imbl::OrdMap;
use zoba_file::{
    Asset, AssetId, Axis, Bind, Comment, File, Header, Id, JsonMap, Key, Kind, Layer, Library,
    Name, Page, PageLines, PaintKind, Path, Ref, Refs, TextValue, Theme, Value, Var, VariantAxes,
};

use crate::{expand::expand, names::titled};

/// The designs a file uses components and variables from, by the name it
/// gives each.
pub type LibraryDocs = BTreeMap<Name, Arc<Document>>;

/// A design at one moment.
#[derive(Clone, Debug)]
pub struct Document {
    pub(crate) header: Header,
    pub(crate) libraries: Arc<Vec<Library>>,
    pub(crate) axes: Arc<Vec<Axis>>,
    pub(crate) vars: Arc<Vec<Arc<Var>>>,
    pub(crate) pages: Arc<Vec<Page>>,
    pub(crate) layers: OrdMap<Id, Arc<Layer>>,
    /// The children of every page, layer and filled slot that has any, in
    /// drawing order.
    pub(crate) children: OrdMap<Path, Arc<[Id]>>,
    pub(crate) comments: OrdMap<Id, Arc<Comment>>,
    pub(crate) assets: OrdMap<AssetId, Arc<Asset>>,
    pub(crate) unknown: Arc<Vec<JsonMap>>,
    /// The designs behind `libraries` that are open. Not part of the file.
    pub(crate) linked: Arc<LibraryDocs>,
}

impl PartialEq for Document {
    /// Whether both would be saved as the same file.
    fn eq(&self, other: &Self) -> bool {
        self.header == other.header
            && self.libraries == other.libraries
            && self.axes == other.axes
            && self.vars == other.vars
            && self.pages == other.pages
            && self.layers == other.layers
            && self.children == other.children
            && self.comments == other.comments
            && self.assets == other.assets
            && self.unknown == other.unknown
    }
}

/// A component, and the design it was found in.
#[derive(Clone, Copy, Debug)]
pub struct Component<'a> {
    /// The design it belongs to.
    pub doc: &'a Document,
    /// Its outermost layer.
    pub layer: &'a Arc<Layer>,
}

/// What a design refers to.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct References {
    /// Variables, whether they exist or not.
    pub vars: BTreeSet<Name>,
    /// Anything that could be a picture, script or shader.
    pub assets: BTreeSet<AssetId>,
    /// Anything that could be a component.
    pub components: HashSet<Ref>,
}

impl Refs for References {
    fn var(&mut self, name: &Name) -> Option<Name> {
        if !self.vars.contains(name) {
            self.vars.insert(name.clone());
        }
        None
    }

    fn asset(&mut self, id: &AssetId) -> Option<AssetId> {
        if !self.assets.contains(id) {
            self.assets.insert(id.clone());
        }
        None
    }

    fn component(&mut self, of: &Ref) -> Option<Ref> {
        if !self.components.contains(of) {
            self.components.insert(of.clone());
        }
        None
    }
}

/// A way a document contradicts itself. No edit can cause one; tests look
/// for them after random edits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Broken(pub String);

impl Document {
    /// An empty design with one page.
    #[must_use]
    pub fn new(name: &str, id: Id, page: Id) -> Self {
        Self::from_file(File::new(id, name, page))
    }

    /// Takes in a file that has been read.
    #[must_use]
    pub fn from_file(file: File) -> Self {
        let mut children: BTreeMap<Path, Vec<Id>> = BTreeMap::new();
        let mut layers = OrdMap::new();
        let mut comments = OrdMap::new();
        let mut pages = Vec::with_capacity(file.pages.len());
        for page in file.pages {
            for layer in page.layers {
                children
                    .entry(layer.parent.clone())
                    .or_default()
                    .push(layer.id);
                layers.insert(layer.id, Arc::new(layer));
            }
            comments.extend(
                page.comments
                    .into_iter()
                    .map(|comment| (comment.id, Arc::new(comment))),
            );
            pages.push(page.page);
        }
        Self {
            header: file.header,
            libraries: file.libraries.into(),
            axes: file.axes.into(),
            vars: Arc::new(file.vars.into_iter().map(Arc::new).collect()),
            pages: pages.into(),
            layers,
            children: children
                .into_iter()
                .map(|(parent, ids)| (parent, Arc::from(ids)))
                .collect(),
            comments,
            assets: file
                .assets
                .into_iter()
                .map(|asset| (asset.id.clone(), Arc::new(asset)))
                .collect(),
            unknown: file.unknown.into(),
            linked: Arc::default(),
        }
    }

    /// The design with one more page, and with those of `vars` whose names it
    /// doesn't have yet. It is for layers that never become part of the file,
    /// such as the ones a script draws, so nothing may have their IDs already.
    #[must_use]
    pub fn with_page(&self, page: PageLines, vars: Vec<Var>) -> Self {
        let mut new = self.clone();
        let mut children: BTreeMap<Path, Vec<Id>> = BTreeMap::new();
        for layer in page.layers {
            children
                .entry(layer.parent.clone())
                .or_default()
                .push(layer.id);
            new.put(layer);
        }
        for (parent, ids) in children {
            new.list(&parent, ids);
        }
        Arc::make_mut(&mut new.pages).push(page.page);
        let vars: Vec<_> = vars
            .into_iter()
            .filter(|var| self.var(&var.name).is_none())
            .map(Arc::new)
            .collect();
        if !vars.is_empty() {
            Arc::make_mut(&mut new.vars).extend(vars);
        }
        new
    }

    /// The design as a file, with only the assets `keep` wants.
    #[must_use]
    pub fn to_file(&self, keep: impl Fn(&AssetId) -> bool) -> File {
        let mut pages = Vec::with_capacity(self.pages.len());
        for page in self.pages.iter() {
            let mut layers = Vec::new();
            self.walk(&page.id.into(), &mut |layer, _| {
                layers.push((**layer).clone());
                true
            });
            let mut comments: Vec<Comment> = self
                .comments
                .values()
                .filter(|comment| self.page_of(comment.on) == Some(page.id))
                .map(|comment| (**comment).clone())
                .collect();
            comments.sort_by(|a, b| (&a.first.at, a.id).cmp(&(&b.first.at, b.id)));
            pages.push(PageLines {
                page: page.clone(),
                layers,
                comments,
            });
        }
        File {
            header: self.header.clone(),
            libraries: (*self.libraries).clone(),
            axes: (*self.axes).clone(),
            vars: self.vars.iter().map(|var| (**var).clone()).collect(),
            pages,
            assets: self
                .assets
                .values()
                .filter(|asset| keep(&asset.id))
                .map(|asset| (**asset).clone())
                .collect(),
            unknown: (*self.unknown).clone(),
        }
    }

    /// Takes over every asset this design refers to but doesn't have, when
    /// `other` has it. A file leaves out what nothing uses, so a layer that
    /// comes back from an old version may miss its picture.
    pub fn borrow_assets(&mut self, other: &Self) {
        for id in self.references().assets {
            if self.asset(&id).is_none()
                && let Some(asset) = other.asset(&id)
            {
                self.assets.insert(id, Arc::clone(asset));
            }
        }
    }

    /// A picture, script or shader of the design, or else of one of its
    /// libraries.
    #[must_use]
    pub fn asset_anywhere(&self, id: &AssetId) -> Option<&Arc<Asset>> {
        /// Libraries of libraries are looked through this far.
        const DEEPEST: usize = 4;
        fn find<'a>(doc: &'a Document, id: &AssetId, depth: usize) -> Option<&'a Arc<Asset>> {
            let own = doc.asset(id);
            if own.is_some() || depth == 0 {
                return own;
            }
            doc.linked()
                .values()
                .find_map(|own| find(own, id, depth - 1))
        }
        find(self, id, DEEPEST)
    }

    /// The design's own ID.
    #[must_use]
    pub const fn id(&self) -> Id {
        self.header.id
    }

    /// Its name.
    #[must_use]
    pub const fn name(&self) -> &Name {
        &self.header.name
    }

    /// Its first line.
    #[must_use]
    pub const fn header(&self) -> &Header {
        &self.header
    }

    /// The other files it uses.
    #[must_use]
    pub fn libraries(&self) -> &[Library] {
        &self.libraries
    }

    /// The designs behind its libraries that are open.
    #[must_use]
    pub fn linked(&self) -> &LibraryDocs {
        &self.linked
    }

    /// Tells it which designs are behind its libraries.
    pub fn link(&mut self, linked: Arc<LibraryDocs>) {
        self.linked = linked;
    }

    /// The same design as it looks when nothing in it says otherwise than
    /// `theme`. Only for looking at: it isn't the design any more.
    #[must_use]
    pub fn seen_in(&self, theme: &Theme) -> Self {
        let mut doc = self.clone();
        if theme.0.is_empty() {
            return doc;
        }
        for axis in Arc::make_mut(&mut doc.axes) {
            let wanted = theme.0.get(&axis.name);
            let at = wanted.and_then(|wanted| axis.values.iter().position(|own| own == wanted));
            // The first is the one that is used.
            if let Some(at) = at {
                axis.values[..=at].rotate_right(1);
            }
        }
        doc
    }

    /// Its axes, such as light and dark.
    #[must_use]
    pub fn axes(&self) -> &[Axis] {
        &self.axes
    }

    /// Its variables, in order.
    #[must_use]
    pub fn vars(&self) -> &[Arc<Var>] {
        &self.vars
    }

    /// One variable.
    #[must_use]
    pub fn var(&self, name: &str) -> Option<&Arc<Var>> {
        self.vars.iter().find(|var| &*var.name == name)
    }

    /// Its pages, in order.
    #[must_use]
    pub fn pages(&self) -> &[Page] {
        &self.pages
    }

    /// One page.
    #[must_use]
    pub fn page(&self, id: Id) -> Option<&Page> {
        self.pages.iter().find(|page| page.id == id)
    }

    /// One layer.
    #[must_use]
    pub fn layer(&self, id: Id) -> Option<&Arc<Layer>> {
        self.layers.get(&id)
    }

    /// Every layer, in no useful order.
    pub fn layers(&self) -> impl Iterator<Item = &Arc<Layer>> {
        self.layers.values()
    }

    /// How many layers there are.
    #[must_use]
    pub fn layer_count(&self) -> usize {
        self.layers.len()
    }

    /// Everything directly inside a page, layer or slot, in drawing order.
    #[must_use]
    pub fn children(&self, parent: &Path) -> &[Id] {
        self.children.get(parent).map_or(&[], |ids| ids)
    }

    /// Its comments.
    pub fn comments(&self) -> impl Iterator<Item = &Arc<Comment>> {
        self.comments.values()
    }

    /// One comment.
    #[must_use]
    pub fn comment(&self, id: Id) -> Option<&Arc<Comment>> {
        self.comments.get(&id)
    }

    /// Its pictures, scripts and shaders.
    pub fn assets(&self) -> impl Iterator<Item = &Arc<Asset>> {
        self.assets.values()
    }

    /// One asset.
    #[must_use]
    pub fn asset(&self, id: &AssetId) -> Option<&Arc<Asset>> {
        self.assets.get(id)
    }

    /// Whether an ID is used for anything.
    #[must_use]
    pub fn knows(&self, id: Id) -> bool {
        self.layers.contains_key(&id) || self.comments.contains_key(&id) || self.page(id).is_some()
    }

    /// The page a layer is on, or the page itself.
    #[must_use]
    pub fn page_of(&self, id: Id) -> Option<Id> {
        let mut at = id;
        loop {
            match self.layers.get(&at) {
                Some(layer) => at = layer.parent.first(),
                None => return self.page(at).map(|page| page.id),
            }
        }
    }

    /// The layer directly on the page that holds this one, or this one.
    #[must_use]
    pub fn top_of(&self, id: Id) -> Option<Id> {
        let mut at = id;
        loop {
            let above = self.layers.get(&at)?.parent.first();
            if !self.layers.contains_key(&above) {
                return Some(at);
            }
            at = above;
        }
    }

    /// What to call a layer: its name, or the words in it, or the name of the
    /// icon or component it shows. `None` when it has none of these.
    #[must_use]
    pub fn title<'a>(&'a self, layer: &'a Layer) -> Option<Cow<'a, str>> {
        let name = |layer: &'a Layer| match layer.get(Key::Name) {
            Some(Value::Words(name)) => Some(Cow::from(&**name)),
            _ => None,
        };
        name(layer)
            .or_else(|| words_of(layer))
            .or_else(|| match layer.get(Key::Icon) {
                Some(Value::Name(Bind::Is(icon))) => Some(Cow::from(&**icon)),
                _ => None,
            })
            .or_else(|| name(self.component(of(layer)?)?.layer))
    }

    /// A page, a layer or a part of a use in words, with where it is, such as
    /// `frame "Bills" (k3Pw9xQa)`.
    #[must_use]
    pub fn called(&self, path: &Path) -> String {
        let id = path.first();
        if let Some(page) = self.page(id) {
            return format!("page \"{}\"", page.name);
        }
        let Some(layer) = self.layer(id) else {
            return path.to_string();
        };
        if path.as_id().is_none()
            && let Some(whole) = expand(self, id)
            && let Some(part) = whole.find(path)
        {
            let kind = if part.of.is_some() {
                "use"
            } else {
                part.layer.kind.name()
            };
            return format!(
                "{} ({path})",
                titled(kind, &self.title(&part.layer).unwrap_or_default())
            );
        }
        // A use without a name of its own goes by its component's.
        let kind = if layer.kind == Kind::Use && layer.get(Key::Name).is_none() {
            "use of"
        } else {
            layer.kind.name()
        };
        match self.title(layer) {
            Some(title) => format!("{} ({path})", titled(kind, &title)),
            None => format!("{} ({path})", layer.kind.name()),
        }
    }

    /// The layers that hold this one, nearest first.
    pub fn above(&self, id: Id) -> impl Iterator<Item = &Arc<Layer>> {
        let mut at = id;
        std::iter::from_fn(move || {
            let above = self.layers.get(&at)?.parent.first();
            at = above;
            self.layers.get(&above)
        })
    }

    /// Whether `id` is `holder`, or anywhere inside it.
    #[must_use]
    pub fn is_inside(&self, id: Id, holder: Id) -> bool {
        id == holder
            || self.above(id).any(|layer| layer.id == holder)
            || self.page_of(id) == Some(holder)
    }

    /// The slots of a use that have been filled, and its replaced parts.
    pub(crate) fn filled(&self, id: Id) -> impl Iterator<Item = (&Path, &Arc<[Id]>)> {
        let start = Path::from(id);
        self.children
            .range(start.clone()..)
            .take_while(move |(path, _)| path.first() == id)
            .filter(move |(path, _)| **path != start)
    }

    /// Visits everything inside `parent`, parents before children, with how
    /// deep each is. Stops going further in where `visit` returns `false`.
    pub fn walk(&self, parent: &Path, visit: &mut impl FnMut(&Arc<Layer>, usize) -> bool) {
        self.visit(
            self.children(parent)
                .iter()
                .rev()
                .map(|id| (*id, 0))
                .collect(),
            visit,
        );
    }

    /// Visits everything inside a layer, what fills its slots included.
    pub fn walk_in(&self, id: Id, visit: &mut impl FnMut(&Arc<Layer>, usize) -> bool) {
        let mut inside: Vec<(Id, usize)> = self
            .children(&id.into())
            .iter()
            .map(|id| (*id, 0))
            .collect();
        inside.extend(
            self.filled(id)
                .flat_map(|(_, ids)| ids.iter())
                .map(|id| (*id, 0)),
        );
        inside.reverse();
        self.visit(inside, visit);
    }

    fn visit(
        &self,
        mut waiting: Vec<(Id, usize)>,
        visit: &mut impl FnMut(&Arc<Layer>, usize) -> bool,
    ) {
        while let Some((id, depth)) = waiting.pop() {
            let Some(layer) = self.layers.get(&id) else {
                continue;
            };
            if visit(layer, depth) {
                let from = waiting.len();
                waiting.extend(self.children(&id.into()).iter().map(|id| (*id, depth + 1)));
                if layer.kind == Kind::Use {
                    waiting.extend(
                        self.filled(id)
                            .flat_map(|(_, ids)| ids.iter())
                            .map(|id| (*id, depth + 1)),
                    );
                }
                waiting[from..].reverse();
            }
        }
    }

    /// A layer's line of IDs from the page down, for sorting by drawing order.
    #[must_use]
    pub fn place_in_order(&self, id: Id) -> Vec<usize> {
        let mut places = Vec::new();
        let mut at = id;
        while let Some(layer) = self.layers.get(&at) {
            places.push(
                self.children(&layer.parent)
                    .iter()
                    .position(|child| *child == at)
                    .unwrap_or(0),
            );
            at = layer.parent.first();
        }
        places.push(
            self.pages
                .iter()
                .position(|page| page.id == at)
                .unwrap_or(0),
        );
        places.reverse();
        places
    }

    /// The component a reference points to, before any variant is picked.
    #[must_use]
    pub fn component(&self, of: &Ref) -> Option<Component<'_>> {
        let doc = match &of.library {
            None => self,
            Some(library) => self.library_doc(library)?,
        };
        doc.layers.get(&of.id).map(|layer| Component { doc, layer })
    }

    /// The design behind a library's name. `kit:base` is what `kit` calls
    /// `base`.
    fn library_doc(&self, name: &str) -> Option<&Self> {
        if let Some(doc) = self.linked.get(name) {
            return Some(doc);
        }
        let (first, rest) = name.split_once(':')?;
        self.linked.get(first)?.library_doc(rest)
    }

    /// What this design calls another one that it can reach through its
    /// libraries.
    pub(crate) fn name_for(&self, doc: &Self) -> Option<Name> {
        let mut waiting: Vec<(String, &Self)> = self
            .linked
            .iter()
            .map(|(name, doc)| (name.to_string(), &**doc))
            .collect();
        let mut seen = 0;
        while seen < waiting.len() && seen < 1000 {
            let (name, found) = waiting[seen].clone();
            if std::ptr::eq(found, doc) {
                return Some(name.into());
            }
            waiting.extend(
                found
                    .linked
                    .iter()
                    .map(|(inner, doc)| (format!("{name}:{inner}"), &**doc)),
            );
            seen += 1;
        }
        None
    }

    /// Every component in this file, in drawing order. A set of variants
    /// counts as one, and its variants are left out.
    #[must_use]
    pub fn components(&self) -> Vec<&Arc<Layer>> {
        let mut found: Vec<&Arc<Layer>> = self
            .layers
            .values()
            .filter(|layer| layer.is_component() || axes_of(layer).is_some())
            .filter(|layer| self.variant_set(layer).is_none())
            .collect();
        found.sort_by_cached_key(|layer| self.place_in_order(layer.id));
        found
    }

    /// The set of variants a component is one of.
    #[must_use]
    pub fn variant_set(&self, component: &Layer) -> Option<&Arc<Layer>> {
        let holder = self.layers.get(&component.parent.as_id()?)?;
        (component.is_component() && axes_of(holder).is_some()).then_some(holder)
    }

    /// The variants in a set, in order.
    pub fn variants(&self, set: Id) -> impl Iterator<Item = &Arc<Layer>> + Clone {
        self.children(&set.into())
            .iter()
            .filter_map(|id| self.layers.get(id))
            .filter(|layer| layer.is_component())
    }

    /// Everything a use shows is in the subtree of this layer: the component,
    /// or the variant of it that fits `wanted` best.
    #[must_use]
    pub fn shown_by<'a>(&'a self, of: &Ref, wanted: Option<&Theme>) -> Option<Component<'a>> {
        let found = self.component(of)?;
        let Some(axes) = axes_of(found.layer) else {
            return Some(found);
        };
        let value = |axis: &Name, values: &[Name]| {
            wanted
                .and_then(|wanted| wanted.0.get(axis))
                .or_else(|| values.first())
                .cloned()
        };
        let wanted = Theme(
            axes.0
                .iter()
                .filter_map(|(axis, values)| Some((axis.clone(), value(axis, values)?)))
                .collect(),
        );
        let mut variants = found.doc.variants(found.layer.id);
        let first = variants.clone().next()?;
        let layer = variants
            .find(|layer| variant_of(layer).is_none_or(|variant| variant.holds_in(&wanted)))
            .unwrap_or(first);
        Some(Component {
            doc: found.doc,
            layer,
        })
    }

    /// Whether something can be put in `parent`, as far as the file goes.
    pub(crate) fn has_room(&self, parent: &Path) -> bool {
        match parent.as_id() {
            Some(id) => self.page(id).is_some() || self.layer(id).is_some(),
            None => self
                .layer(parent.first())
                .is_some_and(|layer| layer.kind == Kind::Use),
        }
    }

    /// Every layer that shows a component, or a variant of it, or swaps it in
    /// somewhere inside.
    #[must_use]
    pub fn uses_of(&self, component: Id) -> Vec<Id> {
        struct Uses {
            component: Id,
            set: Option<Id>,
            found: bool,
        }
        impl Refs for Uses {
            fn component(&mut self, of: &Ref) -> Option<Ref> {
                self.found |=
                    of.library.is_none() && (of.id == self.component || Some(of.id) == self.set);
                None
            }
        }
        let set = self
            .layer(component)
            .and_then(|layer| self.variant_set(layer))
            .map(|set| set.id);
        self.layers
            .values()
            .filter(|layer| layer.kind == Kind::Use)
            .filter(|layer| {
                let mut uses = Uses {
                    component,
                    set,
                    found: false,
                };
                for key in [Key::Of, Key::Set, Key::Override] {
                    if let Some(value) = layer.get(key) {
                        value.map_refs(&mut uses);
                    }
                }
                uses.found
            })
            .map(|layer| layer.id)
            .collect()
    }

    /// Every layer that follows a variable, in no useful order. Those that
    /// follow one that follows it are not among them.
    #[must_use]
    pub fn followers(&self, name: &str) -> Vec<Id> {
        struct Looks<'a> {
            name: &'a str,
            found: bool,
        }
        impl Refs for Looks<'_> {
            fn var(&mut self, name: &Name) -> Option<Name> {
                self.found |= **name == *self.name;
                None
            }
        }
        let follows = |layer: &&Arc<Layer>| {
            let mut looks = Looks { name, found: false };
            layer.map_refs(&mut looks);
            looks.found
        };
        let all = self.layers.values().filter(follows);
        all.map(|layer| layer.id).collect()
    }

    /// The layers that are filled with a picture, and the parts of components
    /// in use that are.
    #[must_use]
    pub fn filled_with(&self, picture: &AssetId) -> Vec<Path> {
        let shows = |fill: Option<&Value>| {
            let Some(Value::Paints(paints)) = fill else {
                return false;
            };
            paints.0.iter().any(
                |paint| matches!(&paint.kind, PaintKind::Image { asset, .. } if asset == picture),
            )
        };
        let mut found = Vec::new();
        for layer in self.layers.values() {
            if shows(layer.get(Key::Fill)) {
                found.push(layer.id.into());
            }
            if let Some(Value::Overrides(parts)) = layer.get(Key::Override) {
                let parts = parts.0.iter();
                let parts = parts.filter(|(_, own)| shows(own.get(Key::Fill)));
                found.extend(parts.map(|(part, _)| Path::from(layer.id).join_all(part)));
            }
        }
        found
    }

    /// Everything the layers, pages and variables refer to.
    #[must_use]
    pub fn references(&self) -> References {
        let mut found = References::default();
        for layer in self.layers.values() {
            layer.map_refs(&mut found);
        }
        for var in self.vars.iter() {
            for value in std::iter::once(&var.value).chain(var.when.iter().map(|(_, value)| value))
            {
                value.map_refs(&mut found);
            }
        }
        for background in self
            .pages
            .iter()
            .filter_map(|page| page.background.as_ref())
        {
            found.vars.extend(background.variable().cloned());
        }
        found
    }

    /// Puts a layer in, or a new version of it. Says nothing about where it is
    /// among its siblings.
    pub(crate) fn put(&mut self, layer: impl Into<Arc<Layer>>) {
        let layer = layer.into();
        self.layers.insert(layer.id, layer);
    }

    /// Sets what is directly inside a page, layer or slot.
    pub(crate) fn list(&mut self, parent: &Path, ids: Vec<Id>) {
        if ids.is_empty() {
            self.children.remove(parent);
        } else {
            self.children.insert(parent.clone(), ids.into());
        }
    }

    /// Takes a layer off its parent's list.
    pub(crate) fn unlist(&mut self, id: Id) {
        if let Some(parent) = self.layers.get(&id).map(|layer| layer.parent.clone()) {
            let left = self
                .children(&parent)
                .iter()
                .copied()
                .filter(|child| *child != id)
                .collect();
            self.list(&parent, left);
        }
    }

    /// Puts a layer that is on no list into `parent`, before whatever is at
    /// `at` now.
    pub(crate) fn attach(&mut self, id: Id, parent: &Path, at: usize) {
        let mut ids = self.children(parent).to_vec();
        ids.insert(at.min(ids.len()), id);
        self.list(parent, ids);
        if let Some(layer) = self.layers.get(&id).filter(|layer| layer.parent != *parent) {
            let mut layer = (**layer).clone();
            layer.parent = parent.clone();
            self.put(layer);
        }
    }

    /// Everything inside a layer, itself first.
    pub(crate) fn subtree(&self, id: Id) -> Vec<Arc<Layer>> {
        let mut found: Vec<Arc<Layer>> = self.layers.get(&id).cloned().into_iter().collect();
        self.walk_in(id, &mut |layer, _| {
            found.push(Arc::clone(layer));
            true
        });
        found
    }

    /// Removes a layer, everything inside it, and the comments on any of it.
    pub(crate) fn cut(&mut self, id: Id) -> Vec<Arc<Layer>> {
        let gone = self.subtree(id);
        self.unlist(id);
        for layer in &gone {
            let slots: Vec<Path> = self
                .filled(layer.id)
                .map(|(path, _)| path.clone())
                .collect();
            for slot in slots {
                self.children.remove(&slot);
            }
            self.children.remove(&Path::from(layer.id));
            self.layers.remove(&layer.id);
        }
        if !self.comments.is_empty() {
            let on: Vec<Id> = self
                .comments
                .values()
                .filter(|comment| gone.iter().any(|layer| layer.id == comment.on))
                .map(|comment| comment.id)
                .collect();
            for comment in on {
                self.comments.remove(&comment);
            }
        }
        gone
    }

    /// Looks for contradictions.
    ///
    /// # Errors
    ///
    /// Says what the first one is.
    pub fn check(&self) -> Result<(), Broken> {
        let broken = |what: String| Err(Broken(what));
        let mut listed = 0;
        for (parent, ids) in &self.children {
            if ids.is_empty() {
                return broken(format!("{parent} has an empty list of children"));
            }
            let first = parent.first();
            if self.page(first).is_none() && !self.layers.contains_key(&first) {
                return broken(format!("{parent} has children but isn't there"));
            }
            for id in ids.iter() {
                listed += 1;
                match self.layers.get(id) {
                    None => return broken(format!("{parent} lists {id}, which isn't there")),
                    Some(layer) if layer.parent != *parent => {
                        return broken(format!(
                            "{id} says it is in {}, not {parent}",
                            layer.parent
                        ));
                    }
                    Some(layer) if layer.id != *id => {
                        return broken(format!("{id} is stored as {}", layer.id));
                    }
                    Some(_) => {}
                }
            }
        }
        if listed != self.layers.len() {
            return broken(format!(
                "{listed} layers are listed, but there are {}",
                self.layers.len()
            ));
        }
        let mut reached = 0;
        for page in self.pages.iter() {
            self.walk(&page.id.into(), &mut |_, _| {
                reached += 1;
                reached <= listed
            });
        }
        if reached != listed {
            return broken(format!(
                "{reached} of {listed} layers can be reached from a page"
            ));
        }
        for comment in self.comments.values() {
            if self.page_of(comment.on).is_none() {
                return broken(format!(
                    "comment {} is on {}, which isn't there",
                    comment.id, comment.on
                ));
            }
        }
        if self.pages.is_empty() {
            broken("there are no pages".into())
        } else {
            Ok(())
        }
    }
}

/// The words a layer has, when they aren't a variable's.
#[must_use]
pub fn words_of(layer: &Layer) -> Option<Cow<'_, str>> {
    match (layer.get(Key::Text), layer.get(Key::Runs)) {
        (Some(Value::Text(TextValue::Is(words))), _) => Some(Cow::from(&**words)),
        (_, Some(Value::Runs(runs))) => {
            Some(runs.iter().map(|run| &*run.text).collect::<String>().into())
        }
        _ => None,
    }
}

/// The axes a layer's variants differ in, when it is a set of variants.
#[must_use]
pub(crate) fn axes_of(layer: &Layer) -> Option<&VariantAxes> {
    match layer.get(Key::Variants) {
        Some(Value::VariantAxes(axes)) => Some(axes),
        _ => None,
    }
}

/// Which variant a component is, or a use asks for.
#[must_use]
pub(crate) fn variant_of(layer: &Layer) -> Option<&Theme> {
    match layer.get(Key::Variant) {
        Some(Value::Theme(variant)) => Some(variant),
        _ => None,
    }
}

/// The component a use shows.
#[must_use]
pub(crate) fn of(layer: &Layer) -> Option<&Ref> {
    match layer.get(Key::Of) {
        Some(Value::Ref(of)) => Some(of),
        _ => None,
    }
}

#[cfg(test)]
#[path = "document_tests.rs"]
mod tests;
