//
//  Zoba
//  error.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What can go wrong while a page becomes layers.

use thiserror::Error;
use zoba_web::CantBrowse;

/// Why there are no layers of a page.
#[derive(Debug, Error)]
pub enum CantRead {
    /// The browser can't, or there is nothing like what was asked for.
    #[error(transparent)]
    Browse(#[from] CantBrowse),
    /// Nothing of it can be seen.
    #[error("{0} shows nothing that could become a layer")]
    Empty(String),
    /// The browser says something that Zoba doesn't understand.
    #[error("the browser told nothing about the page that Zoba understands")]
    Odd,
}
