//
//  Zoba
//  fonts.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The typefaces text is set in.
//!
//! A family comes from the first place that has it: Zoba itself (Inter), a
//! [`FontSource`] such as the Google Fonts cache, or the system. Text in a family
//! nobody has is set in Inter, and [`Fonts::missing`] names it.

#[cfg_attr(target_os = "macos", path = "fonts/mac.rs")]
#[cfg_attr(target_os = "linux", path = "fonts/linux.rs")]
#[cfg_attr(windows, path = "fonts/windows.rs")]
mod system;

use std::{
    collections::{BTreeMap, HashMap},
    sync::{
        Arc, Condvar, Mutex, PoisonError, RwLock, Weak,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

use skia_safe::{
    Data, Font, FontArguments, FontMgr, FourByteTag, Typeface,
    font_arguments::{VariationPosition, variation_position::Coordinate},
    font_style::{Slant, Width},
};
use zoba_doc::{FONT, TextStyle};
use zoba_file::Real;

pub(crate) use self::system::{in_its_file, own_name};

/// Zoba's own font, upright and slanted.
pub(crate) const INTER: [&[u8]; 2] = [
    include_bytes!("../assets/Inter.ttf"),
    include_bytes!("../assets/Inter-Italic.ttf"),
];

/// From this weight on, text counts as bold and a lighter face is thickened.
const BOLD: f32 = 600.0;

/// The size a font from a file is drawn for when nobody says. Google serves
/// every family for this size, whatever the font itself would take.
const OPTICAL_SIZE: f32 = 14.0;

/// What a source has for a family.
#[derive(Clone, Debug)]
pub enum Supply {
    /// Its font files.
    Files(Vec<Arc<[u8]>>),
    /// They are on their way, and will be handed to [`Fonts::add`].
    Coming,
    /// It doesn't know the family.
    Unknown,
}

/// Somewhere font families come from.
pub trait FontSource: Send + Sync {
    /// Asked once for each family a design names. It must not wait for the
    /// network: it says [`Supply::Coming`] and hands the files over later.
    fn family(&self, name: &str) -> Supply;
}

/// No source at all: only Inter and what the system has.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoSource;

impl FontSource for NoSource {
    fn family(&self, _: &str) -> Supply {
        Supply::Unknown
    }
}

/// How far a family has got.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    /// The source is being asked. Nobody sets text in it yet.
    Asked,
    Here,
    Coming,
    Missing,
}

/// What an axis is when nobody asks for anything.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Usual {
    /// What the font itself says.
    Own,
    Is(f32),
    /// The size of the letters.
    Size,
}

/// An axis of a variable font.
struct Axis {
    tag: FourByteTag,
    min: f32,
    max: f32,
    /// What the font itself takes.
    own: f32,
    usual: Usual,
}

/// Something about a font that can be set apart from its weight, such as how
/// wide it is.
#[derive(Clone, Debug, PartialEq)]
pub struct FontAxis {
    /// What the font calls it, such as `wdth`.
    pub tag: String,
    /// The least it can be.
    pub min: f32,
    /// The most it can be.
    pub max: f32,
    /// What it is when nobody asks for anything. `None` when that is the size
    /// of the letters.
    pub usual: Option<f32>,
}

/// One font file, or one style of a font of the system.
struct Face {
    typeface: Typeface,
    /// The lightest and heaviest it can be.
    weight: (f32, f32),
    italic: bool,
    axes: Vec<Axis>,
}

impl Face {
    /// A typeface, and the size it is drawn for when nobody says. That has to
    /// be told, because Skia takes 12 for all of them.
    fn new(typeface: Typeface, optical_size: Usual) -> Self {
        let axes: Vec<_> = typeface
            .variation_design_parameters()
            .unwrap_or_default()
            .iter()
            .filter(|axis| axis.min < axis.max)
            .map(|axis| Axis {
                tag: axis.tag,
                min: axis.min,
                max: axis.max,
                own: axis.def,
                usual: match name(axis.tag).as_str() {
                    "opsz" => optical_size,
                    // Google serves Fraunces without its wonky letters.
                    "WONK" => Usual::Is(0.0),
                    _ => Usual::Own,
                },
            })
            .collect();
        let style = typeface.font_style();
        #[expect(clippy::cast_precision_loss, reason = "weights go up to 1000")]
        let own = *style.weight() as f32;
        let weight = axes
            .iter()
            .find(|axis| axis.tag == Coordinate::wght)
            .map_or((own, own), |axis| (axis.min, axis.max));
        Self {
            weight,
            italic: style.slant() != Slant::Upright,
            typeface,
            axes,
        }
    }

