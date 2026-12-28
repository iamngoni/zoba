//
//  Zoba
//  lib.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Newer versions of Zoba, and how they take the place of this one.

mod keys;
mod list;
mod net;
mod news;
mod place;
mod room;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
mod trouble;
mod updates;
mod version;

pub use list::BadList;
pub use net::{Progress, Tell};
pub use news::{Item, News, own_news};
pub use trouble::{CantUpdate, Stuck};
pub use updates::{IS_RELEASED, Newer, Ready, Updates, quietly};
pub use version::Version;
