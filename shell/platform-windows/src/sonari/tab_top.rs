//! The tabs on top, as Comet and Chrome have them: a row of tabs at the window's very top with the
//! window's buttons at its end, and under it a flat toolbar whose address field takes all the room.
//! What the tabs do (gliding, being dragged, their cards) is the bar's of `tab_bar`.

use mako_ui::canvas::{Canvas, ClipRect};
use mako_ui::color::with_alpha;
use mako_ui::geom::RectF;
use mako_ui::text::FontFace;
use mako_ui::tokens::{ThemeTokens as Palette, Typography};
use shell_core::sonari::Tab;
use shell_core::sonari::extension_bar::fitting;
use shell_core::sonari::settings::{Assistant, TabLayout};

use super::glass::EDGE;
use super::layout::{Hit, ITEM_W, Layout, LayoutInput, SIDEBAR_W, snap};
use super::scene::{Scene, View, band_colours, mix};
use super::start_buttons::{Beside, StartButtons};
use super::tab_bar::{self, Ask, Look, Row, Widths, has_speaker};
use super::{SonariApp, win_buttons};
use crate::app_window::MakoAppWindow;

/// Sizes in DIPs. The row of tabs, and the toolbar under it.
pub(super) const TABS_H: f32 = 38.0;
const BAR_H: f32 = 40.0;
/// From the window's top to the tabs.
const TAB_TOP: f32 = 5.0;
const TAB_MOST: f32 = 240.0;
const TAB_LEAST: f32 = 36.0;
/// The tab in front keeps its name and its × for longer than the others.
const FRONT_LEAST: f32 = 110.0;
const PINNED: f32 = 42.0;
/// Kept free after the tabs, to move the window by.
const GRIP: f32 = 44.0;
const ROUND: f32 = 9.0;
const FIELD_H: f32 = 30.0;
const FIELD_LEAST: f32 = 180.0;
/// How much of the usual ink the signs of this toolbar have.
pub(super) const QUIET: f32 = 0.78;
const ASSISTANT_W: f32 = 112.0;
/// A window narrower than this has the Assistant's sign alone.
const ASSISTANT_FROM: f32 = 900.0;
/// How much of the window the page has while the Assistant is beside it.
const PAGE_SHARE: f32 = 0.66;

/// Where the tabs go in the row `strip`, from its start, each as wide as a tab is until there is no
/// room for that.
pub(super) fn place(ask: &Ask, strip: RectF, s: f32) -> Row {
    let top = (TAB_TOP * s).round();
    let (y, h) = (strip.y + top, strip.height - top);
    let there = |n: usize| ask.out != Some(n);
    let pinned = ask.pinned.min(ask.tabs);
    let mut tabs = Vec::with_capacity(ask.tabs);
    let mut x = strip.x;
    for n in 0..pinned {
        let wide = if there(n) { (PINNED * s).round() } else { 0.0 };
        tabs.push(RectF::new(x, y, wide, h));
        x += wide;
    }
    let start = x.min(strip.right());
    let room = strip.right() - start;
    let count = (pinned..ask.tabs).filter(|&n| there(n)).count();
    if count == 0 {
        tabs.extend((pinned..ask.tabs).map(|_| RectF::new(start, y, 0.0, h)));
        return Row { track: RectF::new(start, y, 0.0, h), tabs, ..Default::default() };
    }
    let front = (pinned..ask.tabs).contains(&ask.front) && there(ask.front);
    let widths = ask.keep.unwrap_or_else(|| {
        let each = (room / count as f32).min(TAB_MOST * s);
        if !front || each >= FRONT_LEAST * s || count == 1 {
            let each = each.max(TAB_LEAST * s);
            return Widths { front: each, other: each };
        }
        let front = FRONT_LEAST * s;
        Widths { front, other: ((room - front) / (count - 1) as f32).max(TAB_LEAST * s) }
    });
    let total = widths.other * (count - usize::from(front)) as f32 + if front { widths.front } else { 0.0 };
    let most = if total > room + 0.5 { total - room } else { 0.0 };
    let track = RectF::new(start, y, total.min(room).round(), h);
    let mut at = start - ask.scroll.clamp(0.0, most).round();
    for n in pinned..ask.tabs {
        let wide = match n {
            _ if !there(n) => 0.0,
            _ if front && n == ask.front => widths.front,
            _ => widths.other,
        };
        tabs.push(RectF::new(at.round(), y, (at + wide).round() - at.round(), h));
        at += wide;
    }
    if most > 0.0 && front {
        let r = &mut tabs[ask.front];
        r.x = r.x.clamp(track.x, (track.right() - r.width).max(track.x));
    }
    Row { track, tabs, widths, most }
}

