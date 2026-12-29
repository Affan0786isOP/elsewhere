//! Whether a game, or another program that fills the screen, is what the user is at: Elsewhere then
//! keeps still sooner, and a window it hides wholly is as one put away. Windows has no word for a
//! game; what fills its whole screen for a while, with no frame, is taken for one.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use shell_core::window::ScreenRect;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow};
use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
use windows::Win32::UI::WindowsAndMessaging::{
    EVENT_SYSTEM_FOREGROUND, GWL_STYLE, GetForegroundWindow, GetWindowLongW, IsZoomed, WINEVENT_OUTOFCONTEXT, WS_CAPTION,
};

use crate::app_window::AppWakeHandle;
use crate::window_query;

/// What fills the screen for less may be a picture being cut out of it, or a film's first look.
const STAYS: Duration = Duration::from_secs(40);

/// What the shell itself fills a screen with.
const SHELL: [&str; 5] = ["Progman", "WorkerW", "XamlExplorerHostIslandWindow", "MultitaskingViewFrame", "Windows.UI.Core.CoreWindow"];

/// The program in front that fills its screen, and that screen.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Filling {
    window: isize,
    screen: ScreenRect,
}

/// What fills the screen now, and since when.
#[derive(Default)]
pub(super) struct Game {
    seen: Option<(Filling, Instant)>,
    /// Listens for another window coming in front, for as long as one is on.
    watch: Option<FrontWatch>,
}

impl Game {
    /// Looks at what is in front, when that is `wanted`.
    pub(super) fn look(&mut self, wanted: bool, wake: AppWakeHandle) {
        let was = self.is_on();
        let on = self.see(filling().filter(|_| wanted), Instant::now());
        if on != was {
            self.watch = on.then(|| FrontWatch::new(wake)).flatten();
        }
    }

    /// Whether another window came in front since it was last asked.
    pub(super) fn heard(&self) -> bool {
        self.watch.as_ref().is_some_and(|watch| watch.heard.replace(false))
    }

    /// Without what tells of its end there is none: a window would stay hidden after it.
    pub(super) fn is_on(&self) -> bool {
        self.watch.is_some()
    }

    /// Whether it hides `window` wholly.
    pub(super) fn hides(&self, window: Option<ScreenRect>) -> bool {
        self.is_on() && self.seen.zip(window).is_some_and(|((filling, _), window)| fills(window, filling.screen))
    }

    fn see(&mut self, now_there: Option<Filling>, now: Instant) -> bool {
        self.seen = now_there.map(|filling| match self.seen {
            Some((before, since)) if before == filling => (filling, since),
            _ => (filling, now),
        });
        self.seen.is_some_and(|(_, since)| now.saturating_duration_since(since) >= STAYS)
    }
}

/// Whether `outer` holds all of `inner`.
fn fills(inner: ScreenRect, outer: ScreenRect) -> bool {
    inner.x >= outer.x && inner.y >= outer.y && inner.x + inner.width <= outer.x + outer.width && inner.y + inner.height <= outer.y + outer.height
}

fn filling() -> Option<Filling> {
    // SAFETY: Reads which window is in front.
    let hwnd = unsafe { GetForegroundWindow() };
    let raw = hwnd.0 as isize;
    if raw == 0 || window_query::is_own_window(hwnd) || window_query::floats_over_apps(raw) || SHELL.contains(&window_query::class_name(hwnd).as_str()) {
        return None;
    }
    // SAFETY: Plain reads of that window; a maximized one with a frame leaves the taskbar its place,
    // or covers it only while that hides.
    let framed = unsafe { IsZoomed(hwnd).as_bool() && GetWindowLongW(hwnd, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0 };
    if framed {
        return None;
    }
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    // SAFETY: `info` is a valid output whose size is set.
    if !unsafe { GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info) }.as_bool() {
        return None;
    }
    let all = info.rcMonitor;
    let screen = ScreenRect::new(all.left, all.top, all.right - all.left, all.bottom - all.top);
    window_query::window_rect(hwnd).filter(|&rect| fills(screen, rect)).map(|_| Filling { window: raw, screen })
}

type Watcher = (Rc<Cell<bool>>, AppWakeHandle);

thread_local! {
    static WATCHERS: RefCell<Vec<Watcher>> = const { RefCell::new(Vec::new()) };
}

/// Hears any window come in front, until it is dropped.
struct FrontWatch {
    hook: HWINEVENTHOOK,
    heard: Rc<Cell<bool>>,
}

impl FrontWatch {
    fn new(wake: AppWakeHandle) -> Option<Self> {
        // SAFETY: An out-of-context hook, called on this thread and removed on it when dropped.
        let hook = unsafe { SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, None, Some(on_front), 0, 0, WINEVENT_OUTOFCONTEXT) };
        if hook.is_invalid() {
            return None;
        }
        // One that came while it was set is looked for too.
        let heard = Rc::new(Cell::new(true));
        WATCHERS.with(|all| all.borrow_mut().push((heard.clone(), wake)));
        wake.wake();
        Some(Self { hook, heard })
    }
}

impl Drop for FrontWatch {
    fn drop(&mut self) {
        // SAFETY: Set by this thread.
        let _ = unsafe { UnhookWinEvent(self.hook) };
        WATCHERS.with(|all| all.borrow_mut().retain(|(heard, _)| !Rc::ptr_eq(heard, &self.heard)));
    }
}

unsafe extern "system" fn on_front(_hook: HWINEVENTHOOK, _event: u32, _hwnd: HWND, _object: i32, _child: i32, _thread: u32, _time: u32) {
    WATCHERS.with(|all| {
        let Ok(all) = all.try_borrow() else {
            return;
        };
        for (heard, wake) in all.iter() {
            heard.set(true);
            wake.wake();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: ScreenRect = ScreenRect { x: 0, y: 0, width: 1920, height: 1080 };

    #[test]
    fn what_fills_the_screen_is_a_game_only_when_it_stays() {
        let (mut game, start) = (Game::default(), Instant::now());
        let one = |window| Some(Filling { window, screen: SCREEN });
        assert!(!game.see(one(1), start));
        assert!(!game.see(one(1), start + STAYS / 2));
        assert!(game.see(one(1), start + STAYS));
        assert!(!game.see(one(2), start + STAYS), "another one starts anew");
        assert!(!game.see(None, start + STAYS * 3));
        assert!(!game.see(one(2), start + STAYS * 3));
        assert!(game.see(one(2), start + STAYS * 4));
    }

    #[test]
    fn a_window_on_another_screen_is_not_behind_it() {
        assert!(fills(ScreenRect::new(100, 100, 800, 600), SCREEN) && fills(SCREEN, SCREEN));
        assert!(!fills(ScreenRect::new(1900, 100, 800, 600), SCREEN), "partly beside it");
        assert!(!fills(ScreenRect::new(2000, 100, 800, 600), SCREEN));
    }
}
