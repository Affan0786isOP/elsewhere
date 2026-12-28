//! The menu of the toolbar with the tabs on top: which buttons it has, ticked, by a right click
//! where it is empty; and, of a button with no menu of its own, that it goes.

use shell_core::i18n::SonariStrings;
use shell_core::sonari::settings::SonariSettings;
use shell_core::sonari::toolbar::{Item, Preset};
use shell_ui::{AnchorPlacement, GlassMenuIcon, WebIcon};
use windows::Win32::Foundation::POINT;
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::UI::WindowsAndMessaging::{HTCAPTION, WM_NCRBUTTONDBLCLK, WM_NCRBUTTONDOWN, WM_NCRBUTTONUP};

use super::SonariApp;
use super::layout::{Hit, Layout};
use super::menus::{Action, Builder};
use super::prefs::Pane;
use super::prefs_toolbar::name;
use super::start_buttons::Beside;
use crate::app_window::{AppWindowEvent, AppWindowHandler, MakoAppWindow, current_modifiers};

/// What there is to do to the toolbar from its menus.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BarAct {
    Show(Item, bool),
    Wear(Preset),
    Customize,
}

fn whole_menu(t: &SonariStrings, set: &SonariSettings) -> Builder {
    let mut b = Builder::default();
    for item in Item::ALL.into_iter().filter(|&item| item != Item::Address) {
        let on = set.shows(item);
        b.item_with(name(item, t), GlassMenuIcon::None, None, Action::Bar(BarAct::Show(item, !on)), on, true);
    }
    b.separator();
    for (preset, words) in Preset::ALL.into_iter().zip([t.bar_usual, t.bar_minimal]) {
        b.item_with(words, GlassMenuIcon::None, None, Action::Bar(BarAct::Wear(preset)), set.preset() == Some(preset), true);
    }
    customize(&mut b, t);
    b
}

fn button_menu(t: &SonariStrings, item: Item) -> Builder {
    let mut b = Builder::default();
    b.item(t.ext_from_bar, WebIcon::Close, None, Action::Bar(BarAct::Show(item, false)));
    customize(&mut b, t);
    b
}

fn customize(b: &mut Builder, t: &SonariStrings) {
    b.separator().item(t.bar_customize, WebIcon::Sliders, None, Action::Bar(BarAct::Customize));
}

/// The button of the toolbar that is at `hit`, of those that can go.
pub(super) const fn item_of(hit: Hit) -> Option<Item> {
    Some(match hit {
        Hit::Sidebar | Hit::TabGroups => Item::Sidebar,
        Hit::Back => Item::Back,
        Hit::Forward => Item::Forward,
        Hit::Reload => Item::Reload,
        Hit::Home => Item::Home,
        Hit::Privacy => Item::Privacy,
        Hit::Share => Item::Share,
        Hit::Downloads => Item::Downloads,
        Hit::Overview => Item::Tabs,
        _ => return None,
    })
}

impl Layout {
    /// Whether `(x, y)` is where the toolbar under the row of tabs is empty.
    fn on_empty_toolbar(&self, x: f32, y: f32) -> bool {
        let under = self.tab_strip.is_some_and(|strip| y >= strip.bottom() && y < self.toolbar.bottom());
        self.on_top() && under && self.is_drag_area(x, y)
    }
}

impl SonariApp {
    /// Where it is empty the toolbar is to Windows the title bar, whose right button is its own
    /// menu's: here it is ours. The row of tabs keeps that one. Windows would wait for the button to
    /// come up by itself, so it does not hear of it going down either.
    pub(super) fn toolbar_message(&mut self, window: &mut MakoAppWindow, msg: u32, wparam: usize, lparam: isize) -> Option<isize> {
        if !matches!(msg, WM_NCRBUTTONDOWN | WM_NCRBUTTONUP | WM_NCRBUTTONDBLCLK) || wparam != HTCAPTION as usize || self.is_locked() || self.is_settings() {
            return None;
        }
        let mut at = POINT { x: i32::from(lparam as i16), y: i32::from((lparam >> 16) as i16) };
        // SAFETY: Turns a point of the screen into one of this thread's own window.
        let _ = unsafe { ScreenToClient(window.hwnd(), &mut at) };
        let (x, y) = (at.x as f32, at.y as f32);
        if !self.layout.on_empty_toolbar(x, y) {
            return None;
        }
        if msg == WM_NCRBUTTONUP {
            self.on_event(window, AppWindowEvent::MouseDown { x, y, button: 1, mods: current_modifiers() });
        }
        Some(0)
    }