impl Layout {
    pub(super) fn on_top(&self) -> bool {
        self.mode == TabLayout::Top && self.app.is_none()
    }

    /// The window with its tabs on top.
    pub(super) fn topped(input: &LayoutInput<'_>, beside: Beside) -> Self {
        // The bars that slide, the page and all that is not said here are as in the other layouts.
        let plain = LayoutInput {
            mode: TabLayout::Separate,
            tabs: 0,
            pinned: 0,
            active: 0,
            extensions: 0,
            drops: &[],
            slide: input.slide.map(|slide| super::transitions::Slide { strip: 0.0, ..slide }),
            ..input.clone()
        };
        let mut l = Self::arranged(&plain, beside, None);
        let s = l.scale;
        let px = |v: f32| (v * s).round();
        let w = l.width;
        let (tabs_h, all_h) = (px(TABS_H), px(TABS_H + BAR_H));
        l.mode = TabLayout::Top;
        l.close_right = true;
        l.lights = win_buttons::place(input.buttons, w, tabs_h - px(1.0), 18.0, s, false);
        let theirs = win_buttons::are_windows(&l.lights);
        let left = l.toolbar.x;

        // What is under the toolbar goes as much lower as it is taller.
        let down = all_h - l.toolbar.height;
        l.toolbar.height = all_h;
        if let Some(bar) = l.favorites_bar.as_mut() {
            bar.y += down;
        }
        for r in l.favorites.iter_mut().chain(l.favorites_more.as_mut()) {
            r.y += down;
        }
        l.favorites_clip += down;
        l.strip_clip = 0.0;
        if !input.full_screen {
            l.chrome.height += down;
            l.page.y += down;
            l.page.height = (l.page.height - down).max(0.0);
        }

        let item = px(ITEM_W);
        let top = tabs_h + ((all_h - tabs_h - item) * 0.5).round();
        let cell = |x: f32| snap(RectF::new(x, top, item, item));

        // The toolbar, from its end.
        let mut end = w - px(EDGE * 0.6);
        let mut take = |wide: f32| {
            end -= wide;
            snap(RectF::new(end, top, wide, item))
        };
        l.page_menu = take(item);
        l.assistant = input.assistant.then(|| {
            let wide = if w >= ASSISTANT_FROM * s { px(ASSISTANT_W) } else { item };
            take(wide)
        });
        l.downloads = input.downloads.then(|| take(item));
        l.share = take(item);
        l.favorites_button = input.favorites_button.then(|| take(item));
        l.actions_group = RectF::new(end, top, w - end, item);

        // And from its start.
        let side_w = px(SIDEBAR_W).min(w * 0.5);
        let start_x = px(EDGE * 0.6);
        let others = item * 3.0 + px(FIELD_LEAST);
        l.start = StartButtons::place(beside, RectF::new(start_x, top, end - others - start_x, item), side_w, l.start.open, s);
        l.sidebar_button = l.start.button;
        let from = l.start.right().max(left) + px(4.0);
        l.back = cell(from);
        l.forward = cell(from + item);
        l.nav_group = RectF::new(from, top, item * 2.0, item);
        l.reload = cell(from + item * 2.0);
        let mut from = l.reload.right();
        l.home = (input.home && end - from - item >= px(FIELD_LEAST)).then(|| {
            let at = cell(from);
            from += item;
            at
        });
        let from = from + px(6.0);
        let end = end - px(6.0);

        // The extensions, and the shield before them, after the field.
        let spare = end - from - px(FIELD_LEAST);
        let shield = input.privacy_button && spare >= item;
        let spare = if shield { spare - item } else { spare };
        let shown = fitting(input.extensions, item, spare, item).min(input.extensions);
        let more = shown < input.extensions;
        let held = usize::from(shield) + shown + usize::from(more);
        let lead_x = end - item * held as f32;
        l.lead = if held > 0 { snap(RectF::new(lead_x, top, item * held as f32, item)) } else { RectF::default() };
        l.privacy = shield.then(|| cell(lead_x));
        l.extensions = (0..shown).map(|n| cell(lead_x + item * (n + usize::from(shield)) as f32)).collect();
        l.extensions_more = more.then(|| cell(end - item));

        let field_h = px(FIELD_H);
        let field_end = if held > 0 { lead_x - px(6.0) } else { end };
        l.address = snap(RectF::new(from, tabs_h + ((all_h - tabs_h - field_h) * 0.5).round(), (field_end - from).max(0.0), field_h));
        let text_x = l.address.x + px(32.0);
        l.address_text = RectF::new(text_x, l.address.y, (l.field_end() - px(4.0) - text_x).max(4.0), field_h);

        // The row of tabs.
        let strip_x = if theirs { left } else { left.max(l.lights.group_rect.right()) } + px(4.0);
        let strip_end = if theirs { l.lights.group_rect.x } else { w };
        l.overview = RectF::new(strip_x, ((tabs_h - item) * 0.5).round() + px(1.0), item, item);
        let tabs_x = l.overview.right() + px(4.0);
        let strip = RectF::new(tabs_x, 0.0, (strip_end - px(GRIP) - item - tabs_x).max(0.0), tabs_h);
        l.tab_strip = Some(strip);
        l.pinned = input.pinned.min(input.tabs);
        l.front = input.active;
        let row = place(&Ask { tabs: input.tabs, pinned: input.pinned, front: input.active, ..Default::default() }, strip, s);
        (l.tabs, l.track) = (row.tabs, Some(row.track).filter(|t| t.width > 0.0));
        l.new_tab_follows();
        l
    }

