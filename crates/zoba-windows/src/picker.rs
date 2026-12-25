//
//  Zoba
//  picker.rs
//
//  Created by Ngonidzashe Mangudya on 25/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! A magnifier that takes a colour from anywhere on the screen, which Windows
//! has none of.
//!
//! It takes a picture of all screens and lays it over them, so that nothing
//! moves and no other program hears of the click. The picture is gone when
//! somebody has chosen, and nobody but the user ever sees it.

use std::{cell::Cell, ffi::c_void, io, thread};

use windows::{
    Win32::{
        Foundation::{
            COLORREF, ERROR_CLASS_ALREADY_EXISTS, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM,
        },
        Graphics::Gdi::{
            BeginPaint, BitBlt, COLORONCOLOR, CreateCompatibleBitmap, CreateCompatibleDC,
            CreateEllipticRgn, CreatePen, DeleteDC, DeleteObject, Ellipse, EndPaint, GetDC,
            GetPixel, GetStockObject, HBITMAP, HDC, HGDIOBJ, InvalidateRect, NULL_BRUSH,
            PAINTSTRUCT, PS_SOLID, Rectangle, ReleaseDC, SRCCOPY, SelectClipRgn, SelectObject,
            SetStretchBltMode, StretchBlt,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Input::KeyboardAndMouse::{VK_ESCAPE, VK_RETURN},
            WindowsAndMessaging::{
                CREATESTRUCTW, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
                GWLP_USERDATA, GetCursorPos, GetMessageW, GetSystemMetrics, GetWindowLongPtrW,
                IDC_CROSS, LoadCursorW, MSG, PostQuitMessage, RegisterClassW, SM_CXVIRTUALSCREEN,
                SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SW_SHOW,
                SetForegroundWindow, SetWindowLongPtrW, ShowWindow, WINDOW_EX_STYLE, WM_CLOSE,
                WM_DESTROY, WM_ERASEBKGND, WM_KEYDOWN, WM_KILLFOCUS, WM_LBUTTONDOWN, WM_MOUSEMOVE,
                WM_NCCREATE, WM_PAINT, WM_RBUTTONDOWN, WNDCLASSW, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
                WS_POPUP,
            },
        },
    },
    core::{PCWSTR, w},
};

use crate::handle::wrong;

const CLASS: PCWSTR = w!("ZobaPicker");
/// How many pixels are seen in the glass, each way. The one in the middle is
/// what is taken.
const SEEN: i32 = 11;
/// How large each of them is there.
const TIMES: i32 = 12;
/// How large the glass is.
const GLASS: i32 = SEEN * TIMES;
/// How much is drawn again around it, for its rim.
const RIM: i32 = 4;

/// Red, green and blue.
pub type Rgb = [u8; 3];

/// Lets the user point at a colour, and calls `chosen` with it, or with nothing
/// when they press Escape or the right button. That happens on another thread.
///
/// # Errors
///
/// Fails when there can't be one.
pub fn pick(chosen: impl FnOnce(Option<Rgb>) + Send + 'static) -> io::Result<()> {
    thread::Builder::new()
        .name("zoba picker".to_owned())
        .spawn(move || {
            let picked = all().and_then(|area| over(area, |_| {}));
            chosen(picked.unwrap_or_else(|error| {
                eprintln!("the magnifier can't be shown: {error}");
                None
            }));
        })
        .map(drop)
}

/// A part of all screens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Area {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

/// All screens together.
fn all() -> io::Result<Area> {
    // SAFETY: these only look.
    let [x, y, width, height] = [
        SM_XVIRTUALSCREEN,
        SM_YVIRTUALSCREEN,
        SM_CXVIRTUALSCREEN,
        SM_CYVIRTUALSCREEN,
    ]
    .map(|what| unsafe { GetSystemMetrics(what) });
    if width > 0 && height > 0 {
        Ok(Area {
            x,
            y,
            width,
            height,
        })
    } else {
        Err(io::Error::other("there is no screen"))
    }
}

/// Something to draw on that isn't on the screen.
struct Sheet {
    dc: HDC,
    bitmap: HBITMAP,
    before: HGDIOBJ,
}

impl Sheet {
    /// One of this size that goes with `like`.
    fn new(like: HDC, width: i32, height: i32) -> io::Result<Self> {
        // SAFETY: `like` is open, and what is made is let go of with `self`.
        unsafe {
            let dc = CreateCompatibleDC(Some(like));
            if dc.is_invalid() {
                return Err(io::Error::last_os_error());
            }
            let bitmap = CreateCompatibleBitmap(like, width, height);
            if bitmap.is_invalid() {
                let error = io::Error::last_os_error();
                let _ = DeleteDC(dc);
                return Err(error);
            }
            let before = SelectObject(dc, bitmap.into());
            Ok(Self { dc, bitmap, before })
        }
    }
}

