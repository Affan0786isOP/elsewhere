//! Where the settings open: in a window of their own, or in a tab of one that browses when that was
//! chosen (`settings_in_tab`). The window is one for all the windows of Sonari, of the same size on
//! every section and which the user can size. It is a [`SonariApp`] as the others are, whose only tab
//! is the settings. Here is what it does otherwise: its place and its size, what it writes, and what
//! it leaves to the windows that browse.

use mako_chrome::TrafficLightsLayout;
use shell_core::ScreenRect;
use shell_core::i18n::fill;
use shell_core::sonari::settings::{SonariSettings, TabLayout, WindowButtons, site_key};
use shell_core::sonari::update::ReopenWindow;
use shell_core::sonari::{OwnPage, START_URL, SonariPreferences, internal_address, is_own_page, own_page};

use super::prefs::Pane;
use super::prefs_form::{self, TALL, WIDTH};
use super::prefs_places::Place;
use super::together::{Errand, Order, monitor_at};
use super::{Command, Damage, SonariApp, Surface, win_buttons, write_atomically};
use crate::app_window::MakoAppWindow;

/// How far in from the edge the Marbles are, which are in the middle of the bar, and how tall Close is
/// as Windows has it.
const LIGHTS_IN: f32 = 18.0;
const CLOSE_H: f32 = 32.0;
/// The least the window can be, in DIPs: the sections by their marks, and room for a question over
/// the page.
pub(super) const PREFS_MIN: (i32, i32) = (600, 460);

/// What the window of the settings has besides.
#[derive(Default)]
pub(super) struct PrefsWindow {
    /// Its name as Windows has it.
    title: String,
}

/// The place in the settings `url` asks for, when it is an address of theirs: none in it is where
/// they were last.
pub(super) fn settings_asked(url: &str) -> Option<Option<Place>> {
    let inside = internal_address(url);
    match own_page(inside.as_deref().unwrap_or(url))? {
        OwnPage::Settings(section) => Some(section.and_then(Place::parse)),
        _ => None,
    }
}

/// `window` comes back without the tabs the settings had before they had a window; before its own
/// there are `pinned` others.
pub(super) fn without_settings(window: &mut ReopenWindow, pinned: usize) {
    for n in (0..window.tabs.len()).rev() {
        if settings_asked(&window.tabs[n]).is_none() {
            continue;
        }
        window.tabs.remove(n);
        if n < window.stacks.len() {
            window.stacks.remove(n);
        }
        let gone = pinned + n;
        if window.front > gone {
            window.front -= 1;
        }
        window.halves.retain(|&(left, right, _)| left != gone && right != gone);
        for (left, right, _) in &mut window.halves {
            *left -= usize::from(*left > gone);
            *right -= usize::from(*right > gone);
        }
    }
}

/// Where the window opens: where it was left, and as big (`size`, in DIPs), or in the middle of the
/// display `near` is on.
pub(super) fn opening_place(spot: Option<(i32, i32)>, size: Option<(i32, i32)>, near: Option<ScreenRect>, pointer: (i32, i32)) -> ScreenRect {
    let (wide, tall) = size.map_or((WIDTH, TALL), |(wide, tall)| (wide.max(PREFS_MIN.0) as f32, tall.max(PREFS_MIN.1) as f32));
    let size = |area: ScreenRect, s: f32| (((wide * s).round() as i32).min(area.width), ((tall * s).round() as i32).min(area.height));
    // Enough of its bar has to be there to take it by.
    const HOLD: (i32, i32) = (80, 12);
    if let Some((x, y)) = spot
        && let Some((area, s)) = monitor_at((x + HOLD.0, y + HOLD.1)).filter(|(area, _)| y >= area.y)
    {
        let (width, height) = size(area, s);
        return ScreenRect::new(x, y.min(area.y + area.height - height).max(area.y), width, height);
    }
    let middle = near.map_or(pointer, |r| (r.x + r.width / 2, r.y + r.height / 2));
    let (area, s) = monitor_at(middle).or_else(|| monitor_at(pointer)).unwrap_or((ScreenRect::new(0, 0, 1280, 720), 1.0));
    let (width, height) = size(area, s);
    ScreenRect::new(area.x + (area.width - width) / 2, area.y + (area.height - height) / 3, width, height)
}

impl SonariApp {
    /// Whether this is the window of the settings.
    pub(super) fn is_settings(&self) -> bool {
        self.prefs_window.is_some()
    }

