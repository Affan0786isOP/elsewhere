//! The buttons of the toolbar with the tabs on top are put in another order by dragging them. The
//! button goes from place to place under the pointer, and the others make room as it does.
//! The sidebar's stays the first and the page's menu the last. Extensions have their own row among
//! themselves (`extension_buttons.rs`).

use mako_ui::geom::RectF;
use shell_core::sonari::toolbar::{Item, Toolbar};

use super::SonariApp;
use super::layout::{Hit, Layout};
use super::toolbar_menu::item_of;
use crate::app_window::MakoAppWindow;

/// How far one is dragged before it moves: more than a hand shakes at a click.
const SLACK: f32 = 8.0;

/// A button held.
#[derive(Clone, Debug)]
pub(super) struct Piece {
    item: Item,
    hit: Hit,
    from: (f32, f32),
    moved: bool,
    /// As it was, to go back to.
    was: Toolbar,
}

impl Layout {
    /// What is in the row and where, but for the sidebar's button and the page's menu.
    fn row_of_items(&self) -> Vec<(Item, RectF)> {
        let extensions = match (self.extensions.first(), self.extensions_more.as_ref().or(self.extensions.last())) {
            (Some(first), Some(last)) => Some(RectF::new(first.x, first.y, last.right() - first.x, first.height)),
            (None, Some(more)) => Some(*more),
            _ => None,
        };
        let all = [
            (Item::Back, Some(self.back)),
            (Item::Forward, Some(self.forward)),
            (Item::Reload, Some(self.reload)),
            (Item::Home, self.home),
            (Item::Address, Some(self.address)),
            (Item::Privacy, self.privacy),
            (Item::Extensions, extensions),
            (Item::Favorites, self.favorites_button),
            (Item::Share, Some(self.share)),
            (Item::Downloads, self.downloads),
        ];
        let mut row: Vec<_> = all.into_iter().filter_map(|(item, rect)| Some((item, rect.filter(|r| r.width > 0.0)?))).collect();
        row.sort_by(|a, b| a.1.x.total_cmp(&b.1.x));
        row
    }

    /// What `item` comes after with the pointer at `x`: the last of the others it is past the middle
    /// of.
    fn before(&self, item: Item, x: f32) -> Option<Item> {
        self.row_of_items().into_iter().rfind(|(other, rect)| *other != item && rect.center_x() < x).map(|(other, _)| other)
    }
}

impl SonariApp {
    /// The button at `hit` went down. Whether it is one that can be moved.
    pub(super) fn hold_piece(&mut self, hit: Hit, x: f32, y: f32) -> bool {
        self.piece = None;
        let item = item_of(hit).filter(|item| self.layout.on_top() && !matches!(item, Item::Sidebar | Item::Tabs));
        let Some(item) = item else {
            return false;
        };
        self.piece = Some(Piece { item, hit, from: (x, y), moved: false, was: self.settings().toolbar.clone() });
        true
    }

    /// The pointer moved. True while a button goes with it.
    pub(super) fn drag_piece(&mut self, x: f32, y: f32) -> bool {
        let slack = SLACK * self.scale;
        let Some(piece) = self.piece.as_mut() else {
            return false;
        };
        if !piece.moved {
            // Down is no way for it to go.
            if (x - piece.from.0).abs() <= slack {
                return (y - piece.from.1).abs() <= slack;
            }
            piece.moved = true;
        }
        let (item, hit) = (piece.item, piece.hit);
        self.pressed = None;
        self.hovered = None;
        self.buttons.set_hovered(None);
        self.buttons.set_pressed(Some(hit));
        let before = self.layout.before(item, x);
        let mut toolbar = self.prefs.settings.toolbar.clone();
        toolbar.place(item, before);
        if toolbar.order() != self.prefs.settings.toolbar.order() {
            self.prefs.settings.toolbar = toolbar;
            self.animate_next = true;
            self.relayout();
        }
        self.mark_chrome();
        true
    }

    /// The button came up. True when one was moved: it stays there, in every window.
    pub(super) fn let_go_piece(&mut self, window: &mut MakoAppWindow) -> bool {
        let Some(piece) = self.piece.take().filter(|piece| piece.moved) else {
            return false;
        };
        self.buttons.set_pressed(None);
        self.mark_chrome();
        if self.prefs.settings.toolbar != piece.was {
            self.settings_changed(window);
        }
        true
    }

    /// Escape, or the mouse taken away: all are where they were. False when none was moved.
    pub(super) fn drop_piece(&mut self) -> bool {
        let Some(piece) = self.piece.take().filter(|piece| piece.moved) else {
            return false;
        };
        self.buttons.set_pressed(None);
        self.prefs.settings.toolbar = piece.was;
        self.animate_next = true;
        self.relayout();
        self.mark_chrome();
        true
    }
}

#[cfg(test)]
mod tests {
    use shell_core::sonari::settings::{TabLayout, WindowButtons};
    use shell_core::sonari::toolbar::Looks;

    use super::super::layout::LayoutInput;
    use super::*;

    fn of(toolbar: &Toolbar, looks: Looks) -> Layout {
        Layout::compute(LayoutInput {
            width: 1400,
            height: 900,
            scale: 1.0,
            mode: TabLayout::Top,
            tabs: 2,
            pinned: 0,
            active: 0,
            favorites: None,
            sidebar: false,
            full_screen: false,
            close_right: false,
            downloads: true,
            slide: None,
            extensions: 3,
            home: true,
            favorites_button: true,
            privacy_button: true,
            items: toolbar.order(),
            looks,
            buttons: WindowButtons::Windows,
            drops: &[],
        })
    }

    #[test]
    fn a_button_stays_where_the_pointer_brings_it_and_reaches_both_ends() {
        for looks in [Looks::default(), Looks { centred: true, low: true, ..Looks::default() }] {
            let start = Toolbar::default();
            let items: Vec<Item> = of(&start, looks).row_of_items().into_iter().map(|(item, _)| item).collect();
            for &item in items.iter().filter(|&&item| !matches!(item, Item::Address | Item::Extensions)) {
                let mut toolbar = start.clone();
                let there = (60..1400).step_by(3).chain((60..1400).rev().step_by(3));
                for x in there {
                    let x = x as f32;
                    toolbar.place(item, of(&toolbar, looks).before(item, x));
                    let once = toolbar.order();
                    toolbar.place(item, of(&toolbar, looks).before(item, x));
                    assert_eq!(toolbar.order(), once, "{item:?} at {x} goes to and fro");
                    if x > 1395.0 {
                        assert_eq!(of(&toolbar, looks).row_of_items().last().unwrap().0, item);
                    }
                }
                assert_eq!(of(&toolbar, looks).row_of_items()[0].0, item);
            }
        }
    }
}