    /// The "+" stands right after the last tab, wherever that is on its way.
    pub(super) fn new_tab_follows(&mut self) {
        let Some(strip) = self.tab_strip else {
            return;
        };
        let last = self.tabs.iter().filter(|r| r.width > 0.0).map(|r| r.right()).fold(strip.x, f32::max);
        let gap = (3.0 * self.scale).round();
        self.new_tab = RectF::new(last.min(strip.right()) + gap, self.overview.y, self.overview.width, self.overview.height);
    }

    /// Where what stands at the end of the address field ends: before Reload, when that is in it.
    pub(super) fn field_end(&self) -> f32 {
        if self.on_top() { self.address.right() - (8.0 * self.scale).round() } else { self.reload.x }
    }

    /// Where the field's first sign is: the page menu's button, or the lock alone.
    pub(super) fn first_sign(&self) -> RectF {
        if !self.on_top() {
            return self.page_menu;
        }
        let side = (20.0 * self.scale).round();
        RectF::new(self.address.x + (8.0 * self.scale).round(), (self.address.center_y() - side * 0.5).round(), side, side)
    }

    /// The button the page menu opens under, `reading` the page or not.
    pub(super) fn page_spot(&self, reading: bool) -> RectF {
        if reading && !self.on_top() { super::reader_ui::segment(self.address) } else { self.page_menu }
    }
}

/// The colour of the row of tabs over a toolbar of colour `bar`.
fn behind(bar: u32, dark: bool) -> u32 {
    // Hardly apart: the bar is one with the page, not a frame round it.
    if dark { mix(bar, 0xFF_000000, 0.17) } else { mix(bar, 0xFF_000000, 0.035) }
}

/// The address field: a quiet fill, clearer while it is typed in.
pub(super) fn draw_field(canvas: &mut Canvas<'_>, field: RectF, palette: &Palette, bar: u32, typing: bool, s: f32) {
    let radius = (field.height * 0.5).round();
    if !typing {
        return canvas.fill_rounded_rect(field, radius, field_fill(palette.dark));
    }
    let line = s.round().max(1.0);
    canvas.fill_rounded_rect(field, radius, mix(bar, palette.blue, 0.55));
    let inside = RectF::new(field.x + line, field.y + line, field.width - line * 2.0, field.height - line * 2.0);
    canvas.fill_rounded_rect(inside, radius - line, mix(bar, 0xFF_FFFFFF, if palette.dark { 0.04 } else { 0.7 }) | 0xFF00_0000);
}

fn field_fill(dark: bool) -> u32 {
    if dark { with_alpha(0xFF_FFFFFF, 0.06) } else { with_alpha(0xFF_000000, 0.04) }
}

