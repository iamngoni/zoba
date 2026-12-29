//
//  Zoba
//  app.rs
//
//  Created by Ngonidzashe Mangudya on 24/12/2026.
//  Copyright (c) 2026 Codecraft Solutions.
//

//! Starting and leaving Zoba, and everything that doesn't belong to one
//! window.

mod begin;
#[cfg_attr(target_os = "macos", path = "app/mac.rs")]
#[cfg_attr(target_os = "linux", path = "app/linux.rs")]
#[cfg_attr(windows, path = "app/windows.rs")]
pub(crate) mod system;

use std::{path::PathBuf, time::Duration};

use futures::{
    StreamExt as _,
    channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded},
};
use gpui_kit::{
    AnyWindowHandle, App, AppContext as _, Bounds, Context, Entity, Global, Pixels, Point,
    Styled as _, TitlebarOptions, Window, WindowBackgroundAppearance, WindowBounds,
    WindowDecorations, WindowOptions, component::Root, point, px, size, transparent_black,
};
use zoba_engine::{Event, Listening};
use zoba_mcp::{Desk, Door};

pub use self::begin::run;
use crate::{
    connect::Ways,
    keys::{
        CheckForUpdates, HideOthers, HideZoba, Import, ImportPage, NewDesign, OpenDesign, Quit,
        Settings as OpenSettings, ShowAllApps, WhatsNew,
    },
    look, settings, updates,
    window::{Drawn, Shell},
};

/// How large the window is the first time.
const SIZE: (f32, f32) = (1440.0, 900.0);
/// How small it can be made.
const LEAST: (f32, f32) = (900.0, 560.0);
/// How often the window looks whether an agent has stopped, and what time it
/// is.
const TICK: Duration = Duration::from_secs(20);
/// How often it is looked whether a click in the Dock made Zoba the active
/// app, and how long there is in between.
const ACTIVE_TRIES: usize = 10;
const ACTIVE_WAIT: Duration = Duration::from_millis(50);

/// Something the window has to hear of.
pub enum News {
    /// Files were opened with Zoba.
    Open(Vec<PathBuf>),
    /// Somebody clicked Zoba in the Dock.
    Show,
    /// Something happened to a design.
    Happened(Event),
    /// A font arrived.
    Fonts,
    /// How agents can be told about Zoba is known now.
    Ways(Ways),
}

/// Something to do in the window, once there is one.
type Work = Box<dyn FnOnce(&mut Shell, &mut Window, &mut Context<Shell>)>;

/// Where Zoba's window is.
enum Place {
    /// Nowhere, because it was closed.
    Closed,
    /// It is being opened, and has this to do then.
    Opening(Vec<Work>),
    Open(AnyWindowHandle, Entity<Shell>),
}

/// Everything there is one of.
pub struct Zoba {
    desk: Desk,
    /// Lets agents in.
    door: Option<Door>,
    drawn: Drawn,
    place: Place,
    ways: Option<Ways>,
    _listening: Listening,
}

impl Global for Zoba {}

/// A way to tell the window something, from any thread.
#[must_use]
pub fn news() -> (UnboundedSender<News>, UnboundedReceiver<News>) {
    unbounded()
}

/// Gets everything going that goes on for as long as Zoba runs. The window
/// is opened by itself.
pub fn start(
    desk: &Desk,
    door: Option<Door>,
    drawn: Drawn,
    (tell, mut told): (UnboundedSender<News>, UnboundedReceiver<News>),
    cx: &mut App,
) {
    let listening = {
        let tell = tell.clone();
        // This is called on the thread where it happens.
        desk.engine().listen(move |event| {
            drop(tell.unbounded_send(News::Happened(event.clone())));
        })
    };
    cx.set_global(Zoba {
        desk: desk.clone(),
        door,
        drawn,
        place: Place::Closed,
        ways: None,
        _listening: listening,
    });
    hear_actions(cx);
    cx.on_app_quit(|cx| {
        leave(cx);
        std::future::ready(())
    })
    .detach();
    cx.spawn(async move |cx| {
        while let Some(news) = told.next().await {
            cx.update(|cx| hear(news, cx));
        }
    })
    .detach();
    cx.spawn(async move |cx| {
        loop {
            cx.background_executor().timer(TICK).await;
            cx.update(|cx| {
                if is_open(cx) {
                    with_window(cx, |shell, _, cx| shell.tick(cx));
                }
                updates::tick(cx);
            });
        }
    })
    .detach();
}

fn is_open(cx: &App) -> bool {
    matches!(cx.global::<Zoba>().place, Place::Open(..))
}