    fn read(data: Data) -> Option<Self> {
        let typeface = system(|fonts| fonts.new_from_data(data, None))?;
        Some(Self::new(typeface, Usual::Is(OPTICAL_SIZE)))
    }

    /// One of the system's own. A Mac's look different at every size, there and in
    /// browsers.
    fn of_system(typeface: Typeface) -> Self {
        Self::new(typeface, Usual::Size)
    }

    /// Whether it looks different at another size.
    fn follows_size(&self, style: &TextStyle) -> bool {
        self.axes.iter().any(|axis| {
            axis.usual == Usual::Size && !style.axes.contains_key(name(axis.tag).as_str())
        })
    }

    /// How badly it suits a weight, by the rules CSS uses. Lower is better.
    fn misfit(&self, weight: f32) -> (u8, f32) {
        let (min, max) = self.weight;
        let (heavier, lighter) = (min - weight, weight - max);
        if heavier <= 0.0 && lighter <= 0.0 {
            return (0, 0.0);
        }
        let first_heavier = weight > 500.0 || (weight >= 400.0 && min <= 500.0);
        match (heavier > 0.0, first_heavier) {
            (true, true) => (1, heavier),
            (false, false) if weight < 400.0 => (1, lighter),
            (false, _) => (2, lighter),
            (true, false) => (3, heavier),
        }
    }

    /// This face with a style's weight, slant and axes.
    fn cut(&self, style: &TextStyle) -> Typeface {
        let leans = style.italic && !self.italic;
        let at: Vec<_> = self
            .axes
            .iter()
            .filter_map(|axis| {
                let asked = style.axes.get(name(axis.tag).as_str());
                #[expect(clippy::cast_possible_truncation, reason = "axes are small numbers")]
                let value = match (asked, axis.tag, axis.usual) {
                    (Some(value), ..) => value.get() as f32,
                    (None, Coordinate::wght, _) => style.weight,
                    (None, Coordinate::ital, _) if leans => 1.0,
                    (None, Coordinate::slnt, _) if leans => axis.min,
                    (None, _, Usual::Is(value)) => value,
                    (None, _, Usual::Size) => style.size,
                    (None, _, Usual::Own) => return None,
                };
                Some(Coordinate {
                    axis: axis.tag,
                    value: value.clamp(axis.min, axis.max),
                })
            })
            .collect();
        if at.is_empty() {
            return self.typeface.clone();
        }
        let arguments = FontArguments::new()
            .set_variation_design_position(VariationPosition { coordinates: &at });
        self.typeface
            .clone_with_arguments(&arguments)
            .unwrap_or_else(|| self.typeface.clone())
    }

    fn can_lean(&self) -> bool {
        self.italic
            || self
                .axes
                .iter()
                .any(|axis| axis.tag == Coordinate::ital || axis.tag == Coordinate::slnt)
    }
}

/// An axis tag as people write it, such as `wght`.
fn name(tag: FourByteTag) -> String {
    tag.to_be_bytes().map(char::from).iter().collect()
}

struct Family {
    name: Arc<str>,
    faces: Vec<Face>,
    state: State,
}

impl Family {
    fn new(name: &str, faces: Vec<Face>, state: State) -> Arc<Self> {
        Arc::new(Self {
            name: name.into(),
            faces,
            state,
        })
    }

    /// What the system has of a family.
    fn on_system(name: &str) -> Arc<Self> {
        let faces = from_system(name);
        let state = if faces.is_empty() || is_only_like_it(name, &faces) {
            State::Missing
        } else {
            State::Here
        };
        Self::new(name, faces, state)
    }

    fn best(&self, style: &TextStyle) -> Option<&Face> {
        let suits = |face: &&Face| face.italic == style.italic;
        let narrow = self.faces.iter().any(|face| suits(&face));
        self.faces
            .iter()
            .filter(|face| !narrow || suits(face))
            .min_by(|a, b| {
                let (a, b) = (a.misfit(style.weight), b.misfit(style.weight));
                a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))
            })
    }
}

/// The exact typeface for a style, and what has to be faked because the family
/// has no such face.
#[derive(Clone, Debug)]
pub(crate) struct Pick {
    /// What a paragraph calls it.
    pub alias: Arc<str>,
    pub typeface: Typeface,
    pub fake_bold: bool,
    pub fake_italic: bool,
}

#[derive(PartialEq, Eq, Hash)]
struct PickKey {
    font: Arc<str>,
    weight: u32,
    italic: bool,
    axes: Arc<BTreeMap<Arc<str>, Real>>,
    /// Only for a face that looks different at every size.
    size: Option<u32>,
}

