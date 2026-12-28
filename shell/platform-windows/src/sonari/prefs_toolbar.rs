//! The settings' group "Toolbar": which buttons it has and how it looks. With the tabs on top that is
//! all of them; the other layouts have three that can be hidden.

use shell_core::i18n::SonariStrings;
use shell_core::sonari::settings::{SonariSettings, TabLayout};
use shell_core::sonari::toolbar::{Item, Looks, Preset};

use super::prefs::{Group, Key, choice, group, index_of, toggle};

/// A row of it that is not one of the older settings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BarKey {
    /// Which buttons to start from.
    Preset,
    Shows(Item),
    Look(Look),
}

/// One of the toolbar's looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Look {
    Centred,
    Low,
    Clear,
    Cross,
}

impl Look {
    const ALL: [Self; 4] = [Self::Centred, Self::Low, Self::Clear, Self::Cross];

    const fn of(self, looks: &mut Looks) -> &mut bool {
        match self {
            Self::Centred => &mut looks.centred,
            Self::Low => &mut looks.low,
            Self::Clear => &mut looks.clear,
            Self::Cross => &mut looks.cross,
        }
    }

    const fn name(self, t: &SonariStrings) -> &'static str {
        match self {
            Self::Centred => t.bar_centred,
            Self::Low => t.bar_low,
            Self::Clear => t.bar_clear,
            Self::Cross => t.bar_cross,
        }
    }
}

/// What `item` is called, here and in the toolbar's own menu.
pub(super) fn name(item: Item, t: &SonariStrings) -> &'static str {
    match item {
        Item::Sidebar => t.bar_sidebar,
        Item::Back => t.ctx_back,
        Item::Forward => t.ctx_forward,
        Item::Reload => t.menu_reload,
        Item::Home => t.homepage,
        Item::Address => t.address_placeholder,
        Item::Privacy => t.privacy_report,
        Item::Extensions => t.pane_extensions,
        Item::Favorites => t.sidebar_bookmarks,
        Item::Share => t.bar_share,
        Item::Downloads => t.downloads_title,
        Item::Tabs => t.overview_title,
    }
}

/// The setting that is `item`'s.
fn key_of(item: Item) -> Key {
    match item {
        Item::Home => Key::ShowHome,
        Item::Favorites => Key::FavoritesButton,
        Item::Privacy => Key::PrivacyButton,
        _ => Key::Bar(BarKey::Shows(item)),
    }
}

pub(super) fn toolbar(set: &SonariSettings, t: &SonariStrings) -> Group {
    let bars = [
        toggle(Key::FavoritesBar, t.show_favorites_bar, set.favorites_bar),
        toggle(Key::FullAddress, t.show_full_address, set.show_full_address),
        toggle(Key::StatusBar, t.show_status_bar, set.status_bar),
    ];
    let mut rows = Vec::new();
    if set.tab_layout == TabLayout::Top {
        let preset = set.preset();
        let mut starts = vec![t.bar_usual, t.bar_minimal];
        // It is said that the buttons are the person's own, and not offered.
        starts.extend(preset.is_none().then_some(t.bar_own));
        rows.push(choice(Key::Bar(BarKey::Preset), t.form_toolbar, &starts, preset.map_or(starts.len() - 1, |preset| index_of(&Preset::ALL, preset))));
        let buttons = Item::ALL.into_iter().filter(|&item| item != Item::Address);
        rows.extend(buttons.map(|item| toggle(key_of(item), name(item, t), set.shows(item))));
        rows.extend(bars);
        let mut looks = set.toolbar.looks;
        rows.extend(Look::ALL.map(|look| toggle(Key::Bar(BarKey::Look(look)), look.name(t), *look.of(&mut looks))));
    } else {
        rows.extend([
            toggle(Key::ShowHome, t.show_home_button, set.show_home_button),
            toggle(Key::FavoritesButton, t.show_favorites_button, set.favorites_button),
            toggle(Key::PrivacyButton, t.privacy_button_row, set.privacy_button),
        ]);
        rows.extend(bars);
    }
    group(t.form_toolbar, rows)
}

pub(super) fn turn(set: &mut SonariSettings, key: BarKey, on: bool) {
    match key {
        BarKey::Preset => {}
        BarKey::Shows(item) => set.show(item, on),
        BarKey::Look(look) => *look.of(&mut set.toolbar.looks) = on,
    }
}

pub(super) fn choose(set: &mut SonariSettings, key: BarKey, index: usize) {
    if key == BarKey::Preset
        && let Some(&preset) = Preset::ALL.get(index)
    {
        set.wear(preset);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shell_core::Language;
    use shell_core::i18n::sonari_strings_in;

    #[test]
    fn every_button_has_one_row_with_the_tabs_on_top() {
        let t = sonari_strings_in(Language::EnUs);
        let mut set = SonariSettings::default();
        let keys = |set: &SonariSettings| toolbar(set, t).rows.iter().map(|row| row.key).collect::<Vec<_>>();
        for item in Item::ALL.into_iter().filter(|&item| item != Item::Address) {
            assert_eq!(keys(&set).iter().filter(|&&key| key == key_of(item)).count(), 1, "{item:?}");
        }
        assert!(!name(Item::Address, t).is_empty());
        choose(&mut set, BarKey::Preset, 1);
        assert_eq!(set.preset(), Some(Preset::Minimal));
        turn(&mut set, BarKey::Shows(Item::Share), true);
        let all = toolbar(&set, t);
        assert_eq!(super::super::prefs::control_text(&all.rows[0]), t.bar_own);
        choose(&mut set, BarKey::Preset, 2);
        assert_eq!(set.preset(), None, "one's own is no choice");
        for look in Look::ALL {
            let before = set.toolbar.looks;
            turn(&mut set, BarKey::Look(look), true);
            assert!(set.toolbar.looks != before, "{look:?}");
        }
        assert_eq!(set.toolbar.looks, Looks { centred: true, low: true, clear: true, cross: true });
        set.tab_layout = TabLayout::Separate;
        assert!(!keys(&set).iter().any(|key| matches!(key, Key::Bar(_))));
    }
}