fn hear(news: News, cx: &mut App) {
    match news {
        News::Open(paths) => {
            cx.activate(true);
            with_window(cx, move |shell, window, cx| {
                window.activate_window();
                shell.open(paths, window, cx);
            });
        }
        News::Show => show(cx),
        News::Happened(event) => {
            if is_open(cx) {
                with_window(cx, move |shell, window, cx| shell.hear(&event, window, cx));
            }
        }
        News::Fonts => {
            if is_open(cx) {
                with_window(cx, |shell, _, cx| shell.fonts_arrived(cx));
            }
        }
        News::Ways(ways) => {
            cx.global_mut::<Zoba>().ways = Some(ways.clone());
            if is_open(cx) {
                with_window(cx, |shell, _, cx| shell.look_for_agents(ways, cx));
            }
        }
    }
}

/// Shows the window after a click in the Dock. Zoba hears the same when an
/// agent starts it although it runs already, but isn't made the active app
/// then: that has to stay out of the user's way.
fn show(cx: &mut App) {
    cx.spawn(async move |cx| {
        for _ in 0..ACTIVE_TRIES {
            if system::is_active() {
                return cx.update(|cx| {
                    with_window(cx, |_, window, _| window.activate_window());
                });
            }
            cx.background_executor().timer(ACTIVE_WAIT).await;
        }
    })
    .detach();
}

/// What can be done when no window is there to do it.
fn hear_actions(cx: &mut App) {
    cx.on_action(|_: &Quit, cx| cx.quit())
        .on_action(|_: &HideZoba, cx| cx.hide())
        .on_action(|_: &HideOthers, cx| cx.hide_other_apps())
        .on_action(|_: &ShowAllApps, cx| cx.unhide_other_apps())
        .on_action(|_: &NewDesign, cx| later(cx, Shell::new_design))
        .on_action(|_: &OpenDesign, cx| later(cx, Shell::choose_files))
        .on_action(|_: &Import, cx| later(cx, Shell::choose_files))
        .on_action(|_: &ImportPage, cx| later(cx, Shell::open_import))
        .on_action(|_: &OpenSettings, cx| later(cx, Shell::open_settings))
        .on_action(|_: &CheckForUpdates, cx| later(cx, Shell::check_for_updates))
        .on_action(|_: &WhatsNew, cx| later(cx, Shell::open_news));
}

/// Does something in the window once whatever goes on now is over.
fn later(cx: &mut App, work: fn(&mut Shell, &mut Window, &mut Context<Shell>)) {
    cx.defer(move |cx| with_window(cx, work));
}

/// Does something in the window. When it was closed it is opened again.
pub fn with_window(
    cx: &mut App,
    work: impl FnOnce(&mut Shell, &mut Window, &mut Context<Shell>) + 'static,
) {
    match &mut cx.global_mut::<Zoba>().place {
        Place::Open(handle, shell) => {
            let (handle, shell) = (*handle, shell.clone());
            let done = handle.update(cx, |_, window, cx| {
                shell.update(cx, |shell, cx| work(shell, window, cx));
            });
            // It was closed right now, so there is nothing left to do it in.
            done.ok();
        }
        Place::Opening(waiting) => waiting.push(Box::new(work)),
        Place::Closed => {
            open(true, Vec::new(), cx);
            with_window(cx, work);
        }
    }
}

/// Where the window goes: where it was the last time, if that can be seen.
fn bounds(cx: &App) -> Bounds<Pixels> {
    let kept = settings::of(cx).window;
    let own = kept.map(|[x, y, w, h]| Bounds::new(point(px(x), px(y)), size(px(w), px(h))));
    let is_seen = |own: &Bounds<Pixels>| {
        let screens = cx.displays();
        // The tabs have to be there to take hold of.
        let grip = Bounds::new(own.origin, size(own.size.width, px(40.0)));
        screens.iter().any(|screen| {
            let shared = screen.bounds().intersect(&grip);
            shared.size.width > px(100.0) && shared.size.height >= px(20.0)
        })
    };
    own.filter(is_seen)
        .unwrap_or_else(|| Bounds::centered(None, size(px(SIZE.0), px(SIZE.1)), cx))
}

fn options(is_in_front: bool, cx: &App) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds(cx))),
        titlebar: Some(TitlebarOptions {
            title: Some("Zoba".into()),
            appears_transparent: true,
            traffic_light_position: Some(BUTTONS),
        }),
        window_background: system::background(),
        focus: is_in_front,
        app_owns_titlebar_drag: true,
        // Only Linux asks for these: what the window belongs to in its
        // launcher, and that the tabs are its title bar.
        app_id: Some("zoba".to_owned()),
        window_decorations: Some(WindowDecorations::Client),
        window_min_size: Some(size(px(LEAST.0), px(LEAST.1))),
        ..WindowOptions::default()
    }
}

