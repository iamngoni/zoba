//
//  Zoba
//  image.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The `AppImage` a Zoba comes out of.
//!
//! An `AppImage` is one file with everything in it. When it is started, it opens
//! itself as a folder, runs what is in there, and closes the folder when that
//! has ended. The folder is another one every time.

use std::{
    env,
    path::{Path, PathBuf},
};

/// The `AppImage` this program came out of, if it came out of one.
///
/// Whoever is to start Zoba later needs this file. The path of the program
/// itself leads nowhere by then.
#[must_use]
pub fn own_image() -> Option<PathBuf> {
    let [image, folder] = ["APPIMAGE", "APPDIR"].map(env::var_os);
    image_of(
        &env::current_exe().ok()?,
        Path::new(&folder?),
        image?.into(),
    )
}

/// Everything that an `AppImage` starts hears of it, and editors with agents in
/// them come as one too. So it is only this program's when that is in its folder.
fn image_of(program: &Path, folder: &Path, image: PathBuf) -> Option<PathBuf> {
    let [program, folder] = [program, folder].map(|path| path.canonicalize().ok());
    (program?.starts_with(folder?) && image.is_file()).then_some(image)
}

#[cfg(test)]
#[path = "image_tests.rs"]
mod tests;
