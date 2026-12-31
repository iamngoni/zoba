//
//  Zoba
//  keys.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Everything one can do from the menus and the keyboard, apart from drawing.
//! What concerns layers is in the hand's own list, [`Act`]; the rest is here.
//!
//! The shortcuts are Figma's. They are written the way a Mac has them, and each
//! system has its own way to hear and to show them.

#[cfg_attr(target_os = "macos", path = "keys/mac.rs")]
#[cfg_attr(target_os = "linux", path = "keys/linux.rs")]
#[cfg_attr(windows, path = "keys/windows.rs")]
mod system;

use std::rc::Rc;

use gpui_kit::{
    Action, App, KeyBinding, KeyBindingContextPredicate, Menu as Bar, MenuItem, Modifiers,
    OsAction, SystemMenuType, actions,
};
use zoba_hand::{Act, Menu, Shape, Tool};

pub(crate) use self::system::{SHOW_FILE, THROW_AWAY, TRASH};
pub use self::system::{shown, typed};

actions!(
    zoba,
    [
        /// Takes back the last change.
        Undo,
        /// Makes it again.
        Redo,
        /// Takes what is selected to the clipboard.
        Copy,
        /// The same, and out of the design.
        Cut,
        /// Puts what is on the clipboard in the design.
        Paste,
        /// Puts it where it was.
        PasteOver,
        /// Puts it in the place of what is selected.
        PasteInstead,
        /// Takes what a layer looks like to the clipboard.
        CopyLook,
        /// Has what is selected look like that.
        PasteLook,
        /// Copies a picture of what is selected.
        CopyPicture,
        /// Copies what the selected layers say in a style sheet.
        CopyStyles,
        /// Copies a drawing of the selected layers, as words.
        CopyDrawing,
        /// Copies where a layer is, for an agent.
        CopyReference,
        /// Finds a command, a layer, or a design.
        Palette,
        /// Finds a layer, or a design on the start screen.
        FindLayer,
        /// Opens the settings.
        Settings,
        /// Looks for a newer version of Zoba.
        CheckForUpdates,
        /// Shows what is new in Zoba.
        WhatsNew,
        /// A new design.
        NewDesign,
        /// A design that is there.
        OpenDesign,
        /// A design from Pen.
        Import,
        /// A web page, as layers.
        ImportPage,
        /// Pictures to put on the page.
        PlacePicture,
        /// The icons there are.
        Icons,
        /// The components there are.
        Components,
        /// The same in a menu, because its shortcut is a letter.
        ComponentsFromMenu,
        /// Gives the file another name or place.
        MoveDesign,
        /// Makes another file with the same in it.
        CopyDesign,
        /// Shows the file in the folder it is in.
        ShowFile,
        /// Closes the design.
        CloseDesign,
        /// Writes the file now.
        Save,
        /// The start screen, beside the designs that are open.
        Home,
        /// The design in the next tab.
        NextTab,
        /// The design in the tab before.
        PreviousTab,
        /// Makes files of what is selected.
        Export,
        /// Gives a layer another name.
        Rename,
        /// Says how a design came to be, and goes back.
        History,
        /// The variables of the design.
        Variables,
        /// Plays the page, one screen at a time.
        Play,
        /// Hides the panels, or shows them again.
        Panels,
        /// Puts the window away.
        Minimize,
        /// Hides Zoba.
        HideZoba,
        /// Hides everything else.
        HideOthers,
        /// Shows everything again.
        ShowAllApps,
        /// Leaves Zoba.
        Quit,
    ]
);

/// Does something from the hand's list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Action)]
#[action(namespace = zoba, no_json)]
pub struct Do(pub Act);

/// Takes a tool.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Action)]
#[action(namespace = zoba, no_json)]
pub struct Take(pub Kind);

/// The same as [`Do`] in a menu, for what has a letter by itself as its
/// shortcut. The Mac would take that letter away from whoever types it in a
/// text, so it isn't told about it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Action)]
#[action(namespace = zoba, no_json)]
pub struct DoFromMenu(pub Act);

/// The same as [`Take`] in a menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Action)]
#[action(namespace = zoba, no_json)]
pub struct TakeFromMenu(pub Kind);

/// The tools with a place in the window and a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Selects and moves.
    Move,
    /// Moves the page.
    Hand,
    /// Draws a kind of layer.
    Draw(Shape),
    /// Draws a path point by point.
    Pen,
    /// Draws a path freely.
    Pencil,
    /// Leaves a comment.
    Comment,
}

