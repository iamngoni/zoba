//
//  Zoba
//  lib.rs
//
//  Created by Ngonidzashe Mangudya on 23/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Open designs: who changes what, saving, history and backups.

mod backup;
mod design;
mod disk;
mod earlier;
mod engine;
mod log;
mod named;
mod past;
mod people;
mod places;
mod recorder;
mod rooms;
mod shelf;
mod state;
mod steps;
#[cfg(test)]
mod testing;
mod tidy;
mod trash;
mod trouble;
mod who;

pub use design::{Design, NotMade};
pub use disk::{real, typed};
pub use earlier::{Reverted, Version};
pub use engine::{Engine, Listening, Session};
pub use log::{Note, Turn};
pub use named::Named;
pub use past::Lost;
pub use people::{Event, Selection, View, Worker};
pub use places::{BACKED_UP, Places};
pub use rooms::Known;
pub use state::{Clash, Done, Edit, Made, Moment, News, Notice, Refused, Stopped, Undone};
pub use trash::{Thrown, Trash};
pub use trouble::{EngineError, Trouble};
pub use who::{Author, Clock};
