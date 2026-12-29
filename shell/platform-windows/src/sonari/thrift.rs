//! What Elsewhere itself does to take little memory: it knows how much room the PC has left, gives
//! back what its start made and let go of, and what a window that was put away does not need. The
//! tabs that sleep are in `mod.rs` (`sleep_idle_tabs`); what the engine is told is `engine_flags`.

use std::sync::Once;
use std::time::{Duration, Instant};

use shell_core::sonari::settings::Room;
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

use super::game::Game;
use super::{SonariApp, Surface};
use crate::app_window::MakoAppWindow;

/// How often the PC's memory is looked at.
const EVERY: Duration = Duration::from_secs(10);
/// A window put away for so long is not about to come back.
const AWAY: Duration = Duration::from_secs(50);

#[derive(Default)]
pub(super) struct Thrift {
    pub room: Room,
    looked: Option<Instant>,
    away: Away,
    pub game: Game,
}

/// Since when the window is minimized, and whether its memory was given back since.
#[derive(Debug, Default)]
struct Away {
    since: Option<Instant>,
    given: bool,
}

impl Away {
    /// Whether the memory is to be given back now: once each time the window is `minimized`, and
    /// not while another of ours is `used`.
    fn due(&mut self, minimized: bool, used: bool, now: Instant) -> bool {
        if !minimized {
            *self = Self::default();
            return false;
        }
        let since = *self.since.get_or_insert(now);
        let due = !self.given && !used && now.saturating_duration_since(since) >= AWAY;
        self.given |= due;
        due
    }
}

/// Whether the window in front is one of this program's.
fn is_used() -> bool {
    let mut of = 0;
    // SAFETY: Reads which window is in front and whose it is.
    unsafe {
        GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut of));
        of == GetCurrentProcessId()
    }
}

/// Gives back what was freed, on a thread of its own; with `all`, also what is not in use now, which
/// Windows brings back as it is touched.
fn give_back(all: bool) {
    let _ = std::thread::Builder::new().name("sonari-thrift".into()).spawn(move || {
        crate::dpi::give_back_freed_memory();
        if all {
            crate::dpi::trim_process_working_set();
        }
    });
}

impl SonariApp {
    /// Looks at the memory; called whenever the window wakes, which it does once a minute at least.
    pub(super) fn keep_thrift(&mut self, window: &MakoAppWindow) {
        let now = Instant::now();
        // The game went, or another window came over it: the pages are shown again at once.
        if self.thrift.game.heard() {
            self.look_for_game(window);
        }
        if self.thrift.looked.is_some_and(|at| now.duration_since(at) < EVERY) {
            return;
        }
        // The lists of the blocker and the pictures were read by then, and most of that let go of.
        static STARTED: Once = Once::new();
        if self.thrift.looked.is_some() {
            STARTED.call_once(|| give_back(false));
        }
        self.thrift.looked = Some(now);
        self.thrift.room = Room::of(crate::island::memory_used().unwrap_or(0.0));
        self.look_for_game(window);
        let hidden = window.is_minimized() || self.thrift.game.hides(crate::window_query::frame_rect(window.hwnd()));
        if self.thrift.away.due(hidden, is_used(), now) {
            give_back(true);
        }
    }

    /// Looks whether a game is on, and whether it hides this window: its pages are then told so.
    fn look_for_game(&mut self, window: &MakoAppWindow) {
        self.thrift.game.look(self.prefs.settings.games_first, window.wake_handle());
        let behind = self.thrift.game.hides(crate::window_query::frame_rect(window.hwnd()));
        self.web.set_behind(behind);
    }

    /// The window was minimized over a page: what is behind the Start Page is made again when it
    /// comes back.
    pub(super) fn drop_start_picture(&mut self) {
        if self.surface() == Surface::Web {
            (self.start_backdrop, self.start_wanted) = (None, None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_put_away_gives_back_once_and_again_the_next_time() {
        let (mut away, start) = (Away::default(), Instant::now());
        assert!(!away.due(true, false, start));
        assert!(!away.due(true, false, start + AWAY / 2));
        assert!(!away.due(true, true, start + AWAY), "another window of ours is in use");
        assert!(away.due(true, false, start + AWAY * 2));
        assert!(!away.due(true, false, start + AWAY * 3), "once");
        assert!(!away.due(false, false, start + AWAY * 4));
        assert!(!away.due(true, false, start + AWAY * 5), "its time starts anew");
        assert!(away.due(true, false, start + AWAY * 6));
    }
}