impl Kind {
    /// All of them, in the order of the menu.
    pub const ALL: [Self; 13] = [
        Self::Move,
        Self::Hand,
        Self::Draw(Shape::Frame),
        Self::Draw(Shape::Rect),
        Self::Draw(Shape::Ellipse),
        Self::Draw(Shape::Polygon),
        Self::Draw(Shape::Line),
        Self::Pen,
        Self::Pencil,
        Self::Draw(Shape::Text),
        Self::Draw(Shape::Note),
        Self::Draw(Shape::Web),
        Self::Comment,
    ];

    /// The tool itself.
    #[must_use]
    pub const fn tool(self) -> Tool {
        match self {
            Self::Move => Tool::Move,
            Self::Hand => Tool::Hand,
            Self::Draw(shape) => Tool::Draw(shape),
            Self::Pen => Tool::Pen,
            Self::Pencil => Tool::Pencil,
            Self::Comment => Tool::Comment,
        }
    }

    /// What it is called.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::Move => "Move",
            Self::Hand => "Hand",
            Self::Draw(Shape::Frame) => "Frame",
            Self::Draw(Shape::Rect) => "Rectangle",
            Self::Draw(Shape::Ellipse) => "Ellipse",
            Self::Draw(Shape::Polygon) => "Polygon",
            Self::Draw(Shape::Line) => "Line",
            Self::Draw(Shape::Text) => "Text",
            Self::Draw(Shape::Note) => "Note",
            Self::Draw(Shape::Web) => "Web page",
            Self::Pen => "Pen",
            Self::Pencil => "Pencil",
            Self::Comment => "Comment",
        }
    }

    /// The key that takes it.
    #[must_use]
    pub const fn key(self) -> Option<&'static str> {
        match self {
            Self::Move => Some("v"),
            Self::Hand => Some("h"),
            Self::Draw(Shape::Frame) => Some("f"),
            Self::Draw(Shape::Rect) => Some("r"),
            Self::Draw(Shape::Ellipse) => Some("o"),
            Self::Draw(Shape::Line) => Some("l"),
            Self::Draw(Shape::Text) => Some("t"),
            Self::Draw(Shape::Note) => Some("s"),
            Self::Draw(Shape::Polygon | Shape::Web) => None,
            Self::Pen => Some("p"),
            Self::Pencil => Some("shift-p"),
            Self::Comment => Some("c"),
        }
    }

    /// Its icon.
    #[must_use]
    pub const fn icon(self) -> &'static str {
        match self {
            Self::Move => "mouse-pointer-2",
            Self::Hand => "hand",
            Self::Draw(Shape::Frame) => "frame",
            Self::Draw(Shape::Rect) => "square",
            Self::Draw(Shape::Ellipse) => "circle",
            Self::Draw(Shape::Polygon) => "triangle",
            Self::Draw(Shape::Line) => "slash",
            Self::Draw(Shape::Text) => "type",
            Self::Draw(Shape::Note) => "sticky-note",
            Self::Draw(Shape::Web) => "globe",
            Self::Pen => "pen-tool",
            Self::Pencil => "pencil",
            Self::Comment => "message-circle",
        }
    }

    /// The one that takes a tool, if there is any.
    #[must_use]
    pub fn of(tool: &Tool) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.tool() == *tool)
    }
}

/// Where shortcuts work that are letters by themselves, or mean something else
/// in a text.
const LAYERS: &str = "Zoba && !Input && !Typing && !PopupMenu";
/// Where those do that mean the same in a text on the canvas.
const PAGE: &str = "Zoba && !Input";
/// Where the others do.
const ANYWHERE: &str = "Zoba";

/// Where a shortcut works.
fn place(act: Act, key: &str) -> &'static str {
    match act.menu() {
        _ if is_plain(key) => LAYERS,
        // All of a text can be selected in it.
        _ if act == Act::SelectAll => PAGE,
        Menu::Text => PAGE,
        Menu::View => ANYWHERE,
        _ => LAYERS,
    }
}

/// Whether the key is held that shortcuts have: ⌘ on a Mac, and Ctrl elsewhere.
#[must_use]
pub const fn is_command(held: Modifiers) -> bool {
    held.platform || cfg!(not(target_os = "macos")) && held.control
}

/// Whether a shortcut is one that could be typed as a letter.
fn is_plain(key: &str) -> bool {
    let key = typed(key);
    !key.contains("cmd-") && !key.contains("ctrl-")
}

/// A shortcut, what it does, and where it works.
struct Shortcut {
    key: String,
    action: Box<dyn Action>,
    place: Option<&'static str>,
}