    /// Opens the toolbar's menu, or that of its button at `hit`. False where neither is.
    pub(super) fn toolbar_menu_at(&mut self, hit: Option<Hit>, x: f32, y: f32) -> bool {
        if !self.layout.on_top() {
            return false;
        }
        let t = self.strings();
        let menu = match hit.map(item_of) {
            // While it says whose the window is it stays.
            Some(Some(Item::Sidebar)) if self.beside() != Beside::Arrow || self.settings().sidebar => whole_menu(t, self.settings()),
            Some(Some(item)) => button_menu(t, item),
            None if self.layout.on_empty_toolbar(x, y) => whole_menu(t, self.settings()),
            _ => return false,
        };
        self.close_popovers();
        self.pending_menu = Some(menu.pending((x, y), AnchorPlacement::Cursor));
        true
    }

    pub(super) fn bar_act(&mut self, window: &mut MakoAppWindow, act: BarAct) {
        match act {
            BarAct::Show(item, on) => self.prefs.settings.show(item, on),
            BarAct::Wear(preset) => self.prefs.settings.wear(preset),
            BarAct::Customize => return self.open_settings(window, Pane::Appearance),
        }
        self.settings_changed(window);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shell_core::Language;
    use shell_core::i18n::sonari_strings_in;
    use shell_ui::GlassMenuEntry;

    /// The lines of `menu` with what each does and whether it is ticked.
    fn lines(menu: &Builder) -> Vec<(String, BarAct, bool)> {
        let act = |id: u32| menu.actions.iter().find(|(n, _)| *n == id).map(|(_, act)| act.clone());
        let line = |entry: &GlassMenuEntry| match entry {
            GlassMenuEntry::Item { id, label, checked, .. } => match act(*id) {
                Some(Action::Bar(act)) => Some((label.clone(), act, *checked)),
                other => panic!("{other:?}"),
            },
            _ => None,
        };
        menu.entries.iter().filter_map(line).collect()
    }

    #[test]
    fn the_menu_ticks_what_shows_and_turns_it_round() {
        let t = sonari_strings_in(Language::EnUs);
        let mut set = SonariSettings::default();
        set.show(Item::Share, false);
        let all = lines(&whole_menu(t, &set));
        assert!(!all.iter().any(|line| line.1 == BarAct::Show(Item::Address, false)));
        assert!(all.contains(&("Share".into(), BarAct::Show(Item::Share, true), false)));
        assert!(all.contains(&("Back".into(), BarAct::Show(Item::Back, false), true)));
        assert!(!all.iter().any(|line| matches!(line.1, BarAct::Wear(_)) && line.2), "it is neither of them");
        set.wear(Preset::Minimal);
        assert!(lines(&whole_menu(t, &set)).contains(&("Minimal".into(), BarAct::Wear(Preset::Minimal), true)));
        assert_eq!(lines(&button_menu(t, Item::Home)).iter().map(|line| line.1).collect::<Vec<_>>(), [BarAct::Show(Item::Home, false), BarAct::Customize]);
    }

    /// Only under the row of tabs, which keeps Windows' own menu, and only where nothing is.
    #[test]
    fn the_empty_toolbar_is_under_the_tabs() {
        use shell_core::sonari::settings::TabLayout;
        let of = |mode| {
            Layout::compute(super::super::layout::LayoutInput {
                width: 1251, height: 900, scale: 1.0, mode, tabs: 1, pinned: 0, active: 0, favorites: None, sidebar: false, full_screen: false,
                close_right: false, downloads: false, slide: None, extensions: 0, home: false, favorites_button: true, privacy_button: true,
                items: Item::ALL.into(), looks: Default::default(), buttons: Default::default(), drops: &[],
            })
        };
        let l = of(TabLayout::Top);
        let between = (l.reload.right() + l.address.x) * 0.5;
        assert!(l.on_empty_toolbar(between, l.address.center_y()) && l.on_empty_toolbar(2.0, l.toolbar.bottom() - 2.0));
        for (x, y) in [(between, 20.0), (l.address.center_x(), l.address.center_y()), (l.back.center_x(), l.back.center_y()), (2.0, l.toolbar.bottom() + 1.0)] {
            assert!(!l.on_empty_toolbar(x, y), "{x} {y}");
        }
        let other = of(TabLayout::Separate);
        assert!((0..other.toolbar.bottom() as i32).all(|y| !other.on_empty_toolbar(2.0, y as f32)));
    }

    #[test]
    fn what_has_a_menu_of_its_own_keeps_it() {
        for hit in [Hit::NewTab, Hit::PageMenu, Hit::Extension(0), Hit::MoreExtensions, Hit::Tab(0), Hit::Address, Hit::Favorites] {
            assert_eq!(item_of(hit), None, "{hit:?}");
        }
    }
}