struct Store {
    source: Box<dyn FontSource>,
    families: RwLock<HashMap<String, Arc<Family>>>,
    picks: RwLock<HashMap<PickKey, Pick>>,
    /// Held while the source is asked for a family.
    asking: Mutex<()>,
    version: AtomicU64,
    /// Numbers the aliases, which are never used twice.
    next: AtomicU64,
    /// Tells those who wait that a family arrived, or never will.
    arrival: (Mutex<()>, Condvar),
}

/// Every typeface Zoba can set text in. Clones share the same fonts.
#[derive(Clone)]
pub struct Fonts(Arc<Store>);

/// Fonts that somebody else keeps, for a source that hands families over later.
#[derive(Clone)]
pub struct WeakFonts(Weak<Store>);

impl WeakFonts {
    /// The fonts, unless nobody uses them any more.
    #[must_use]
    pub fn upgrade(&self) -> Option<Fonts> {
        self.0.upgrade().map(Fonts)
    }
}

impl Default for Fonts {
    fn default() -> Self {
        Self::new(NoSource)
    }
}

impl Fonts {
    /// Fonts from a source, the system, and Zoba itself.
    #[must_use]
    pub fn new(source: impl FontSource + 'static) -> Self {
        let fonts = Self(Arc::new(Store {
            source: Box::new(source),
            families: RwLock::default(),
            picks: RwLock::default(),
            asking: Mutex::default(),
            version: AtomicU64::new(0),
            next: AtomicU64::new(0),
            arrival: (Mutex::default(), Condvar::default()),
        }));
        let faces = INTER.map(|bytes| Face::read(Data::new_with_owner(bytes)));
        fonts.keep(Family::new(
            FONT,
            faces.into_iter().flatten().collect(),
            State::Here,
        ));
        fonts
    }

    /// Goes up when text may look different from before, because a family
    /// arrived.
    #[must_use]
    pub fn version(&self) -> u64 {
        self.0.version.load(Ordering::Acquire)
    }

    /// Adds a family, or replaces it. `false` when none of the files is a font.
    #[must_use]
    pub fn add(&self, name: &str, files: &[Arc<[u8]>]) -> bool {
        let faces = read_faces(files);
        if faces.is_empty() {
            return false;
        }
        self.arrive(Family::new(name, faces, State::Here));
        true
    }

    /// Says that a family that was on its way isn't coming.
    pub fn give_up(&self, name: &str) {
        let coming = self
            .known(name)
            .filter(|family| matches!(family.state, State::Asked | State::Coming));
        if let Some(family) = coming {
            self.arrive(Family::on_system(&family.name));
        }
    }

    /// Families designs asked for that nobody has.
    #[must_use]
    pub fn missing(&self) -> Vec<Arc<str>> {
        self.in_state(State::Missing)
    }

    /// Families that are still on their way.
    #[must_use]
    pub fn coming(&self) -> Vec<Arc<str>> {
        let mut names = self.in_state(State::Coming);
        names.extend(self.in_state(State::Asked));
        names.sort();
        names
    }

    /// Waits until no family is on its way. `false` when that takes longer than
    /// `most`.
    #[must_use]
    pub fn wait(&self, most: Duration) -> bool {
        let until = Instant::now() + most;
        let (lock, arrival) = &self.0.arrival;
        let mut waiting = lock.lock().unwrap_or_else(PoisonError::into_inner);
        while !self.coming().is_empty() {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            (waiting, _) = arrival
                .wait_timeout(waiting, left)
                .unwrap_or_else(PoisonError::into_inner);
        }
        true
    }