/// Every shortcut there is.
fn shortcuts() -> Vec<Shortcut> {
    let shortcut = |key: &str, action: Box<dyn Action>, place| Shortcut {
        key: typed(key),
        action,
        place,
    };
    let mut all = Vec::new();
    for act in Act::ALL {
        for key in act.keys() {
            all.push(shortcut(key, Box::new(Do(*act)), Some(place(*act, key))));
        }
    }
    for kind in Kind::ALL {
        if let Some(key) = kind.key() {
            all.push(shortcut(key, Box::new(Take(kind)), Some(LAYERS)));
        }
    }
    for (key, action) in own_shortcuts() {
        let place = match key {
            "cmd-shift-r" | "cmd-r" | "cmd-alt-c" | "cmd-alt-v" | "shift-i" => Some(LAYERS),
            "cmd-z" | "cmd-shift-z" | "ctrl-y" | "cmd-c" | "cmd-x" | "cmd-v" | "cmd-shift-v"
            | "cmd-shift-c" => Some(PAGE),
            _ => None,
        };
        all.push(shortcut(key, action, place));
    }
    all
}

/// The shortcuts of what isn't in the hand's list.
fn own_shortcuts() -> Vec<(&'static str, Box<dyn Action>)> {
    let usual: [(&str, Box<dyn Action>); 31] = [
        ("cmd-z", Box::new(Undo)),
        ("cmd-shift-z", Box::new(Redo)),
        ("cmd-c", Box::new(Copy)),
        ("cmd-x", Box::new(Cut)),
        ("cmd-v", Box::new(Paste)),
        ("cmd-shift-v", Box::new(PasteOver)),
        ("cmd-shift-r", Box::new(PasteInstead)),
        ("cmd-alt-c", Box::new(CopyLook)),
        ("cmd-alt-v", Box::new(PasteLook)),
        ("cmd-shift-c", Box::new(CopyPicture)),
        ("cmd-r", Box::new(Rename)),
        ("cmd-k", Box::new(Palette)),
        ("cmd-/", Box::new(Palette)),
        ("cmd-f", Box::new(FindLayer)),
        ("cmd-,", Box::new(Settings)),
        ("cmd-n", Box::new(NewDesign)),
        ("cmd-o", Box::new(OpenDesign)),
        ("cmd-shift-k", Box::new(PlacePicture)),
        ("cmd-shift-i", Box::new(Icons)),
        ("shift-i", Box::new(Components)),
        ("cmd-w", Box::new(CloseDesign)),
        ("cmd-s", Box::new(Save)),
        ("cmd-shift-s", Box::new(CopyDesign)),
        ("cmd-shift-e", Box::new(Export)),
        ("cmd-shift-]", Box::new(NextTab)),
        ("cmd-shift-[", Box::new(PreviousTab)),
        ("ctrl-tab", Box::new(NextTab)),
        ("ctrl-shift-tab", Box::new(PreviousTab)),
        ("cmd-alt-enter", Box::new(Play)),
        ("cmd-\\", Box::new(Panels)),
        ("cmd-q", Box::new(Quit)),
    ];
    let mut all = Vec::from(usual);
    if cfg!(target_os = "macos") {
        // Elsewhere the desktop has keys of its own for that.
        all.push(("cmd-m", Box::new(Minimize)));
        all.push(("cmd-h", Box::new(HideZoba)));
    }
    if cfg!(windows) {
        // What most programs there have, next to the other.
        all.push(("ctrl-y", Box::new(Redo)));
    }
    all
}

/// The shortcut of something that isn't in the hand's list, the way people
/// read it.
#[must_use]
pub fn key_of(action: &dyn Action) -> Option<String> {
    let own = own_shortcuts();
    let found = own.iter().find(|(_, own)| own.partial_eq(action));
    found.map(|(key, _)| shown(key))
}

/// The shortcuts, for this keyboard.
fn bindings(cx: &App) -> Vec<KeyBinding> {
    let bound = shortcuts().into_iter().filter_map(|own| {
        let place = own.place.map(KeyBindingContextPredicate::parse);
        // There is a test that every one of them can be read.
        let place = place.transpose().ok()?.map(Rc::new);
        KeyBinding::load(&own.key, own.action, place, false, None, cx).ok()
    });
    bound.collect()
}

/// What does something in a menu.
fn item(act: Act) -> MenuItem {
    match act.keys().first() {
        Some(key) if is_plain(key) => MenuItem::action(act.title(), DoFromMenu(act)),
        _ => MenuItem::action(act.title(), Do(act)),
    }
}

