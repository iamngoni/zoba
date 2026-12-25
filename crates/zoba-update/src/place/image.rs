//
//  Zoba
//  image.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Zoba as an `AppImage`, one file that somebody put wherever they like.

use std::{
    fs::{self, File},
    os::unix::fs::PermissionsExt as _,
    path::{Path, PathBuf},
};

use super::{New, Place, may_change, processor, starts};
use crate::{CantUpdate, Stuck};

/// The file itself.
#[derive(Debug)]
pub(crate) struct Image(PathBuf);

impl Image {
    pub(crate) fn of(image: &Path) -> Result<Self, Stuck> {
        // A link to it goes on leading there.
        let image = image.canonicalize().map_err(|_| Stuck::OwnBuild)?;
        may_change(image.parent().unwrap_or(&image))?;
        Ok(Self(image))
    }
}

impl Place for Image {
    fn kind(&self) -> String {
        format!("linux-{}.AppImage", processor())
    }

    fn unpack(&self, new: &New<'_>) -> Result<(), CantUpdate> {
        fs::set_permissions(new.file, fs::Permissions::from_mode(0o755))?;
        starts(new.file, new.version)
    }

    /// The new one gets the name of the old one, because the settings of agents
    /// say it. Whoever still runs the old one goes on with it.
    fn put(&self, new: &New<'_>) -> Result<(), CantUpdate> {
        let name = self.0.file_name().unwrap_or_default().display();
        let beside = self.0.with_file_name(format!(".{name}.new"));
        let put = || {
            let how = fs::metadata(&self.0)?.permissions();
            fs::copy(new.file, &beside)?;
            fs::set_permissions(&beside, how)?;
            File::open(&beside)?.sync_all()?;
            fs::rename(&beside, &self.0)
        };
        Ok(put().inspect_err(|_| {
            let _ = fs::remove_file(&beside);
        })?)
    }

    fn app(&self) -> PathBuf {
        self.0.clone()
    }
}

#[cfg(test)]
#[path = "image_tests.rs"]
mod tests;
