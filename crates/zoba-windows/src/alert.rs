//
//  Zoba
//  alert.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! A box with a few words, for when there is no window of our own.

use windows::{
    Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MB_SETFOREGROUND, MessageBoxW},
    core::HSTRING,
};

/// Tells the user something, and waits until they have read it.
pub fn alert(title: &str, words: &str) {
    let (title, words) = (HSTRING::from(title), HSTRING::from(words));
    // SAFETY: both texts are there until the box is closed.
    unsafe {
        MessageBoxW(
            None,
            &words,
            &title,
            MB_OK | MB_ICONERROR | MB_SETFOREGROUND,
        )
    };
}
