//
//  Zoba
//  recycle.rs
//
//  Created by Ngonidzashe Mangudya on 26/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! The Recycle Bin: puts a file in it, and gets it out again.
//!
//! Asked to delete a file, Windows does so for good where there is no Recycle
//! Bin, such as on a network. This asks for the Recycle Bin itself, and then
//! such a file stays where it is.

use std::{
    ffi::OsString,
    fs, io,
    os::windows::ffi::OsStringExt as _,
    path::{Path, PathBuf},
    thread,
};

use windows::{
    Win32::{
        System::Com::{
            CLSCTX_ALL, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoCreateInstance,
            CoInitializeEx, CoUninitialize,
        },
        UI::Shell::{
            BHID_Transfer, COPYENGINE_E_ACCESS_DENIED_DEST, COPYENGINE_E_ACCESS_DENIED_SRC,
            COPYENGINE_E_PATH_NOT_FOUND_DEST, COPYENGINE_E_PATH_NOT_FOUND_SRC,
            COPYENGINE_E_RECYCLE_BIN_NOT_FOUND, COPYENGINE_E_RECYCLE_FORCE_NUKE,
            COPYENGINE_E_RECYCLE_PATH_TOO_LONG, COPYENGINE_E_RECYCLE_SIZE_TOO_BIG,
            COPYENGINE_E_REQUIRES_ELEVATION, COPYENGINE_E_SHARING_VIOLATION_DEST,
            COPYENGINE_E_SHARING_VIOLATION_SRC, FOF_NO_UI, FOF_RENAMEONCOLLISION,
            FOFX_EARLYFAILURE, FOLDERID_RecycleBinFolder, FileOperation, IFileOperation,
            IShellItem, ITransferSource, KF_FLAG_DEFAULT, SHCreateItemFromParsingName,
            SHGetKnownFolderItem, SIGDN_DESKTOPABSOLUTEPARSING, TSF_NORMAL,
        },
    },
    core::HSTRING,
};

use crate::{
    files::plain,
    handle::{Given, wrong},
};

/// A file in the Recycle Bin, by the name that has for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Binned(OsString);

/// Puts a file in the Recycle Bin.
///
/// # Errors
///
/// Says why it stays where it is.
pub fn recycle(path: &Path) -> io::Result<Binned> {
    // Windows' own way to write a path is one that this doesn't know.
    let path = HSTRING::from(&*plain(&fs::canonicalize(path)?));
    on_its_own(move || {
        // SAFETY: COM runs on this thread, and the names end with a zero and
        // live until this is done.
        let there: windows::core::Result<IShellItem> = unsafe {
            let bin: IShellItem =
                SHGetKnownFolderItem(&FOLDERID_RecycleBinFolder, KF_FLAG_DEFAULT, None)?;
            let own: IShellItem = SHCreateItemFromParsingName(&path, None)?;
            let from: ITransferSource = own.GetParent()?.BindToHandler(None, &BHID_Transfer)?;
            from.RecycleItem(&own, &bin, TSF_NORMAL.0.cast_unsigned())
        };
        let there = there?;
        // SAFETY: Windows makes the name, and it is given back after it was read.
        let name = unsafe {
            let name = there.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING)?;
            let _given = Given(name.0.cast());
            OsString::from_wide(name.as_wide())
        };
        Ok(Binned(name))
    })
}