    /// Whether the settings are what is in front here, in their window or in a tab.
    pub(super) fn shows_settings(&self) -> bool {
        self.surface() == Surface::Settings
    }

    /// Whether a tab of this window can have the settings. A private window writes none and an app's
    /// has no tabs: asked for there, they open in one that browses.
    fn takes_settings(&self) -> bool {
        self.settings().settings_in_tab && !self.is_settings() && !self.private && !self.is_app()
    }

    /// Opens the settings at `place`, or where they were, in the tab that has them or in a new one.
    pub(super) fn open_settings_tab(&mut self, window: &mut MakoAppWindow, place: Option<Place>) {
        let is = |page: OwnPage<'_>| matches!(page, OwnPage::Settings(_));
        let open = self.tabs.all().iter().find(|tab| own_page(&tab.url).is_some_and(is)).map(|tab| tab.url.clone());
        let url = match place {
            Some(place) => place.address(),
            None => open.unwrap_or_else(|| self.shared.settings_place.borrow().address()),
        };
        self.open_own(window, &url, is);
    }

    /// Where the settings open was just chosen in them: they go there at once.
    pub(super) fn move_settings(&mut self, window: &mut MakoAppWindow) {
        if !self.is_settings() {
            // The tab they were in opens their window as it is shown again.
            self.show_active(window);
        } else if self.settings().settings_in_tab {
            // This window closes once the tab is there.
            let (place, profile) = (Some(self.prefs_nav.place.clone()), Some(self.profile.clone()));
            self.shared.order(Order::Settings { place, near: Some(window.window_rect()), profile });
        }
    }

    /// The tab in front is another: what was being typed or chosen in the settings is over.
    pub(super) fn settings_left(&mut self, window: &mut MakoAppWindow) {
        if !self.shows_settings() {
            self.commit_field(window);
            self.close_picks();
            self.stop_calls();
            self.prefs_nav.leave_fields();
            self.prefs_search_focused = false;
        }
    }

    /// Opens the settings at `place`, or where they were, where they are to open.
    pub(super) fn open_settings_at(&mut self, window: &MakoAppWindow, place: Option<Place>) {
        if !self.is_settings() {
            self.shared.order(Order::Settings { place, near: Some(window.window_rect()), profile: Some(self.profile.clone()) });
        } else if let Some(place) = place {
            self.go_to(place);
        }
    }

    /// Where the window's own buttons are: it is only closed.
    pub(super) fn prefs_lights(&self) -> TrafficLightsLayout {
        let buttons = self.prefs.settings.window_buttons;
        let bar = (if buttons == WindowButtons::Windows { CLOSE_H } else { prefs_form::CHROME } * self.scale).round();
        win_buttons::place(buttons, self.width as f32, bar, LIGHTS_IN, self.scale, true)
    }

    /// Whether `(x, y)` is where the window is taken by: the bar, but for what is there.
    pub(super) fn on_prefs_bar(&self, x: f32, y: f32) -> bool {
        self.is_settings()
            && y < prefs_form::CHROME * self.scale
            && self.layout.lights.hit_button(x, y).is_none()
            && self.surfaces.prefs.as_ref().is_none_or(|(page, geom)| geom.hit_on(page, false, x, y).is_none())
    }

    /// Gives the window the name of what it shows.
    pub(super) fn fit_prefs(&mut self, window: &mut MakoAppWindow) {
        if self.is_settings() && self.damage == Damage::Full {
            self.name_prefs(window);
            self.prefs_stale();
        }
    }

    /// The window is called by the section it shows, in Windows' lists of windows.
    fn name_prefs(&mut self, window: &mut MakoAppWindow) {
        let t = self.strings();
        let title = fill(t.settings_window, &[&self.pane().label(t)]);
        if let Some(own) = self.prefs_window.as_mut().filter(|own| own.title != title) {
            window.set_title(&title);
            own.title = title;
        }
    }