/// The tab in front: round at its top, and flowing into the toolbar at its foot.
fn front_shape(canvas: &mut Canvas<'_>, rect: RectF, fill: u32, s: f32) {
    let r = (ROUND * s).round();
    let foot = rect.bottom();
    canvas.with_clip(ClipRect::from_rect_f(rect)).fill_rounded_rect(RectF::new(rect.x, rect.y, rect.width, rect.height + r), r, fill);
    for (x, cx) in [(rect.x - r, rect.x - r), (rect.right(), rect.right() + r)] {
        canvas.fill_sdf(RectF::new(x, foot - r, r, r), fill, |px, py| r - (px - cx).hypot(py - (foot - r)));
    }
}

/// The Assistant's sign: a star of four points.
fn spark(canvas: &mut Canvas<'_>, cx: f32, cy: f32, r: f32, ink: u32) {
    canvas.fill_sdf(RectF::new(cx - r - 1.0, cy - r - 1.0, r * 2.0 + 2.0, r * 2.0 + 2.0), ink, |x, y| {
        let (dx, dy) = ((x - cx).abs() / r, (y - cy).abs() / r);
        ((dx.sqrt() + dy.sqrt()).powi(2) - 1.0) * r * 0.5
    });
}

impl Scene {
    /// The row of tabs, over the toolbar's own colour.
    pub(super) fn draw_top_tabs(&mut self, canvas: &mut Canvas<'_>, layout: &Layout, view: &View<'_>, palette: &Palette, dark: bool) {
        let (Some(strip), s) = (layout.tab_strip, layout.scale) else {
            return;
        };
        let bar = band_colours(view, palette).0;
        let back = behind(bar, dark);
        let whole = RectF::new(layout.toolbar.x, 0.0, layout.width - layout.toolbar.x, strip.height);
        if !canvas.is_visible(whole) {
            return;
        }
        canvas.fill_rect(whole, back);
        let look = Look::of(back, dark, view.lights.state.focused);
        let tabs = view.tabs.all();
        let front = view.tabs.active_index();
        let held = view.drag.map(|(n, _)| n);
        let other = layout.cut.map(|cut| cut.other);
        let over = layout.tab_of(view.hovered).filter(|_| held.is_none());
        let line = s.round().max(1.0);
        let pill = |rect: RectF| {
            let (x, y) = ((2.0 * s).round(), (3.0 * s).round());
            RectF::new(rect.x + x, rect.y, rect.width - x * 2.0, rect.height - y - line)
        };
        let end = strip.right() + (ROUND * s).round();
        let mut row = canvas.with_clip(ClipRect::from_rect_f(RectF::new(strip.x - ROUND * s, 0.0, end - strip.x + ROUND * s, strip.height)));
        let plain = |n: usize| n != front && Some(n) != other && Some(n) != over && Some(n) != held;
        for (n, (tab, &rect)) in tabs.iter().zip(&layout.tabs).enumerate() {
            if n == front || Some(n) == held || rect.width <= 0.0 || !row.is_visible(rect) {
                continue;
            }
            if other == Some(n) {
                row.fill_rounded_rect(pill(rect), (ROUND * s).round(), mix(back, bar, 0.6));
            }
            if over == Some(n) {
                row.fill_rounded_rect(pill(rect), (ROUND * s).round(), with_alpha(palette.primary, 0.05));
            }
            if plain(n) && n + 1 < tabs.len() && plain(n + 1) {
                let h = (16.0 * s).round();
                row.fill_rect(RectF::new(rect.right(), (rect.center_y() - h * 0.5 - s).round(), line, h), with_alpha(palette.primary, 0.10));
            }
            self.top_tab(&mut row, layout, view, palette, &look, n, tab, rect);
        }
        for n in [Some(front), held.filter(|&h| h != front)].into_iter().flatten() {
            let (Some(tab), Some(&rect)) = (tabs.get(n), layout.tabs.get(n)) else {
                continue;
            };
            if rect.width <= 0.0 || held == Some(n) && view.drag_torn {
                continue;
            }
            let dx = view.drag.filter(|d| d.0 == n).map_or(0.0, |d| d.1).round();
            let rect = RectF::new(rect.x + dx, rect.y, rect.width, rect.height);
            front_shape(&mut row, rect, bar, s);
            self.top_tab(&mut row, layout, view, palette, &look, n, tab, rect);
        }
    }

