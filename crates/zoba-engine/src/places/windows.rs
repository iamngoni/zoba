//
//  Zoba
//  windows.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Where Zoba keeps things on Windows.

use std::path::Path;

use zoba_windows::{Folder, folder};

use super::Places;
use crate::Trash;

pub(super) const BACKED_UP: &str = "Backed up";

/// The places in these folders. Copies go to `OneDrive`, where they are safe
/// when the PC isn't. Without it they are at least beside the designs.
fn among(local: &Path, documents: &Path, cloud: Option<&Path>, trash: Trash) -> Places {
    let data = local.join("Zoba");
    let cloud = cloud.filter(|cloud| cloud.is_dir());
    Places {
        backups: Some(
            cloud.map_or_else(|| data.join("Backups"), |cloud| cloud.join("Zoba Backups")),
        ),
        designs: documents.join("Zoba"),
        cache: data.join("Cache"),
        data,
        trash,
    }
}

pub(super) fn in_home(home: &Path) -> Places {
    among(
        &home.join(r"AppData\Local"),
        &home.join("Documents"),
        Some(&home.join("OneDrive")),
        Trash::Folder(home.join("$Recycle.Bin")),
    )
}

/// Windows knows where these are. Documents are often in `OneDrive`, and may be
/// on another disk.
pub(super) fn of_user() -> Option<Places> {
    let local = folder(Folder::LocalAppData)?;
    let documents = folder(Folder::Documents)
        .or_else(|| std::env::home_dir().map(|home| home.join("Documents")))?;
    let cloud = folder(Folder::OneDrive);
    Some(among(&local, &documents, cloud.as_deref(), Trash::System))
}

#[cfg(test)]
#[path = "windows_tests.rs"]
mod tests;