    /// Whether text in one of these families may still change, because the
    /// family is on its way. Each can be a list, such as `Geist, sans-serif`.
    pub fn is_coming<'a>(&self, lists: impl IntoIterator<Item = &'a str>) -> bool {
        let is_coming = |name: &str| {
            let family = self.known(name);
            family.is_some_and(|family| family.state == State::Coming)
        };
        lists.into_iter().any(|list| names(list).any(is_coming))
    }

    /// Waits until something has changed since `version`, for at most this
    /// long.
    pub fn wait_past(&self, version: u64, most: Duration) {
        let until = Instant::now() + most;
        let (lock, arrival) = &self.0.arrival;
        let mut waiting = lock.lock().unwrap_or_else(PoisonError::into_inner);
        while self.version() == version {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return;
            }
            (waiting, _) = arrival
                .wait_timeout(waiting, left)
                .unwrap_or_else(PoisonError::into_inner);
        }
    }

    /// A handle that doesn't keep the fonts alive.
    #[must_use]
    pub fn downgrade(&self) -> WeakFonts {
        WeakFonts(Arc::downgrade(&self.0))
    }

    /// Whether text in this family is set in it, or would be once it arrives.
    #[must_use]
    pub fn has(&self, name: &str) -> bool {
        names(name).any(|name| self.family(name).state != State::Missing)
    }

    /// What can be set about the first font of a list that somebody has, apart
    /// from its weight.
    #[must_use]
    pub fn axes(&self, list: &str) -> Vec<FontAxis> {
        let mut families = names(list).map(|name| self.family(name));
        let family = families.find(|family| !family.faces.is_empty());
        let axes = family.iter().flat_map(|family| &family.faces);
        let axes = axes.take(1).flat_map(|face| &face.axes);
        axes.filter(|axis| axis.tag != Coordinate::wght)
            .map(|axis| FontAxis {
                tag: name(axis.tag),
                min: axis.min,
                max: axis.max,
                usual: match axis.usual {
                    Usual::Own => Some(axis.own),
                    Usual::Is(value) => Some(value.clamp(axis.min, axis.max)),
                    Usual::Size => None,
                },
            })
            .collect()
    }

    /// The typeface for a style.
    pub(crate) fn pick(&self, style: &TextStyle) -> Pick {
        let key = |size: Option<u32>| PickKey {
            font: style.font.clone(),
            weight: style.weight.to_bits(),
            italic: style.italic,
            axes: style.axes.clone(),
            size,
        };
        let size = Some(style.size.to_bits());
        {
            let picks = read(&self.0.picks);
            if let Some(pick) = picks.get(&key(None)).or_else(|| picks.get(&key(size))) {
                return pick.clone();
            }
        }
        let version = self.version();
        let family = names(&style.font)
            .map(|name| self.family(name))
            .find(|family| !family.faces.is_empty())
            .unwrap_or_else(|| self.family(FONT));
        let face = family.best(style);
        let size = size.filter(|_| face.is_some_and(|face| face.follows_size(style)));
        let pick = match face {
            Some(face) => Pick {
                alias: self.alias(&family.name),
                typeface: face.cut(style),
                fake_bold: style.weight >= BOLD && face.weight.1 < BOLD,
                fake_italic: style.italic && !face.can_lean(),
            },
            // Only if Inter itself can't be read, which the tests rule out.
            None => Pick {
                alias: self.alias("nothing"),
                typeface: Font::default().typeface(),
                fake_bold: false,
                fake_italic: false,
            },
        };
        let mut picks = write(&self.0.picks);
        // A family that arrived in the meantime may have been the better one.
        if self.version() != version {
            return pick;
        }
        picks.entry(key(size)).or_insert(pick).clone()
    }

    /// An icon font drawn with lines of some weight, once it is here.
    pub(crate) fn symbols(&self, family: &str, weight: f32, is_filled: bool) -> Option<Typeface> {
        let family = self.family(family);
        let face = family.faces.first()?;
        let real = |value: f32| Real::new(f64::from(value));
        let axes: BTreeMap<Arc<str>, Real> = [
            ("FILL", real(if is_filled { 1.0 } else { 0.0 })),
            ("GRAD", real(0.0)),
            ("opsz", real(24.0)),
            ("wght", real(weight)),
        ]
        .into_iter()
        .filter_map(|(axis, value)| Some((axis.into(), value?)))
        .collect();
        Some(face.cut(&TextStyle {
            axes: axes.into(),
            ..TextStyle::default()
        }))
    }

    fn alias(&self, name: &str) -> Arc<str> {
        let number = self.0.next.fetch_add(1, Ordering::Relaxed);
        format!("{name}#{number}").into()
    }

    /// A family, looked for in the source and on the system the first time.
    fn family(&self, name: &str) -> Arc<Family> {
        let settled = || {
            self.known(name)
                .filter(|family| family.state != State::Asked)
        };
        if let Some(family) = settled() {
            return family;
        }
        // One at a time, so everybody else waits here until it is settled.
        let _asking = self.0.asking.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(family) = settled() {
            return family;
        }
        // It is known before the source is asked, because it can arrive before
        // the source has even said that it will.
        self.keep(Family::new(name, Vec::new(), State::Asked));
        let family = match self.0.source.family(name) {
            // What the system has does until the real family arrives.
            Supply::Coming => Family::new(name, from_system(name), State::Coming),
            Supply::Unknown => Family::on_system(name),
            Supply::Files(files) => {
                let faces = read_faces(&files);
                if faces.is_empty() {
                    Family::on_system(name)
                } else {
                    Family::new(name, faces, State::Here)
                }
            }
        };
        let own = {
            let mut families = write(&self.0.families);
            let own = families
                .entry(name.to_lowercase())
                .or_insert_with(|| family.clone());
            if own.state == State::Asked {
                *own = family;
            }
            own.clone()
        };
        self.tell();
        own
    }

    fn known(&self, name: &str) -> Option<Arc<Family>> {
        read(&self.0.families).get(&name.to_lowercase()).cloned()
    }

    fn keep(&self, family: Arc<Family>) {
        write(&self.0.families).insert(family.name.to_lowercase(), family);
    }

    /// Keeps a family that text may have been set without. Whoever sees it
    /// sees the new version too.
    fn arrive(&self, family: Arc<Family>) {
        {
            let mut families = write(&self.0.families);
            families.insert(family.name.to_lowercase(), family);
            let mut picks = write(&self.0.picks);
            picks.clear();
            self.0.version.fetch_add(1, Ordering::AcqRel);
        }
        self.tell();
    }

    /// Wakes those who wait.
    fn tell(&self) {
        let (lock, arrival) = &self.0.arrival;
        drop(lock.lock().unwrap_or_else(PoisonError::into_inner));
        arrival.notify_all();
    }

    fn in_state(&self, state: State) -> Vec<Arc<str>> {
        let families = read(&self.0.families);
        let mut names: Vec<_> = families
            .values()
            .filter(|family| family.state == state)
            .map(|family| family.name.clone())
            .collect();
        names.sort();
        names
    }
}