/// The menus at the top of the screen.
#[must_use]
pub fn menus() -> Vec<Bar> {
    let acts = |menu: Menu| {
        let own = Act::ALL.iter().filter(move |act| act.menu() == menu);
        own.map(|act| item(*act))
    };
    let line = || std::iter::once(MenuItem::separator());
    let tools = Kind::ALL.map(|kind| MenuItem::action(kind.title(), TakeFromMenu(kind)));
    vec![
        bar("Zoba", about_zoba()),
        bar(
            "File",
            vec![
                MenuItem::action("New design", NewDesign),
                MenuItem::action("Open…", OpenDesign),
                MenuItem::action("Import a web page…", ImportPage),
                MenuItem::action("Import from Pen…", Import),
                MenuItem::separator(),
                MenuItem::action("Place pictures…", PlacePicture),
                MenuItem::action("Export…", Export),
                MenuItem::separator(),
                MenuItem::action("Save", Save),
                MenuItem::action("Save a copy…", CopyDesign),
                MenuItem::action("Rename or move…", MoveDesign),
                MenuItem::action(SHOW_FILE, ShowFile),
                MenuItem::action("History", History),
                MenuItem::separator(),
                MenuItem::action("Close", CloseDesign),
            ],
        ),
        bar(
            "Edit",
            [
                MenuItem::os_action("Undo", Undo, OsAction::Undo),
                MenuItem::os_action("Redo", Redo, OsAction::Redo),
                MenuItem::separator(),
                MenuItem::os_action("Cut", Cut, OsAction::Cut),
                MenuItem::os_action("Copy", Copy, OsAction::Copy),
                MenuItem::os_action("Paste", Paste, OsAction::Paste),
                MenuItem::action("Paste over", PasteOver),
                MenuItem::action("Paste in its place", PasteInstead),
                MenuItem::separator(),
                MenuItem::action("Copy look", CopyLook),
                MenuItem::action("Paste look", PasteLook),
                MenuItem::action("Copy as a picture", CopyPicture),
                MenuItem::action("Copy as CSS", CopyStyles),
                MenuItem::action("Copy as SVG", CopyDrawing),
                MenuItem::action("Copy a reference for an agent", CopyReference),
                MenuItem::separator(),
            ]
            .into_iter()
            .chain(acts(Menu::Edit))
            .chain([MenuItem::action("Rename", Rename)])
            .chain(line())
            .chain(acts(Menu::Select))
            .collect(),
        ),
        bar(
            "Draw",
            tools
                .into_iter()
                .chain([
                    MenuItem::separator(),
                    MenuItem::action("Icons…", Icons),
                    MenuItem::action("Components…", ComponentsFromMenu),
                ])
                .collect(),
        ),
        bar("Arrange", acts(Menu::Arrange).collect()),
        bar("Shape", acts(Menu::Shape).collect()),
        bar("Text", acts(Menu::Text).collect()),
        bar(
            "Reuse",
            acts(Menu::Reuse)
                .chain(line())
                .chain([MenuItem::action("Variables", Variables)])
                .collect(),
        ),
        bar(
            "View",
            [
                MenuItem::action("Find anything…", Palette),
                MenuItem::action("Find a layer", FindLayer),
                MenuItem::separator(),
                MenuItem::action("Play", Play),
                MenuItem::separator(),
            ]
            .into_iter()
            .chain(acts(Menu::View))
            .chain([
                MenuItem::separator(),
                MenuItem::action("Hide or show the panels", Panels),
            ])
            .collect(),
        ),
        bar(
            "Window",
            vec![
                MenuItem::action("Minimize", Minimize),
                MenuItem::separator(),
                MenuItem::action("Home", Home),
                MenuItem::action("Next design", NextTab),
                MenuItem::action("Design before", PreviousTab),
            ],
        ),
    ]
}

/// The menu that is about Zoba itself. Only a Mac hides whole programs, and has
/// services.
fn about_zoba() -> Vec<MenuItem> {
    let mut all = vec![
        MenuItem::action("Settings…", Settings),
        MenuItem::action("Check for updates…", CheckForUpdates),
        MenuItem::action("What's new", WhatsNew),
        MenuItem::separator(),
    ];
    if cfg!(target_os = "macos") {
        all.extend([
            MenuItem::os_submenu("Services", SystemMenuType::Services),
            MenuItem::separator(),
            MenuItem::action("Hide Zoba", HideZoba),
            MenuItem::action("Hide Others", HideOthers),
            MenuItem::action("Show All", ShowAllApps),
            MenuItem::separator(),
        ]);
    }
    all.push(MenuItem::action("Quit Zoba", Quit));
    all
}

fn bar(name: &'static str, items: Vec<MenuItem>) -> Bar {
    Bar::new(name).items(items)
}

/// Lets the shortcuts work, and puts the menus up.
pub fn init(cx: &mut App) {
    cx.bind_keys(bindings(cx));
    cx.set_menus(menus());
}

#[cfg(test)]
#[path = "keys_tests.rs"]
mod tests;