    /// What is on tab `index`, at `rect`: its icon, its name from the start, and its ×.
    #[allow(clippy::too_many_arguments)]
    fn top_tab(&mut self, canvas: &mut Canvas<'_>, layout: &Layout, view: &View<'_>, palette: &Palette, look: &Look, index: usize, tab: &Tab, rect: RectF) {
        let s = layout.scale;
        let (icon, cy) = (16.0 * s, rect.center_y() - (1.0 * s).round());
        let mut within = canvas.with_clip(ClipRect::from_rect_f(rect));
        let narrow = rect.width < tab_bar::TITLE_LEAST * s;
        let alone = index < layout.pinned || narrow;
        let shows = view.show_icons || alone;
        let cx = if alone { rect.center_x() } else { rect.x + 12.0 * s + icon * 0.5 };
        if shows {
            let lost = look.dark && !tab.loading && view.icons.get(&tab.id).is_some_and(tab_bar::is_lost);
            if lost {
                self.bar_icon(&mut within, tab, view, palette, look, cx, cy, s);
            } else {
                self.tab_icon(&mut within, tab, view, palette, cx, cy, icon);
            }
        }
        if alone {
            return;
        }
        let x = if shows { cx + icon * 0.5 + 8.0 * s } else { rect.x + 12.0 * s };
        let sounds = has_speaker(tab, view.tabs.active_id(), layout.mode);
        let end = rect.right() - if sounds { 50.0 } else { 30.0 } * s;
        let label = tab_bar::name(tab, view.strings);
        let ink = if index == view.tabs.active_index() { with_alpha(look.ink | 0xFF00_0000, if look.focused { 0.95 } else { 0.6 }) } else { look.ink };
        let text = RectF::new(x, rect.y - (1.0 * s).round(), (end - x).max(4.0), rect.height);
        self.text.draw_text_in_rect(&mut within, &label, text, FontFace::Regular, (Typography::FOOTNOTE * s).round(), ink);
        self.bar_extras(&mut within, layout, view, look, index, tab, rect);
    }

    /// What only this toolbar has: the Assistant's button and the page's menu.
    pub(super) fn draw_top_buttons(&mut self, canvas: &mut Canvas<'_>, layout: &Layout, view: &View<'_>, palette: &Palette) {
        let s = layout.scale;
        let front = view.lights.state.focused;
        let menu = layout.page_menu;
        let motion = view.buttons.motion(Hit::PageMenu);
        super::glass::well(canvas, menu, motion.hover, motion.press, palette.dark, s);
        let ink = with_alpha(super::glass::ink(palette.dark, super::glass::Weight::Full, true, front), QUIET);
        for n in [-1.0, 0.0, 1.0] {
            canvas.fill_circle(menu.center_x(), menu.center_y() + 5.0 * n * s, 1.55 * s, ink);
        }
        let Some(rect) = layout.assistant else {
            return;
        };
        let motion = view.buttons.motion(Hit::Assistant);
        let inset = (3.0 * s).round();
        let plate = RectF::new(rect.x + inset, rect.y + inset, rect.width - inset * 2.0, rect.height - inset * 2.0);
        let lit = 0.12 * motion.hover.clamp(0.0, 1.0) + 0.09 * motion.press.clamp(0.0, 1.0);
        if lit > 0.002 {
            canvas.fill_rounded_rect(plate, (plate.height * 0.5).round(), with_alpha(palette.blue, lit));
        }
        let ink = if palette.dark { mix(palette.blue, 0xFF_FFFFFF, 0.35) } else { mix(palette.blue, 0xFF_000000, 0.25) };
        if rect.width <= rect.height * 1.5 {
            return spark(canvas, plate.center_x(), plate.center_y(), 8.0 * s, ink);
        }
        spark(canvas, plate.x + 17.0 * s, plate.center_y(), 7.0 * s, ink);
        let ink = with_alpha(palette.primary, QUIET);
        let text = RectF::new(plate.x + 27.0 * s, plate.y, plate.width - 34.0 * s, plate.height);
        self.text.draw_text_in_rect(canvas, view.strings.assistant, text, FontFace::Regular, (Typography::FOOTNOTE * s).round(), ink);
    }
}