    /// Writes the settings as they are here, and where the window is: nothing else in the file is
    /// this window's.
    pub(super) fn persist_prefs(&mut self, window: &MakoAppWindow) {
        let rect = window.window_rect();
        let spot = (!window.is_minimized()).then_some((rect.x, rect.y));
        // As big as it is in DIPs, for a display of another scale.
        let dips = |v: i32| (v as f32 / self.scale).round() as i32;
        let size = spot.map(|_| (dips(rect.width), dips(rect.height)));
        let moved = spot.is_some() && (self.shared.settings_spot.replace(spot) != spot || self.shared.settings_size.get() != size);
        if spot.is_some() {
            self.shared.settings_size.set(size);
        }
        self.sync_pages();
        let changed = self.settings_known != self.prefs.settings;
        if moved || changed {
            let raw = std::fs::read_to_string(&self.prefs_path);
            let kept = raw.ok().and_then(|raw| SonariPreferences::from_json(&raw)).unwrap_or_else(|| self.prefs.clone());
            // The next window opens with the sidebar when the tabs were just put there.
            let aside = self.prefs.settings.tab_layout == TabLayout::Vertical && kept.settings.tab_layout != TabLayout::Vertical;
            let settings = SonariSettings { sidebar: kept.settings.sidebar || aside, ..self.prefs.settings.clone() };
            self.prefs.pinned.clone_from(&kept.pinned);
            let disk = SonariPreferences { settings, settings_spot: self.shared.settings_spot.get(), settings_size: self.shared.settings_size.get(), ..kept };
            if let Some(json) = disk.to_json_pretty() {
                write_atomically(&self.prefs_path, &json);
            }
            self.prefs_seen = super::file_stamp(&self.prefs_path);
            self.pages_seen.clone_from(&self.prefs.settings.start_pages);
        }
        if changed {
            self.settings_known = self.prefs.settings.clone();
            self.shared.order(Order::Follow {
                from: window.hwnd(),
                settings: Box::new(self.prefs.settings.clone()),
                pins: (self.prefs.pinned.clone(), self.prefs.other_pins.clone()),
            });
        }
        self.save_library();
    }

    /// Whether `url` is opened in another window: the settings in theirs, unless they have a tab, and all else, asked for in
    /// theirs, in one that browses.
    pub(super) fn opens_elsewhere(&mut self, window: &MakoAppWindow, url: &str) -> bool {
        match settings_asked(url) {
            Some(_) if self.takes_settings() && own_page(url).is_some() => return false,
            Some(place) => self.open_settings_at(window, place),
            None if self.is_settings() => self.send(Errand::Page(url.to_string())),
            None => return false,
        }
        true
    }

    /// Tab `id` comes to the front with the settings in it, from when they had a tab: they open, and
    /// it is a Start Page.
    pub(super) fn settle_settings_tab(&mut self, window: &MakoAppWindow, id: u64) {
        if self.is_settings() || self.takes_settings() {
            return;
        }
        let Some(place) = self.tabs.get(id).and_then(|tab| settings_asked(&tab.url)) else {
            return;
        };
        if let Some(tab) = self.tabs.get_mut(id) {
            tab.url = START_URL.to_string();
        }
        self.name_own_page(id, None);
        self.open_settings_at(window, place);
    }

    /// Does here what the settings asked for; `opened`, in a window made for it, which shows it already.
    pub(super) fn run_errand(&mut self, window: &mut MakoAppWindow, errand: Errand, opened: bool) {
        match errand {
            Errand::Page(_) | Errand::Run(Command::NewTab) | Errand::NewApp if opened => {}
            Errand::Page(url) => {
                self.open_tab(window, &url, true);
                self.after_switch(window);
            }
            Errand::Run(command) => self.run(window, command),
            Errand::Group(id) => self.show_set(window, Some(id), true),
            Errand::PrivacyReport => self.open_report(window),
            Errand::Welcome => self.open_welcome(window, super::welcome_ui::Greet::Again),
            Errand::News => self.open_welcome(window, super::welcome_ui::Greet::NewsAgain),
            Errand::NewApp => self.ask_for_app(window),
        }
    }

    /// The history was cleared in another window, all of it or from `since` on: what this one knew
    /// of it would come back with what it writes.
    pub(super) fn hear_forgotten(&mut self, since: Option<i64>) {
        match since {
            Some(since) => self.library.remove_since(since),
            None => self.library.clear_history(),
        }
        self.history_selected.clear();
        self.sync_library();
        self.clear_privacy(since);
        self.damage.mark(Damage::Full);
    }

    /// The pages of `site` open here start again.
    pub(super) fn reload_site(&self, site: &str) {
        for tab in self.tabs.all().iter().filter(|tab| site_key(&tab.url).as_deref() == Some(site)) {
            self.web.reload(tab.id);
        }
    }

