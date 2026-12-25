//
//  Zoba
//  others.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What is seen in a photo where the system can't see: nothing. Photos are then
//! put in order by what is said about them.

use std::sync::LazyLock;

use super::super::Look;

/// Everything that can be seen in a picture: nothing, as nobody here knows.
pub(crate) static THINGS: LazyLock<Vec<String>> = LazyLock::new(Vec::new);

/// Looks at a picture. Without anybody who can see, there is nothing to say.
pub(crate) fn look(_: &[u8]) -> Look {
    Look::default()
}