impl Drop for Sheet {
    fn drop(&mut self) {
        // SAFETY: both were made for this, and nobody else has them.
        unsafe {
            SelectObject(self.dc, self.before);
            let _ = DeleteObject(self.bitmap.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

/// A picture of the screens.
fn shoot(area: Area) -> io::Result<Sheet> {
    // SAFETY: the screen is let go of on every way out.
    unsafe {
        let screen = GetDC(None);
        if screen.is_invalid() {
            return Err(io::Error::last_os_error());
        }
        let shot = Sheet::new(screen, area.width, area.height).and_then(|own| {
            let (width, height) = (area.width, area.height);
            BitBlt(
                own.dc,
                0,
                0,
                width,
                height,
                Some(screen),
                area.x,
                area.y,
                SRCCOPY,
            )
            .map_err(|error| wrong(&error))?;
            Ok(own)
        });
        ReleaseDC(None, screen);
        shot
    }
}

/// What the window knows while it is there.
struct Glass {
    shot: Sheet,
    area: Area,
    /// Where the pointer is, counted from the corner of the window.
    at: Cell<POINT>,
    picked: Cell<Option<Rgb>>,
    /// Whether the window goes already.
    is_done: Cell<bool>,
}

/// Where the glass is when the pointer is there.
const fn around(at: POINT, room: i32) -> RECT {
    let half = GLASS / 2 + room;
    RECT {
        left: at.x - half,
        top: at.y - half,
        right: at.x + half,
        bottom: at.y + half,
    }
}

impl Glass {
    fn color_at(&self, at: POINT) -> Option<Rgb> {
        // SAFETY: the picture is there for as long as `self` is.
        let COLORREF(own) = unsafe { GetPixel(self.shot.dc, at.x, at.y) };
        let [red, green, blue, over] = own.to_le_bytes();
        // Windows says so when the place isn't in the picture.
        (over == 0).then_some([red, green, blue])
    }

    /// Draws a part of the window, all at once so that nothing flickers.
    fn draw(&self, to: HDC, part: RECT) -> io::Result<()> {
        let (width, height) = (part.right - part.left, part.bottom - part.top);
        if width <= 0 || height <= 0 {
            return Ok(());
        }
        let sheet = Sheet::new(to, width, height)?;
        let shot = Some(self.shot.dc);
        let glass = around(self.at.get(), 0);
        let (left, top) = (glass.left - part.left, glass.top - part.top);
        let bad = |error: windows::core::Error| wrong(&error);
        // SAFETY: everything drawn with is open, and what is made here is let
        // go of below.
        unsafe {
            BitBlt(
                sheet.dc, 0, 0, width, height, shot, part.left, part.top, SRCCOPY,
            )
            .map_err(bad)?;
            let round = CreateEllipticRgn(left, top, left + GLASS, top + GLASS);
            SelectClipRgn(sheet.dc, Some(round));
            SetStretchBltMode(sheet.dc, COLORONCOLOR);
            let at = self.at.get();
            let from = (at.x - SEEN / 2, at.y - SEEN / 2);
            let drawn = StretchBlt(
                sheet.dc, left, top, GLASS, GLASS, shot, from.0, from.1, SEEN, SEEN, SRCCOPY,
            );
            SelectClipRgn(sheet.dc, None);
            let _ = DeleteObject(round.into());
            drawn.ok().map_err(bad)?;

            let hollow = SelectObject(sheet.dc, GetStockObject(NULL_BRUSH));
            let middle = (left + SEEN / 2 * TIMES, top + SEEN / 2 * TIMES);
            // Dark beside light is seen on everything.
            for (ink, out) in [(0x0020_2020, 1), (0x00FF_FFFF, 0)] {
                let pen = CreatePen(PS_SOLID, 1, COLORREF(ink));
                let before = SelectObject(sheet.dc, pen.into());
                let (x, y) = middle;
                let side = TIMES + out;
                let _ = Rectangle(sheet.dc, x - out, y - out, x + side, y + side);
                let side = GLASS + out;
                let _ = Ellipse(sheet.dc, left - out, top - out, left + side, top + side);
                SelectObject(sheet.dc, before);
                let _ = DeleteObject(pen.into());
            }
            SelectObject(sheet.dc, hollow);
            BitBlt(
                to,
                part.left,
                part.top,
                width,
                height,
                Some(sheet.dc),
                0,
                0,
                SRCCOPY,
            )
            .map_err(bad)
        }
    }

    /// Takes this colour, or none, and closes the window.
    fn choose(&self, picked: Option<Rgb>, window: HWND) {
        // Closing it takes the keyboard away from it, which comes here too.
        if !self.is_done.replace(true) {
            self.picked.set(picked);
            // SAFETY: this is the thread of the window, which is still there.
            drop(unsafe { DestroyWindow(window) });
        }
    }

    /// What the window is told. `None` when Windows itself knows best. Much of
    /// what is done here makes Windows tell it something else before that is
    /// over.
    fn hear(&self, window: HWND, what: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
        let place = POINT {
            x: i32::from(low(l.0)),
            y: i32::from(low(l.0 >> 16)),
        };
        match what {
            WM_MOUSEMOVE => {
                let before = self.at.replace(place);
                for at in [before, place] {
                    let part = around(at, RIM);
                    // SAFETY: the window is there, and the part for this call.
                    let _ = unsafe { InvalidateRect(Some(window), Some(&raw const part), false) };
                }
            }
            WM_PAINT => {
                let mut paint = PAINTSTRUCT::default();
                // SAFETY: this is how a window is drawn: every beginning has
                // its end.
                unsafe {
                    let to = BeginPaint(window, &raw mut paint);
                    if let Err(error) = self.draw(to, paint.rcPaint) {
                        eprintln!("the magnifier isn't drawn: {error}");
                    }
                    let _ = EndPaint(window, &raw const paint);
                }
            }
            WM_LBUTTONDOWN => self.choose(self.color_at(place), window),
            WM_KEYDOWN if w.0 == usize::from(VK_RETURN.0) => {
                self.choose(self.color_at(self.at.get()), window);
            }
            WM_KEYDOWN if w.0 == usize::from(VK_ESCAPE.0) => self.choose(None, window),
            WM_RBUTTONDOWN | WM_CLOSE | WM_KILLFOCUS => self.choose(None, window),
            // The picture covers all of it.
            WM_ERASEBKGND => return Some(LRESULT(1)),
            _ => return None,
        }
        Some(LRESULT(0))
    }
}

/// The lower half of what Windows packs in one number, which can be less than
/// nothing left of the first screen.
fn low(own: isize) -> i16 {
    let [a, b, ..] = own.to_le_bytes();
    i16::from_le_bytes([a, b])
}

/// Windows calls this with everything the window is told.
unsafe extern "system" fn heard(window: HWND, what: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if what == WM_DESTROY {
        // SAFETY: this ends the loop in `over`, on this same thread.
        unsafe {
            SetWindowLongPtrW(window, GWLP_USERDATA, 0);
            PostQuitMessage(0);
        }
        return LRESULT(0);
    }
    if what == WM_NCCREATE {
        let made = std::ptr::with_exposed_provenance::<CREATESTRUCTW>(l.0.cast_unsigned());
        // SAFETY: with this message, that is what `l` is.
        unsafe {
            let glass = (*made).lpCreateParams.expose_provenance();
            SetWindowLongPtrW(window, GWLP_USERDATA, glass.cast_signed());
        }
    }
    // SAFETY: it is only what was put there above.
    let glass = unsafe { GetWindowLongPtrW(window, GWLP_USERDATA) };
    let glass = std::ptr::with_exposed_provenance::<Glass>(glass.cast_unsigned());
    // SAFETY: `over` keeps it until the window is gone. Everything happens on
    // that thread, and nobody ever has it for themselves alone.
    if let Some(glass) = unsafe { glass.as_ref() }
        && let Some(done) = glass.hear(window, what, w, l)
    {
        return done;
    }
    // SAFETY: these are Windows' own words.
    unsafe { DefWindowProcW(window, what, w, l) }
}

/// Lays the picture over the screens until somebody has chosen. `shown` is
/// called with the window once it is there.
fn over(area: Area, shown: impl FnOnce(HWND)) -> io::Result<Option<Rgb>> {
    let shot = shoot(area)?;
    let mut at = POINT::default();
    // SAFETY: there is room for the place.
    drop(unsafe { GetCursorPos(&raw mut at) });
    at.x -= area.x;
    at.y -= area.y;
    let glass = Glass {
        shot,
        area,
        at: Cell::new(at),
        picked: Cell::new(None),
        is_done: Cell::new(false),
    };
    show(&glass, shown)?;
    Ok(glass.picked.get())
}

/// Opens the window and waits until it is closed.
fn show(glass: &Glass, shown: impl FnOnce(HWND)) -> io::Result<()> {
    let bad = |error: windows::core::Error| wrong(&error);
    let area = glass.area;
    // SAFETY: the texts are there for good, and `glass` until the window is
    // gone, which is what the loop waits for.
    unsafe {
        let own = GetModuleHandleW(None).map_err(bad)?.into();
        let class = WNDCLASSW {
            lpfnWndProc: Some(heard),
            hInstance: own,
            hCursor: LoadCursorW(None, IDC_CROSS).map_err(bad)?,
            lpszClassName: CLASS,
            ..WNDCLASSW::default()
        };
        if RegisterClassW(&raw const class) == 0 {
            let error = io::Error::last_os_error();
            // It is there from the last time.
            if error.raw_os_error() != Some(ERROR_CLASS_ALREADY_EXISTS.0.cast_signed()) {
                return Err(error);
            }
        }
        let how: WINDOW_EX_STYLE = WS_EX_TOPMOST | WS_EX_TOOLWINDOW;
        let window = CreateWindowExW(
            how,
            CLASS,
            w!("Zoba"),
            WS_POPUP,
            area.x,
            area.y,
            area.width,
            area.height,
            None,
            None,
            Some(own),
            Some(std::ptr::from_ref(glass).cast::<c_void>()),
        )
        .map_err(bad)?;
        let _ = ShowWindow(window, SW_SHOW);
        // So that it hears Escape.
        let _ = SetForegroundWindow(window);
        shown(window);
        let mut message = MSG::default();
        while GetMessageW(&raw mut message, None, 0, 0).0 > 0 {
            DispatchMessageW(&raw const message);
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "picker_tests.rs"]
mod tests;
