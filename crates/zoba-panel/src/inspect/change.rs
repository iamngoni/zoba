//
//  Zoba
//  change.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What comes of somebody's answer in a panel.

use std::{fmt, rc::Rc, sync::Arc};

use zoba_doc::{Draft, EditError, Rect};
use zoba_file::{JsonMap, Path};
use zoba_hand::{Act, Hand, Tool};
use zoba_view::Axis;

type Edit = Rc<dyn Fn(&mut Draft) -> Result<(), EditError>>;

/// Something to do with the design.
#[derive(Clone)]
pub enum Change {
    /// Other keys, for each layer its own.
    Keys {
        /// What they are in a sentence, such as "the width".
        thing: Arc<str>,
        /// The layers and their keys.
        each: Vec<(Path, JsonMap)>,
    },
    /// Other places and sizes.
    Put(Vec<(Path, Rect)>),
    /// Places what is selected from other sides, without moving it.
    Pin(&'static str),
    /// Gives what is selected a layout.
    Lay(Option<Axis>),
    /// Something that is also in the menus.
    Act(Act),
    /// Shows another component.
    Swap(Arc<str>),
    /// Selects other layers.
    Pick(Vec<Path>),
    /// Takes a tool.
    Take(Tool),
    /// Any other change of the design.
    Edit {
        /// What it is called in the history.
        what: Arc<str>,
        /// The change.
        edit: Edit,
    },
}

impl fmt::Debug for Change {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Keys { thing, each } => f
                .debug_struct("Keys")
                .field("thing", thing)
                .field("each", each)
                .finish(),
            Self::Put(to) => f.debug_tuple("Put").field(to).finish(),
            Self::Pin(pin) => f.debug_tuple("Pin").field(pin).finish(),
            Self::Lay(axis) => f.debug_tuple("Lay").field(axis).finish(),
            Self::Act(act) => f.debug_tuple("Act").field(act).finish(),
            Self::Swap(of) => f.debug_tuple("Swap").field(of).finish(),
            Self::Pick(paths) => f.debug_tuple("Pick").field(paths).finish(),
            Self::Take(tool) => f.debug_tuple("Take").field(tool).finish(),
            Self::Edit { what, .. } => f.debug_tuple("Edit").field(what).finish(),
        }
    }
}

impl Change {
    /// A change of something that isn't selected.
    pub(crate) fn edit(
        what: impl Into<Arc<str>>,
        edit: impl Fn(&mut Draft) -> Result<(), EditError> + 'static,
    ) -> Self {
        Self::Edit {
            what: what.into(),
            edit: Rc::new(edit),
        }
    }

    /// Makes the change.
    pub fn make(&self, hand: &mut Hand) {
        match self {
            Self::Keys { thing, each } => hand.set_each(thing, each),
            Self::Put(to) => hand.put_at(to),
            Self::Pin(pin) => hand.pin(pin),
            Self::Lay(axis) => hand.lay_out(*axis),
            Self::Act(act) => hand.act(*act),
            Self::Swap(of) => hand.swap(of),
            Self::Pick(paths) => hand.pick(paths.clone()),
            Self::Take(tool) => hand.take(tool.clone()),
            Self::Edit { what, edit } => {
                hand.edit(Arc::clone(what), |draft| edit(draft));
            }
        }
    }

    /// Shows what the change would come to, until [`Hand::keep_tried`] or the
    /// next try. Says whether that is possible.
    pub fn try_out(&self, hand: &mut Hand) -> bool {
        match self {
            Self::Keys { thing, each } => hand.try_each(thing, each),
            Self::Put(to) => hand.try_put_at(to),
            Self::Edit { what, edit } => hand.try_edit(&**what, |draft| edit(draft)),
            _ => return false,
        }
        true
    }
}