impl Binned {
    /// Puts the file somewhere, such as where it was. Another one that is
    /// there stays, and this one in the Recycle Bin.
    ///
    /// # Errors
    ///
    /// Says why it can't be there, or that the Recycle Bin was emptied.
    pub fn put_back(&self, to: &Path) -> io::Result<()> {
        if fs::symlink_metadata(to).is_ok() {
            return Err(io::ErrorKind::AlreadyExists.into());
        }
        let folder = to.parent().ok_or(io::ErrorKind::InvalidFilename)?;
        let folder = HSTRING::from(&*plain(&fs::canonicalize(folder)?));
        let name = HSTRING::from(to.file_name().ok_or(io::ErrorKind::InvalidFilename)?);
        let own = HSTRING::from(&*self.0);
        let was_stopped = on_its_own(move || {
            // SAFETY: as above.
            unsafe {
                let own: IShellItem = SHCreateItemFromParsingName(&own, None)?;
                let folder: IShellItem = SHCreateItemFromParsingName(&folder, None)?;
                let work: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
                // If somebody is quicker, it gets another name.
                work.SetOperationFlags(FOF_NO_UI | FOFX_EARLYFAILURE | FOF_RENAMEONCOLLISION)?;
                work.MoveItem(&own, &folder, &name, None)?;
                work.PerformOperations()?;
                work.GetAnyOperationsAborted()
            }
        })?;
        if was_stopped.as_bool() {
            return Err(io::Error::other("Windows stopped it halfway"));
        }
        fs::symlink_metadata(to)?;
        if let Some(note) = self.note()
            && fs::symlink_metadata(&self.0).is_err()
        {
            // The file is back, whatever becomes of that.
            let _ = fs::remove_file(note);
        }
        Ok(())
    }

    /// What Windows knows about this file, such as where it was. That is in
    /// another file beside it, and stays when only this one is moved.
    fn note(&self) -> Option<PathBuf> {
        let own = Path::new(&self.0);
        let rest = own.file_name()?.to_str()?.strip_prefix("$R")?;
        Some(own.with_file_name(format!("$I{rest}")))
    }
}

/// Does something on a thread where COM works as this part of Windows needs
/// it, whatever the one is like that asks.
fn on_its_own<T: Send>(work: impl FnOnce() -> windows::core::Result<T> + Send) -> io::Result<T> {
    let done = thread::scope(|scope| {
        let own = scope.spawn(|| {
            let how = COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE;
            // SAFETY: it is ended on the same thread, after everything that
            // uses it.
            unsafe { CoInitializeEx(None, how) }.ok()?;
            let done = work();
            // SAFETY: it was begun above.
            unsafe { CoUninitialize() };
            done
        });
        own.join()
    });
    match done {
        Ok(done) => done.map_err(|error| said(&error)),
        Err(_) => Err(io::Error::other("Windows didn't get to it")),
    }
}

/// What went wrong. This part of Windows has numbers of its own for that, and
/// no words.
fn said(error: &windows::core::Error) -> io::Error {
    let (kind, words) = match error.code() {
        COPYENGINE_E_RECYCLE_FORCE_NUKE | COPYENGINE_E_RECYCLE_BIN_NOT_FOUND => (
            io::ErrorKind::Unsupported,
            "there is no Recycle Bin where it is",
        ),
        COPYENGINE_E_RECYCLE_SIZE_TOO_BIG => (
            io::ErrorKind::FileTooLarge,
            "it is too big for the Recycle Bin",
        ),
        COPYENGINE_E_RECYCLE_PATH_TOO_LONG => (
            io::ErrorKind::InvalidFilename,
            "its path is too long for the Recycle Bin",
        ),
        COPYENGINE_E_SHARING_VIOLATION_SRC | COPYENGINE_E_SHARING_VIOLATION_DEST => (
            io::ErrorKind::ResourceBusy,
            "another program has it open and lets nobody else at it",
        ),
        COPYENGINE_E_ACCESS_DENIED_SRC
        | COPYENGINE_E_ACCESS_DENIED_DEST
        | COPYENGINE_E_REQUIRES_ELEVATION => {
            (io::ErrorKind::PermissionDenied, "you may not move it")
        }
        COPYENGINE_E_PATH_NOT_FOUND_SRC | COPYENGINE_E_PATH_NOT_FOUND_DEST => {
            (io::ErrorKind::NotFound, "it isn't there any more")
        }
        // It went well, but nothing came of it.
        code if code.is_ok() => (
            io::ErrorKind::Other,
            "it is in the Recycle Bin, but nobody knows where",
        ),
        _ => return wrong(error),
    };
    io::Error::new(kind, words)
}

#[cfg(test)]
#[path = "recycle_tests.rs"]
mod tests;
