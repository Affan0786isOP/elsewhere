//! F11: the window fills the display with the page alone, as in Chrome. The tabs and the toolbar come
//! when the pointer touches the top of the display or the address is written in, and go again after.
//!
//! A page that fills the display by itself (a film) is another matter: `full_screen` in [`SonariApp`].
//! The two may be on at once, and the window stays whole until both are over.

use windows::Win32::Foundation::POINT;
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, KillTimer, SetTimer};

use super::SonariApp;
use crate::app_window::MakoAppWindow;

const WM_TIMER: u32 = 0x0113;
const TIMER: usize = 0x46_31;
/// How often it is looked where the pointer is, in milliseconds: over a page only the engine hears of
/// it. Nothing runs outside of full screen.
const LOOKS: u32 = 100;
/// How far under the toolbar the pointer may go before it leaves, in pixels at 100%.
const SLACK: f32 = 36.0;

#[derive(Debug, Default)]
pub(super) struct Whole {
    on: bool,
    /// The tabs and the toolbar are there for now.
    peek: bool,
}

impl Whole {
    /// Whether the window fills the display.
    pub(super) fn is_on(&self) -> bool {
        self.on
    }

    /// Whether the page has all of the window.
    pub(super) fn hides_bar(&self) -> bool {
        self.on && !self.peek
    }
}

/// Whether the toolbar shows, with the pointer `y` under the top of the display, none when it is on
/// another one. `was` it there, `needed` for something open or written in it, down to `foot`.
fn peeks(was: bool, needed: bool, y: Option<f32>, foot: f32) -> bool {
    needed || y.is_some_and(|y| y < 1.0 || was && y < foot)
}

impl SonariApp {
    /// F11: into full screen, or out of it. A film that fills the display goes first.
    pub(super) fn toggle_full_screen(&mut self, window: &mut MakoAppWindow) {
        if let Some(id) = self.full_screen {
            self.web.exit_full_screen(id);
            return;
        }
        self.whole = Whole { on: !self.whole.on, peek: false };
        // SAFETY: A timer of this thread's window.
        unsafe {
            if self.whole.on {
                SetTimer(Some(window.hwnd()), TIMER, LOOKS, None);
            } else {
                let _ = KillTimer(Some(window.hwnd()), TIMER);
            }
        }
        if self.whole.on {
            self.close_popovers();
            self.blur_address();
        }
        window.set_full_screen(self.whole.on);
        self.relayout();
    }

    /// Whether the message was this module's: it is time to look where the pointer is.
    pub(super) fn whole_message(&mut self, window: &MakoAppWindow, msg: u32, wparam: usize) -> bool {
        if (msg, wparam) != (WM_TIMER, TIMER) {
            return false;
        }
        // One of its menus has the front, or another program: all stays as it is.
        if self.whole.on && self.full_screen.is_none() && window.is_active() {
            let mut at = POINT::default();
            // SAFETY: Writes the pointer's place into a local.
            let known = unsafe { GetCursorPos(&raw mut at) }.is_ok();
            let r = window.window_rect();
            let here = known && (r.x..r.x + r.width).contains(&at.x) && (r.y..r.y + r.height).contains(&at.y);
            let y = here.then(|| (at.y - r.y) as f32);
            let peek = peeks(self.whole.peek, self.needs_bar(), y, self.layout.chrome.bottom() + SLACK * self.scale);
            if peek != self.whole.peek {
                self.whole.peek = peek;
                self.relayout();
                window.wake_handle().wake();
            }
        }
        true
    }

    /// Whether something is open on the toolbar, held there or written in it.
    fn needs_bar(&self) -> bool {
        self.field_focused
            || self.list.is_some()
            || self.downloads_open
            || self.fav_menu.is_some()
            || self.site_panel.is_some()
            || self.privacy.panel_open()
            || self.pressed.is_some()
            || self.drag.is_some()
            || self.web.overlay().is_some() && !self.web.has_panel()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_toolbar_comes_at_the_top_and_goes_below_itself() {
        let foot = 120.0;
        assert!(!peeks(false, false, Some(40.0), foot), "over the page, where it would be");
        assert!(peeks(false, false, Some(0.0), foot), "the top is touched");
        assert!(peeks(true, false, Some(40.0), foot) && peeks(true, false, Some(110.0), foot));
        assert!(!peeks(true, false, Some(300.0), foot) && !peeks(true, false, None, foot));
        assert!(peeks(false, true, Some(300.0), foot), "the address is written in");
    }

    #[test]
    fn the_page_has_the_window_only_while_the_toolbar_is_away() {
        assert!(!Whole::default().hides_bar());
        assert!(Whole { on: true, peek: false }.hides_bar());
        assert!(!Whole { on: true, peek: true }.hides_bar());
    }
}