/// Where the Mac's three buttons are: in the middle of the tabs.
const BUTTONS: Point<Pixels> = Point {
    x: px(14.0),
    y: px(13.0),
};

/// Opens the window with what was open the last time, and these files.
pub fn open(is_in_front: bool, files: Vec<PathBuf>, cx: &mut App) {
    let zoba = cx.global_mut::<Zoba>();
    if !matches!(zoba.place, Place::Closed) {
        return;
    }
    zoba.place = Place::Opening(Vec::new());
    let (desk, drawn, ways) = (zoba.desk.clone(), zoba.drawn, zoba.ways.clone());
    let options = options(is_in_front, cx);
    let opened = cx.open_window(options, move |window, cx| {
        let shell = cx.new(|cx| Shell::new(&desk, drawn, window, cx));
        let own = shell.downgrade();
        window.on_window_should_close(cx, move |_, cx| {
            own.update(cx, Shell::leave).ok();
            cx.global_mut::<Zoba>().place = Place::Closed;
            true
        });
        window
            .observe_window_appearance(|window, cx| {
                look::wear(settings::of(cx).look, window.appearance(), cx);
            })
            .detach();
        // An agent may have started this Zoba, and nobody has seen it before.
        shell.update(cx, |_, cx| {
            cx.observe_window_activation(window, |_, window, cx| {
                if window.is_window_active() {
                    cx.defer(|cx| updates::greet(true, cx));
                }
            })
            .detach();
        });
        cx.new(|cx| {
            let root = Root::new(shell, window, cx);
            if system::background() == WindowBackgroundAppearance::Opaque {
                root
            } else {
                // The shell paints everything that isn't the canvas.
                root.bg(transparent_black())
            }
        })
    });
    cx.spawn(async move |cx| {
        let opened = opened.await;
        cx.update(|cx| {
            let Ok(handle) = opened else {
                cx.global_mut::<Zoba>().place = Place::Closed;
                return;
            };
            let shell = handle.read(cx).ok().and_then(|root| {
                let own = root.view().clone();
                own.downcast::<Shell>().ok()
            });
            let Some(shell) = shell else { return };
            let own = Place::Open(handle.into(), shell);
            let place = std::mem::replace(&mut cx.global_mut::<Zoba>().place, own);
            #[cfg(target_os = "linux")]
            if !is_in_front {
                // A new window comes to the front there, whatever is asked for.
                with_window(cx, |_, window, _| window.minimize_window());
            }
            with_window(cx, move |shell, window, cx| {
                shell.open_again(files, window, cx);
                if let Some(ways) = ways {
                    shell.look_for_agents(ways, cx);
                }
            });
            if let Place::Opening(waiting) = place {
                for work in waiting {
                    with_window(cx, work);
                }
            }
        });
    })
    .detach();
}

/// Leaves the window, which is about to be closed by a button of our own.
#[cfg(target_os = "linux")]
pub(crate) fn leave_window(cx: &mut App) {
    let Some(zoba) = cx.try_global::<Zoba>() else {
        return;
    };
    if let Place::Open(_, shell) = &zoba.place {
        shell.clone().update(cx, Shell::leave);
        cx.global_mut::<Zoba>().place = Place::Closed;
    }
}

/// Saves everything before Zoba goes. Agents are shown out first, and a newer
/// Zoba comes in last.
fn leave(cx: &mut App) {
    if is_open(cx) {
        with_window(cx, |shell, _, cx| shell.leave(cx));
    }
    settings::flush(cx);
    let zoba = cx.global_mut::<Zoba>();
    drop(zoba.door.take());
    // What can't be written now is in the history, and is there the next
    // time.
    drop(zoba.desk.engine().shut_down());
    updates::leave(cx);
}

/// Tells about every font that arrives.
fn watch_fonts(desk: &Desk, tell: UnboundedSender<News>) -> std::io::Result<()> {
    let fonts = desk.studio().stock().fonts.clone();
    std::thread::Builder::new()
        .name("zoba fonts".to_owned())
        .spawn(move || {
            let mut version = fonts.version();
            loop {
                fonts.wait_past(version, Duration::from_secs(3_600));
                let now = fonts.version();
                if now != version && tell.unbounded_send(News::Fonts).is_err() {
                    return;
                }
                version = now;
            }
        })
        .map(drop)
}

#[cfg(test)]
#[path = "app_tests.rs"]
mod tests;