    /// What was answered this time by a page about its site gives way to what was chosen for it since
    /// `before`.
    pub(super) fn forget_answers(&mut self, before: &SonariSettings) {
        for tab in self.tabs.all() {
            let (Some(told), Some(site)) = (self.told.get_mut(&tab.id), site_key(&tab.url)) else {
                continue;
            };
            let own = |set: &SonariSettings, kind| set.sites.get(&site).and_then(|own| own.permission(kind));
            told.retain(|&(kind, _)| own(before, kind) == own(&self.prefs.settings, kind));
        }
    }

    /// Has a window that browses do `errand`, a new one when there is none.
    pub(super) fn send(&self, errand: Errand) {
        self.shared.order(Order::Elsewhere(errand));
    }

    /// What a key asks of the settings' window: what is about pages is done in one that has them.
    pub(super) fn run_in_prefs(&mut self, window: &mut MakoAppWindow, command: Command) {
        self.commit_field(window);
        match command {
            Command::CloseTab => self.leave(window),
            Command::NextTab | Command::PreviousTab => self.next_pane(command == Command::NextTab),
            Command::Back | Command::Forward => drop(self.prefs_step(command == Command::Forward)),
            Command::Find => self.search_own_page(window),
            Command::NewWindow => self.open_window(false),
            Command::NewPrivateWindow => self.open_window(true),
            Command::NewTab | Command::ReopenTab | Command::ShowFavorites | Command::ShowHistory | Command::ShowDownloads | Command::OpenHistory => self.send(Errand::Run(command)),
            _ => {}
        }
    }

    fn next_pane(&mut self, on: bool) {
        let at = Pane::ALL.iter().position(|&pane| pane == self.pane()).unwrap_or(0);
        let to = if on { at + 1 } else { at + Pane::ALL.len() - 1 } % Pane::ALL.len();
        self.set_pane(Pane::ALL[to]);
    }

    /// The address of the page in front, for the windows that browse, and a mark of all their
    /// addresses: another one says that they changed.
    pub(super) fn pages_mark(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        self.tabs.active_id().hash(&mut hasher);
        for tab in self.tabs.all() {
            tab.url.hash(&mut hasher);
        }
        hasher.finish()
    }

    /// The sites of its tabs, and the address of the page in front when the homepage can be it.
    pub(super) fn pages_open(&self) -> (Vec<String>, Option<String>) {
        let front = self.tabs.active().map(|tab| &tab.url).filter(|url| !is_own_page(url) && url.starts_with("http"));
        (self.tabs.all().iter().filter_map(|tab| site_key(&tab.url)).collect(), front.cloned())
    }

    /// The pages open in the other windows are others now.
    pub(super) fn pages_changed(&mut self) {
        self.about.page_open = self.shared.front_page.borrow().is_some();
        self.prefs_changed();
        self.damage.mark(Damage::Full);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_comes_back_without_the_settings_it_had_in_tabs() {
        use shell_core::sonari::drops::StackMark;
        let tabs = ["https://a.test/", "mako://settings", "https://b.test/", "mako://settings/tabs"];
        let kept = |front| {
            let halves = vec![(1, 3, 0.4), (0, 2, 0.5)];
            let mut window = ReopenWindow { tabs: tabs.map(String::from).to_vec(), stacks: vec![StackMark::Auto; 4], front, halves, ..ReopenWindow::default() };
            without_settings(&mut window, 1);
            assert_eq!(window.halves, [(1, 2, 0.4)], "the two pages side by side, and not one with the settings");
            assert_eq!(window.tabs, ["https://a.test/", "https://b.test/"]);
            assert_eq!(window.stacks.len(), 2);
            window.front
        };
        assert_eq!(kept(0), 0, "the pinned one");
        assert_eq!(kept(1), 1);
        assert_eq!(kept(3), 2, "the second page, after one that went");
    }

    #[test]
    fn only_the_settings_addresses_open_them() {
        assert_eq!(settings_asked("mako://settings"), Some(None));
        assert_eq!(settings_asked("chrome://settings"), Some(None));
        assert_eq!(settings_asked("mako://settings/privacy"), Some(Some(Place::Pane(Pane::Privacy))));
        assert_eq!(settings_asked("chrome://extensions"), Some(Some(Place::Pane(Pane::Extensions))));
        assert_eq!(settings_asked("https://example.com/settings"), None);
        assert_eq!(settings_asked("mako://history"), None);
    }
}
