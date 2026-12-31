//
//  Zoba
//  acts.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Everything one can do from a menu, with a shortcut or from the command
//! palette.
//!
//! They are all in one list, with their names and their keys, so that the
//! three always agree.

mod clip;
mod flat;
mod group;
mod panel;
mod place;
mod select;
mod style;

use zoba_doc::Shape;
use zoba_file::{Key, Kind, Path};
use zoba_view::{Axis, LineUp};

pub(crate) use self::clip::space_between;
pub use self::clip::{Copied, Spot};
pub(crate) use self::select::{onward, screens};
pub(crate) use self::style::Trying;
use self::{place::Order, select::Same};
use crate::{hand::Hand, pick};

/// Where in the menus something is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Menu {
    /// Changes to what is selected as a whole.
    Edit,
    /// Selecting something else.
    Select,
    /// Where layers are, and what they are in.
    Arrange,
    /// What layers look like.
    Shape,
    /// Components.
    Reuse,
    /// Words.
    Text,
    /// From where the page is looked at.
    View,
}

macro_rules! acts {
    ($($menu:ident: { $($(#[$meta:meta])* $name:ident = $title:literal, [$($keys:literal),*], $words:literal;)+ })+) => {
        /// Something to do with what is selected, or with the page.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Act { $($($(#[$meta])* $name,)+)+ }

        impl Act {
            /// All of them, in the order of the menus.
            pub const ALL: &[Self] = &[$($(Self::$name,)+)+];

            /// The menu it is in.
            #[must_use]
            pub const fn menu(self) -> Menu {
                match self { $($(Self::$name)|+ => Menu::$menu,)+ }
            }

            /// What it is called.
            #[must_use]
            pub const fn title(self) -> &'static str {
                match self { $($(Self::$name => $title,)+)+ }
            }

            /// The keys that do it, the usual ones first.
            #[must_use]
            pub const fn keys(self) -> &'static [&'static str] {
                match self { $($(Self::$name => &[$($keys),*],)+)+ }
            }

            /// Other words people look for it with.
            #[must_use]
            pub const fn words(self) -> &'static str {
                match self { $($(Self::$name => $words,)+)+ }
            }
        }
    };
}

acts! {
    Edit: {
        /// Makes a copy of what is selected.
        Duplicate = "Duplicate", ["cmd-d"], "copy repeat again";
        /// Takes what is selected out of the design.
        Remove = "Delete", ["backspace", "delete"], "remove erase clear";
    }
    Select: {
        /// Everything beside what is selected, or all of the page.
        SelectAll = "Select all", ["cmd-a"], "everything";
        /// What is beside it, but not selected.
        SelectRest = "Select the others", ["cmd-shift-a"], "invert inverse selection";
        /// What is in it. In a text that is its words, and in a path its points.
        SelectInside = "Select what is inside", ["enter"], "children deeper edit text points";
        /// What it is in.
        SelectAround = "Select what it is in", ["shift-enter", "\\"], "parent outer up";
        /// The one after it.
        SelectNext = "Select the next one", ["tab"], "sibling";
        /// The one before it.
        SelectPrevious = "Select the one before", ["shift-tab"], "sibling previous";
        /// Everything on the page with the same fill.
        SameFill = "Select all with this fill", [], "same colour color";
        /// The same border.
        SameBorder = "Select all with this border", [], "same stroke outline";
        /// The same kind of letters.
        SameText = "Select all with this text style", [], "same font typography";
        /// The same shadows and blurs.
        SameEffects = "Select all with these effects", [], "same shadow blur";
        /// Uses of the same component.
        SameComponent = "Select all uses of this component", [], "same instances";
    }
    Arrange: {
        /// Puts it in a group.
        Group = "Group", ["cmd-g"], "together";
        /// Takes a group or frame away.
        Ungroup = "Ungroup", ["cmd-shift-g", "cmd-backspace"], "unwrap remove frame";
        /// Puts it in a frame.
        Frame = "Put in a frame", ["cmd-alt-g"], "wrap frame selection";
        /// Gives a frame a layout, or puts layers in one that has it.
        LayOut = "Add a layout", ["shift-a"], "auto layout row column grid stack flex";
        /// Takes a layout away.
        LayFree = "Remove the layout", ["alt-shift-a"], "auto layout free absolute";
        /// Over the next one.
        Forward = "Bring forward", ["cmd-]"], "up order";
        /// Under the one below.
        Backward = "Send backward", ["cmd-["], "down order";
        /// Over everything.
        Front = "Bring to the front", ["]"], "top order";
        /// Under everything.
        Back = "Send to the back", ["["], "bottom order";
        /// Their left sides on one line.
        AlignLeft = "Align left", ["alt-a"], "line up";
        /// Their middles, across.
        AlignCenter = "Align centres across", ["alt-h"], "line up horizontal middle center";
        /// Their right sides.
        AlignRight = "Align right", ["alt-d"], "line up";
        /// Their tops.
        AlignTop = "Align top", ["alt-w"], "line up";
        /// Their middles, down.
        AlignMiddle = "Align middles down", ["alt-v"], "line up vertical center";
        /// Their bottoms.
        AlignBottom = "Align bottom", ["alt-s"], "line up";
        /// The same space between them, across.
        SpaceAcross = "Space out across", ["ctrl-alt-h"], "distribute horizontal spacing";
        /// The same space between them, down.
        SpaceDown = "Space out down", ["ctrl-alt-v"], "distribute vertical spacing";
        /// In even rows and columns.
        Tidy = "Tidy up", ["ctrl-alt-t"], "grid arrange distribute neat";
        /// Left to right.
        FlipAcross = "Flip left to right", ["shift-h"], "mirror horizontal";
        /// Top to bottom.
        FlipDown = "Flip top to bottom", ["shift-v"], "mirror vertical";
        /// A quarter to the right.
        TurnRight = "Turn right", [], "rotate 90 clockwise";
        /// A quarter to the left.
        TurnLeft = "Turn left", [], "rotate 90 counterclockwise";
        /// Not drawn, or drawn again.
        Hide = "Hide", ["cmd-shift-h"], "show visible invisible";
        /// Not touched by the pointer, or touched again.
        Lock = "Lock", ["cmd-shift-l"], "unlock";
    }
    Shape: {
        /// Everything that any of them covers.
        Union = "Unite", ["alt-shift-u"], "union boolean join add merge";
        /// The lowest one, less the others.
        Subtract = "Subtract", ["alt-shift-s"], "boolean cut minus hole";
        /// Only what all of them cover.
        Intersect = "Intersect", ["alt-shift-i"], "boolean overlap";
        /// Only what one of them covers.
        Exclude = "Exclude", ["alt-shift-e"], "boolean xor difference";
        /// One path that looks the way all of them do together.
        Flatten = "Flatten", ["cmd-e"], "merge one path vector convert";
        /// A shape instead of a border.
        OutlineBorder = "Outline the border", ["cmd-alt-o"], "stroke expand convert path vector";
        /// Shows others only where it is itself.
        Mask = "Use as a mask", ["ctrl-cmd-m"], "clip crop";
        /// Another part of a picture.
        Crop = "Crop the picture", [], "image photo cut frame";
        /// Lines that bend at the selected points.
        Round = "Make points round", [], "smooth curve bend vector handles";
        /// Lines with corners at the selected points.
        Sharpen = "Make points sharp", [], "corner straight vector handles";
        /// Its border in the colour of its fill, and the other way round.
        SwapPaints = "Swap fill and border", ["shift-x"], "stroke colour color exchange";
        /// No fill any more.
        NoFill = "Remove the fill", ["alt-/"], "background colour color none";
        /// No border any more.
        NoBorder = "Remove the border", ["shift-/"], "stroke outline none";
    }
    Reuse: {
        /// Something that can be used again and again.
        MakeComponent = "Make a component", ["cmd-alt-k"], "create symbol reuse master";
        /// Several components as versions of one.
        MakeVariants = "Combine as variants", [], "component set states";
        /// One more version of a component.
        AddVariant = "Add a variant", [], "component state version";
        /// Plain layers instead of a component.
        Detach = "Detach from the component", ["cmd-alt-b"], "instance unlink plain";
        /// The way the component is.
        Reset = "Reset to the component", [], "instance overrides undo changes";
        /// Goes to where the component is.
        GoToComponent = "Go to the component", ["ctrl-cmd-alt-k"], "main master edit find";
    }
    Text: {
        /// Heavy letters, or not.
        Bold = "Bold", ["cmd-b"], "weight strong heavy";
        /// Slanted letters, or not.
        Italic = "Italic", ["cmd-i"], "slanted oblique";
        /// A line under it, or none.
        Underline = "Underline", ["cmd-u"], "line";
        /// A line through it, or none.
        Strike = "Strike through", ["cmd-shift-x"], "strikethrough line";
        /// Larger letters.
        Larger = "Larger text", ["cmd-shift-."], "font size bigger increase";
        /// Smaller letters.
        Smaller = "Smaller text", ["cmd-shift-,"], "font size decrease";
        /// Lines that start at the left.
        TextLeft = "Text to the left", ["cmd-alt-l"], "align";
        /// Lines in the middle.
        TextCenter = "Text in the middle", ["cmd-alt-t"], "align center centre";
        /// Lines that end at the right.
        TextRight = "Text to the right", ["cmd-alt-r"], "align";
        /// Lines from side to side.
        TextJustify = "Text from side to side", ["cmd-alt-j"], "align justify justified";
    }
    View: {
        /// Closer.
        ZoomIn = "Zoom in", ["cmd-=", "cmd-shift-=", "=", "shift-="], "closer bigger";
        /// Farther.
        ZoomOut = "Zoom out", ["cmd--", "-"], "farther smaller";
        /// As big as it is.
        ZoomActual = "Zoom to 100%", ["cmd-0"], "actual size";
        /// Everything on the page.
        ShowAll = "Show everything", ["shift-1"], "zoom fit page overview";
        /// What is selected.
        ShowPicked = "Show what is selected", ["shift-2"], "zoom selection fit";
        /// The next screen.
        NextScreen = "Next screen", ["n"], "frame forward";
        /// The screen before.
        PreviousScreen = "Screen before", ["shift-n"], "frame previous back";
        /// Rulers beside the canvas, or none.
        Rulers = "Rulers", ["shift-r"], "guides measure show hide";
        /// The lines of guides, or none.
        Guides = "Guides", ["shift-g"], "rulers lines show hide";
        /// The page without its guides.
        NoGuides = "Remove all guides", [], "clear delete lines rulers";
        /// Lines between units when one is close, or none.
        UnitLines = "Pixel grid", ["cmd-'"], "unit lines show hide";
        /// Pins of comments, or none.
        Comments = "Comments", ["shift-c"], "notes pins show hide";
    }
}

/// How much closer one step goes.
const ZOOM_STEP: f64 = 1.5;

impl Hand {
    /// Whether something can be done now.
    #[must_use]
    pub fn can(&self, act: Act) -> bool {
        let count = self.picked.len();
        let view = self.view();
        let layer = |path: &Path| view.doc().layer(path.last());
        let node = |test: &dyn Fn(&zoba_doc::Node) -> bool| {
            self.picked.iter().any(|path| {
                let laid = view.holder(path);
                laid.is_some_and(|laid| laid.find(path).is_some_and(|own| test(own.node)))
            })
        };
        let is_group = |node: &zoba_doc::Node| matches!(node.shape, Shape::Group { .. });
        let is_use = |node: &zoba_doc::Node| node.of.is_some();
        let has_border = |node: &zoba_doc::Node| !node.borders.is_empty();
        let has_fill = |node: &zoba_doc::Node| {
            let is_drawn = matches!(node.shape, Shape::Text(_) | Shape::Icon(_));
            is_drawn || !node.fills.is_empty()
        };
        match act {
            Act::SelectAll
            | Act::SelectNext
            | Act::SelectPrevious
            | Act::ZoomIn
            | Act::ZoomOut
            | Act::ZoomActual
            | Act::ShowAll
            | Act::NextScreen
            | Act::PreviousScreen
            | Act::Rulers
            | Act::Guides
            | Act::UnitLines
            | Act::Comments => true,
            Act::Remove => count > 0 || self.guide.is_some(),
            Act::NoGuides => self.has_guides(),
            Act::Duplicate
            | Act::SelectRest
            | Act::SelectInside
            | Act::Group
            | Act::Frame
            | Act::LayOut
            | Act::Forward
            | Act::Backward
            | Act::Front
            | Act::Back
            | Act::FlipAcross
            | Act::FlipDown
            | Act::TurnRight
            | Act::TurnLeft
            | Act::Hide
            | Act::Lock
            | Act::Mask
            | Act::SameFill
            | Act::SameBorder
            | Act::SameEffects
            | Act::MakeComponent
            | Act::ShowPicked => count > 0,
            Act::SelectAround => self.picked.iter().any(|path| {
                let holder = select::holder_of(view, path);
                matches!(holder, Some(select::Holder::Layer(_)))
            }),
            Act::AlignLeft
            | Act::AlignCenter
            | Act::AlignRight
            | Act::AlignTop
            | Act::AlignMiddle
            | Act::AlignBottom => count > 1 || self.can(Act::SelectAround),
            Act::NoFill => node(&has_fill),
            Act::NoBorder => node(&has_border),
            Act::Flatten => count > 0 && self.has_no_odd_one(&self.parts()),
            Act::OutlineBorder => {
                let parts = self.bordered();
                !parts.is_empty() && self.has_no_odd_one(&parts)
            }
            Act::SwapPaints => node(&|node| has_fill(node) || has_border(node)),
            Act::Tidy => count > 1,
            Act::SpaceAcross | Act::SpaceDown => count > 2,
            Act::Ungroup => node(&|node| {
                let is_own_frame = matches!(node.shape, Shape::Frame) && node.of.is_none();
                is_group(node) || is_own_frame && !node.children.is_empty()
            }),
            Act::LayFree => {
                node(&|node| node.layout.mode != zoba_file::LayoutMode::Free && node.of.is_none())
            }
            Act::Union | Act::Subtract | Act::Intersect | Act::Exclude => {
                count > 1 || node(&is_group)
            }
            Act::MakeVariants => {
                let mut own = self.picked.iter().filter_map(layer);
                count > 1
                    && own.all(|layer| layer.is_component() && layer.get(Key::Variant).is_none())
            }
            Act::AddVariant => {
                let own = self.picked.first().and_then(layer);
                count == 1
                    && own.is_some_and(|layer| {
                        layer.is_component() || layer.get(Key::Variants).is_some()
                    })
            }
            Act::Round | Act::Sharpen => self.is_in_points(),
            Act::Crop => {
                let is_picture =
                    |fill: &zoba_doc::Fill| matches!(fill.kind, zoba_doc::FillKind::Image { .. });
                count == 1 && node(&|node| node.fills.iter().any(is_picture))
            }
            Act::Detach | Act::GoToComponent | Act::SameComponent => node(&is_use),
            Act::Reset => {
                let is_part = |path: &Path| path.as_id().is_none();
                node(&is_use) || self.picked.iter().any(is_part)
            }
            Act::Bold
            | Act::Italic
            | Act::Underline
            | Act::Strike
            | Act::Larger
            | Act::Smaller
            | Act::TextLeft
            | Act::TextCenter
            | Act::TextRight
            | Act::TextJustify
            | Act::SameText => {
                self.is_typing() || node(&|node| matches!(node.shape, Shape::Text(_)))
            }
        }
    }

    /// What something is called now. What takes back what it did before has
    /// another name.
    #[must_use]
    pub fn title(&self, act: Act) -> &'static str {
        match act {
            Act::Hide if self.are_all(Key::Hidden) => "Show",
            Act::Lock if self.are_all(Key::Locked) => "Unlock",
            Act::Mask if self.picked.len() == 1 && self.are_all(Key::Mask) => "Stop masking",
            _ => act.title(),
        }
    }

    /// Whether everything that is selected has a key on.
    fn are_all(&self, key: Key) -> bool {
        let is_on = |path: &Path| {
            let draft = zoba_doc::Draft::new(self.view().doc());
            draft.part(path).is_ok_and(|part| part.layer.is_on(key))
        };
        !self.picked.is_empty() && self.picked.iter().all(is_on)
    }

    /// Does something. What can't be done is among the deeds, with why.
    pub fn act(&mut self, act: Act) {
        match act {
            Act::Duplicate => self.duplicate(),
            Act::Remove if self.is_typing() => self.rub_out(crate::Step::Left),
            Act::Remove if self.remove_guide() => {}
            Act::Remove if self.remove_points() || self.remove_stop() => {}
            Act::Remove => self.remove(),
            Act::SelectAll if self.is_typing() => self.select_text(),
            Act::SelectAll if self.is_in_points() => self.select_points(),
            Act::SelectAll => self.select_all(),
            Act::SelectRest => self.select_rest(),
            Act::SelectInside => self.select_inside(),
            Act::SelectAround => self.select_around(),
            Act::SelectNext if self.is_in_points() => self.step_points(1),
            Act::SelectPrevious if self.is_in_points() => self.step_points(-1),
            Act::SelectNext if self.coat().is_some() => self.step_stops(1),
            Act::SelectPrevious if self.coat().is_some() => self.step_stops(-1),
            Act::SelectNext => self.select_beside(1),
            Act::SelectPrevious => self.select_beside(-1),
            Act::Round => self.round_points(true),
            Act::Sharpen => self.round_points(false),
            Act::SameFill => self.select_same(Same::Fill),
            Act::SameBorder => self.select_same(Same::Border),
            Act::SameText => self.select_same(Same::Text),
            Act::SameEffects => self.select_same(Same::Effects),
            Act::SameComponent => self.select_same(Same::Component),
            Act::Group => self.group(),
            Act::Ungroup => self.ungroup(),
            Act::Frame => self.enclose(),
            Act::LayOut => self.lay_out(None),
            Act::LayFree => self.lay_free(),
            Act::Forward => self.reorder(Order::Forward),
            Act::Backward => self.reorder(Order::Backward),
            Act::Front => self.reorder(Order::Front),
            Act::Back => self.reorder(Order::Back),
            Act::AlignLeft => self.align(Axis::Across, LineUp::Start),
            Act::AlignCenter => self.align(Axis::Across, LineUp::Middle),
            Act::AlignRight => self.align(Axis::Across, LineUp::End),
            Act::AlignTop => self.align(Axis::Down, LineUp::Start),
            Act::AlignMiddle => self.align(Axis::Down, LineUp::Middle),
            Act::AlignBottom => self.align(Axis::Down, LineUp::End),
            Act::SpaceAcross => self.space_out(Axis::Across),
            Act::SpaceDown => self.space_out(Axis::Down),
            Act::Tidy => self.tidy(),
            Act::FlipAcross => self.mirror(Axis::Across),
            Act::FlipDown => self.mirror(Axis::Down),
            Act::TurnRight => self.turn(90.0),
            Act::TurnLeft => self.turn(-90.0),
            Act::Hide => self.switch(Key::Hidden, "Hid", "Showed"),
            Act::Lock => self.switch(Key::Locked, "Locked", "Unlocked"),
            Act::Union => self.combine("union", "United"),
            Act::Subtract => self.combine("subtract", "Subtracted"),
            Act::Intersect => self.combine("intersect", "Intersected"),
            Act::Exclude => self.combine("exclude", "Excluded"),
            Act::Crop => {
                let only = self
                    .picked
                    .first()
                    .cloned()
                    .filter(|_| self.picked.len() == 1);
                if !only.is_some_and(|only| self.crop(&only)) {
                    self.cannot("Select one layer with a picture to crop it");
                }
            }
            Act::Flatten => self.flatten(),
            Act::OutlineBorder => self.outline_borders(),
            Act::Mask => self.mask(),
            Act::SwapPaints => self.swap_paints(),
            Act::NoFill => self.no_fill(),
            Act::NoBorder => self.no_border(),
            Act::MakeComponent => self.make_component(),
            Act::MakeVariants => self.make_variants(),
            Act::AddVariant => self.add_variant(),
            Act::Detach => self.detach(),
            Act::Reset => self.reset(),
            Act::GoToComponent => self.go_to_component(),
            Act::Bold => self.switch_text(style::Toggle::Bold),
            Act::Italic => self.switch_text(style::Toggle::Italic),
            Act::Underline => self.switch_text(style::Toggle::Underline),
            Act::Strike => self.switch_text(style::Toggle::Strike),
            Act::Larger => self.size_text(1.0),
            Act::Smaller => self.size_text(-1.0),
            Act::TextLeft => self.align_text("left"),
            Act::TextCenter => self.align_text("center"),
            Act::TextRight => self.align_text("right"),
            Act::TextJustify => self.align_text("justify"),
            Act::ZoomIn => self.zoom_to(self.camera.zoom * ZOOM_STEP),
            Act::ZoomOut => self.zoom_to(self.camera.zoom / ZOOM_STEP),
            Act::ZoomActual => self.zoom_to(1.0),
            Act::ShowAll => self.show_all(),
            Act::ShowPicked => self.show_picked(),
            Act::NextScreen => self.show_screen(1),
            Act::PreviousScreen => self.show_screen(-1),
            Act::Rulers => self.extras.rulers = !self.extras.rulers,
            Act::Guides => self.extras.guides = !self.extras.guides,
            Act::NoGuides => self.clear_guides(),
            Act::UnitLines => self.extras.units = !self.extras.units,
            Act::Comments => self.extras.comments = !self.extras.comments,
        }
    }

    /// What is selected, without what is inside something else that is.
    fn outer(&self) -> Vec<Path> {
        pick::outermost(self.view(), &self.picked)
    }

    /// Takes what is selected out of the design. Uses of a component that
    /// goes stay as plain layers.
    fn remove(&mut self) {
        let picked = self.outer();
        if picked.is_empty() {
            return;
        }
        let doc = self.view().doc();
        let is_going = |id| picked.iter().any(|path| doc.is_inside(id, path.first()));
        let users: usize = picked
            .iter()
            .filter_map(Path::as_id)
            .map(|id| {
                let mut found = Vec::new();
                doc.walk_in(id, &mut |layer, _| {
                    found.push(layer.id);
                    true
                });
                found.push(id);
                let users = found.into_iter().flat_map(|id| doc.uses_of(id));
                users.filter(|user| !is_going(*user)).count()
            })
            .sum();
        let what = format!("Deleted {}", self.called(&picked));
        let is_done = self.change(what, |draft, _| {
            picked
                .iter()
                .try_for_each(|path| draft.remove(path, zoba_doc::Users::Detach))
        });
        if is_done {
            self.picked.clear();
            match users {
                0 => {}
                1 => self.told("1 use of it is plain layers now"),
                many => self.told(format!("{many} uses of it are plain layers now")),
            }
        }
    }

    /// The kind of a layer or part, as one sees it.
    fn kind_of(&self, path: &Path) -> Option<Kind> {
        let draft = zoba_doc::Draft::new(self.view().doc());
        let part = draft.part(path).ok()?;
        Some(part.layer.kind.clone())
    }
}

#[cfg(test)]
#[path = "acts_tests.rs"]
mod tests;