impl SonariApp {
    /// The Assistant beside the page in front, or gone from there.
    pub(super) fn toggle_assistant(&mut self, window: &mut MakoAppWindow) {
        let assistant = self.settings().assistant;
        let (Some(url), Some(front)) = (assistant.url(), self.tabs.active_id()) else {
            return;
        };
        let is_it = |app: &Self, id: u64| app.tabs.get(id).is_some_and(|tab| assistant.is_at(&tab.url));
        if let Some(other) = self.beside_tab()
            && let Some(open) = [front, other].into_iter().find(|&id| is_it(self, id))
        {
            return self.close_tab(window, open);
        }
        // One left in a tab of its own is the one that comes.
        let known = self.tabs.all().iter().map(|tab| tab.id).find(|&id| id != front && is_it(self, id) && self.halves.partner(id).is_none());
        let id = known.unwrap_or_else(|| self.open_tab(window, url, false));
        if id != front {
            self.put_beside(window, id, front, true, front);
            self.halves.set_share(front, PAGE_SHARE);
            self.relayout();
        }
    }
}

/// Whether the toolbar has the Assistant's button.
pub(super) fn has_assistant(assistant: Assistant, private: bool) -> bool {
    assistant != Assistant::Off && !private
}

#[cfg(test)]
mod tests {
    use super::*;
    use shell_core::sonari::settings::WindowButtons;

    fn of(width: u32, scale: f32, tabs: usize, all: bool) -> Layout {
        Layout::compute(LayoutInput {
            width,
            height: 900,
            scale,
            mode: TabLayout::Top,
            tabs,
            pinned: 0,
            active: tabs.saturating_sub(1),
            favorites: None,
            sidebar: false,
            full_screen: false,
            close_right: false,
            downloads: all,
            slide: None,
            extensions: if all { 12 } else { 0 },
            home: all,
            favorites_button: true,
            privacy_button: all,
            assistant: true,
            buttons: WindowButtons::Windows,
            drops: &[],
        })
    }

    #[test]
    fn the_tabs_are_on_top_and_nothing_is_over_anything() {
        for (width, scale) in [(1251, 1.0), (1900, 1.5), (2600, 2.0), (760, 1.0)] {
            for tabs in [1, 4, 40] {
                for all in [false, true] {
                    let l = of(width, scale, tabs, all);
                    assert!(l.tabs.iter().all(|t| t.bottom() <= l.address.y), "over the toolbar");
                    assert!(l.new_tab.right() <= l.lights.group_rect.x, "{width} {tabs}");
                    let mut row: Vec<RectF> = vec![l.start.button, l.back, l.forward, l.reload];
                    row.extend(l.home);
                    row.push(l.address);
                    row.extend(l.privacy);
                    row.extend(l.extensions.iter().copied().chain(l.extensions_more));
                    row.extend(l.favorites_button);
                    row.push(l.share);
                    row.extend(l.downloads);
                    row.extend(l.assistant);
                    row.push(l.page_menu);
                    for pair in row.windows(2) {
                        assert!(pair[0].right() <= pair[1].x + 0.5, "{width} {all}: {pair:?}");
                    }
                    assert!(l.address.width >= 150.0 * scale, "{width} {all}: {:?}", l.address);
                    assert_eq!(l.page.y, l.chrome.bottom());
                    for (rect, hit) in [(l.reload, Hit::Reload), (l.page_menu, Hit::PageMenu), (l.new_tab, Hit::NewTab), (l.overview, Hit::Overview), (l.address, Hit::Address), (l.assistant.unwrap(), Hit::Assistant)] {
                        assert_eq!(l.hit_test(rect.center_x(), rect.center_y(), &[]), Some(hit), "{width} {tabs} {all}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_tab_is_as_wide_as_a_tab_until_there_is_no_room() {
        let l = of(1251, 1.0, 1, false);
        assert_eq!(l.tabs[0].width, TAB_MOST);
        assert_eq!(l.hit_test(l.tabs[0].center_x(), 1.0, &[]), Some(Hit::Tab(0)), "up to the screen's edge");
        let close = l.tab_close(0).unwrap();
        assert!(close.x > l.tabs[0].center_x());
        assert_eq!(l.hit_test(close.center_x(), close.center_y(), &[]), Some(Hit::TabClose(0)));
        assert!(l.is_drag_area(l.new_tab.right() + 20.0, 20.0));
        let many = of(1251, 1.0, 12, false);
        assert!(many.tabs[0].width < TAB_MOST && many.tabs[11].width >= FRONT_LEAST - 1.0);
    }
}