/// The families in a list such as `Geist, sans-serif`, best first.
fn names(list: &str) -> impl Iterator<Item = &str> {
    list.split(',')
        .map(|name| name.trim().trim_matches(['"', '\'']))
        .filter(|name| !name.is_empty())
}

fn read_faces(files: &[Arc<[u8]>]) -> Vec<Face> {
    files
        .iter()
        .filter_map(|file| Face::read(Data::new_with_owner(file.clone())))
        .collect()
}

/// Whether these faces only take the place of a family that nobody but a Mac
/// has. They look much like it, but people should know.
fn is_only_like_it(name: &str, faces: &[Face]) -> bool {
    const APPLES: [&str; 7] = [
        "sf ",
        "san francisco",
        "new york",
        "helvetica neue",
        "monaco",
        "avenir",
        "apple",
    ];
    let name = name.to_lowercase();
    let is_other = |face: &Face| face.typeface.family_name().to_lowercase() != name;
    cfg!(not(target_os = "macos"))
        && APPLES.iter().any(|own| name.starts_with(own))
        && faces.iter().all(is_other)
}

/// A family installed on the system, or nothing.
fn from_system(name: &str) -> Vec<Face> {
    if name != FONT && own_name(name) == FONT {
        // Zoba brings that itself. It follows the size of the letters as Apple's
        // own does, which it takes the place of.
        let own = INTER.map(|bytes| {
            let own = system(|fonts| fonts.new_from_data(Data::new_with_owner(bytes), None));
            own.map(Face::of_system)
        });
        return own.into_iter().flatten().collect();
    }
    let faces: Vec<_> = system(|fonts| {
        let mut family = fonts.match_family(own_name(name));
        (0..family.count())
            .filter_map(|at| family.new_typeface(at))
            .map(Face::of_system)
            .collect()
    });
    // Condensed and expanded cuts are families of their own to a designer.
    let is_normal = |face: &Face| face.typeface.font_style().width() == Width::NORMAL;
    if faces.iter().any(is_normal) {
        faces.into_iter().filter(is_normal).collect()
    } else {
        faces
    }
}

/// Runs something with the system's fonts. Skia's handle to them can't move
/// between threads, so each thread has its own.
pub(crate) fn system<T>(run: impl FnOnce(&FontMgr) -> T) -> T {
    thread_local!(static FONTS: FontMgr = FontMgr::new());
    FONTS.with(run)
}

// A panic elsewhere can't leave these maps half changed, so a poisoned lock is
// still good to use.
fn read<T>(lock: &RwLock<T>) -> std::sync::RwLockReadGuard<'_, T> {
    lock.read().unwrap_or_else(PoisonError::into_inner)
}

fn write<T>(lock: &RwLock<T>) -> std::sync::RwLockWriteGuard<'_, T> {
    lock.write().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
#[path = "fonts_tests.rs"]
mod tests;
