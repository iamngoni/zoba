//
//  Zoba
//  handle.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Handles, and what Windows says when something goes wrong.

use std::{
    ffi::c_void,
    io,
    os::windows::io::{AsRawHandle, FromRawHandle as _, OwnedHandle},
};

use windows::Win32::{
    Foundation::{HANDLE, HLOCAL, LocalFree, WIN32_ERROR},
    System::Com::CoTaskMemFree,
};

/// What Windows says about its last mistake, as one of ours.
pub(crate) fn wrong(error: &windows::core::Error) -> io::Error {
    WIN32_ERROR::from_error(error).map_or_else(
        || io::Error::other(error.message()),
        |code| io::Error::from_raw_os_error(code.0.cast_signed()),
    )
}

pub(crate) fn is(error: &windows::core::Error, code: WIN32_ERROR) -> bool {
    WIN32_ERROR::from_error(error) == Some(code)
}

/// Takes what Windows made, so that it is closed when nobody needs it.
///
/// # Safety
///
/// The handle is open, can be closed with `CloseHandle`, and nobody else
/// closes it.
pub(crate) unsafe fn own(handle: HANDLE) -> OwnedHandle {
    // SAFETY: that is what the caller promises.
    unsafe { OwnedHandle::from_raw_handle(handle.0) }
}

pub(crate) fn raw(handle: &impl AsRawHandle) -> HANDLE {
    HANDLE(handle.as_raw_handle())
}

/// Memory from `LocalAlloc` that Windows gave us and wants back.
pub(crate) struct Lent(pub *mut c_void);

impl Drop for Lent {
    fn drop(&mut self) {
        // SAFETY: Windows made it with `LocalAlloc`, and it is given back once.
        unsafe { LocalFree(Some(HLOCAL(self.0))) };
    }
}

/// The same from the part of Windows that knows folders.
pub(crate) struct Given(pub *mut c_void);

impl Drop for Given {
    fn drop(&mut self) {
        // SAFETY: Windows made it with `CoTaskMemAlloc`, and it is given back
        // once.
        unsafe { CoTaskMemFree(Some(self.0)) };
    }
}
