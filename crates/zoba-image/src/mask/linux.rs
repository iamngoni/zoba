//
//  Zoba
//  linux.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! What stands out in a picture on Linux.

#[path = "others.rs"]
mod others;

use std::{env, path::PathBuf};

pub(crate) use self::others::mask;

/// Where Zoba keeps what it can fetch again.
fn cache() -> Option<PathBuf> {
    let own = env::var_os("XDG_CACHE_HOME").map(PathBuf::from);
    let own = own.filter(|own| own.is_absolute());
    let cache = own.or_else(|| Some(env::home_dir()?.join(".cache")))?;
    Some(cache.join("zoba"))
}
