//! The tabs on top, as Comet and Chrome have them: a row of tabs at the window's very top with the
//! window's buttons at its end, and under it a toolbar whose address field takes all the room,
//! with every control where they have it. It is all glass, over the page's colour or the sky's picture.
//! What the tabs do (gliding, being dragged, their cards) is the bar's of `tab_bar`.

use mako_ui::canvas::{Canvas, ClipRect};
use mako_ui::color::{mix_argb, with_alpha};
use mako_ui::geom::RectF;
use mako_ui::text::FontFace;
use mako_ui::tokens::{ThemeTokens as Palette, Typography};
use shell_core::sonari::Tab;
use shell_core::sonari::extension_bar::fitting;
use shell_core::sonari::settings::TabLayout;

use super::glass::{EDGE, GAP};
use super::layout::{Hit, ITEM_W, Layout, LayoutInput, SIDEBAR_W, snap};
use super::scene::{Scene, View, band_colours};
use super::start_buttons::{Beside, StartButtons};
use super::tab_bar::{self, Ask, Look, Row, Widths, has_speaker};
use super::win_buttons;

/// Sizes in DIPs. The row of tabs, and the toolbar under it.
pub(super) const TABS_H: f32 = 39.0;
const BAR_H: f32 = 46.0;
/// From the window's top to the tabs.
const TAB_TOP: f32 = 6.0;
const TAB_MOST: f32 = 240.0;
const TAB_LEAST: f32 = 36.0;
/// The tab in front keeps its name and its × for longer than the others.
const FRONT_LEAST: f32 = 110.0;
const PINNED: f32 = 42.0;
const ROUND: f32 = 10.0;
/// How much of the usual ink the signs up here have: Comet's are this quiet, and the page is not.
pub(super) const QUIET: f32 = 0.70;
/// Over how much of its end a name that is too long fades away.
const FADES: f32 = 26.0;
/// Kept free after the tabs, to move the window by.
const GRIP: f32 = 44.0;
const FIELD_LEAST: f32 = 180.0;

/// The most there is over a page, with the Favorites bar and some to spare, in pixels.
pub(super) fn most_over(s: f32) -> u32 {
    ((TABS_H + BAR_H + super::layout::FAVORITES_H + 4.0) * s).ceil() as u32
}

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
        let gap = px(GAP * 0.8);
        let mut end = w - px(EDGE);
        let mut take = |wide: f32| {
            end -= wide;
            snap(RectF::new(end, top, wide, item))
        };
        l.page_menu = take(item);
        l.downloads = input.downloads.then(|| take(item));
        l.share = take(item);
        l.favorites_button = input.favorites_button.then(|| take(item));
        l.actions_group = RectF::new(end, top, w - px(EDGE) - end, item);

        // And from its start.
        let side_w = px(SIDEBAR_W).min(w * 0.5);
        let start_x = px(EDGE);
        let others = item * 3.0 + gap * 3.0 + px(FIELD_LEAST);
        l.start = StartButtons::place(beside, RectF::new(start_x, top, end - others - start_x, item), side_w, l.start.open, s);
        l.sidebar_button = l.start.button;
        let from = l.start.right().max(left) + gap;
        l.back = cell(from);
        l.forward = cell(from + item);
        l.nav_group = RectF::new(from, top, item * 3.0, item);
        l.reload = cell(from + item * 2.0);
        let mut from = l.reload.right() + gap;
        l.home = (input.home && end - from - item - gap * 2.0 >= px(FIELD_LEAST)).then(|| {
            let at = cell(from);
            from += item + gap;
            at
        });
        let end = end - gap;

        // The extensions, and the shield before them, after the field.
        let spare = end - from - gap - px(FIELD_LEAST);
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

        let field_end = if held > 0 { lead_x - gap } else { end };
        l.address = snap(RectF::new(from, top, (field_end - from).max(0.0), item));
        let text_x = l.address.x + px(35.0);
        l.address_text = RectF::new(text_x, l.address.y, (l.field_end() - px(4.0) - text_x).max(4.0), item);

        // The row of tabs.
        let strip_x = if theirs { left } else { left.max(l.lights.group_rect.right()) } + px(4.0);
        let strip_end = if theirs { l.lights.group_rect.x } else { w };
        // All the tabs are at the end, before the window's buttons, where Comet has its list of them.
        let strip_end = strip_end - item - px(4.0);
        l.overview = RectF::new(strip_end, ((tabs_h - item) * 0.5).round() + px(1.0), item, item);
        let tabs_x = strip_x + px(4.0);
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
        RectF::new(self.address.x + (10.0 * self.scale).round(), (self.address.center_y() - side * 0.5).round(), side, side)
    }

    /// The button the page menu opens under, `reading` the page or not.
    pub(super) fn page_spot(&self, reading: bool) -> RectF {
        if reading && !self.on_top() { super::reader_ui::segment(self.address) } else { self.page_menu }
    }
}

impl Scene {
    /// The row of tabs, with nothing between them, as Comet's: the one in front alone is on glass.
    pub(super) fn draw_top_tabs(&mut self, canvas: &mut Canvas<'_>, layout: &Layout, view: &View<'_>, palette: &Palette, dark: bool) {
        let (Some(strip), s) = (layout.tab_strip, layout.scale) else {
            return;
        };
        if !canvas.is_visible(strip) {
            return;
        }
        let focused = view.lights.state.focused;
        let look = Look::of(band_colours(view, palette).0, dark, focused);
        let tabs = view.tabs.all();
        let front = view.tabs.active_index();
        let held = view.drag.map(|(n, _)| n);
        let other = layout.cut.map(|cut| cut.other);
        let over = layout.tab_of(view.hovered).filter(|_| held.is_none());
        // Seen through, all of them: what is behind may be a picture.
        let (white, black) = (|much: f32| with_alpha(0xFF_FFFFFF, much), |much: f32| with_alpha(0xFF_000000, much));
        let face = match (dark, focused) {
            (true, true) => white(0.17),
            (true, false) => white(0.08),
            (false, true) => black(0.085),
            (false, false) => black(0.045),
        };
        let inside = |rect: RectF| {
            let by = (2.0 * s).round();
            RectF::new(rect.x + by, rect.y + by, (rect.width - by * 2.0).max(1.0), rect.height - by * 2.0)
        };
        let fill = |canvas: &mut Canvas<'_>, rect: RectF, argb: u32| canvas.fill_rounded_rect(rect, (ROUND * s).min(rect.width * 0.5).round(), argb);
        let mut row = canvas.with_clip(ClipRect::from_rect_f(RectF::new(strip.x, 0.0, strip.width, strip.height)));
        for (n, (tab, &rect)) in tabs.iter().zip(&layout.tabs).enumerate() {
            if n == front || Some(n) == held || rect.width <= 0.0 || !row.is_visible(rect) {
                continue;
            }
            if other == Some(n) {
                fill(&mut row, inside(rect), with_alpha(face, 0.5));
            }
            if over == Some(n) {
                fill(&mut row, inside(rect), look.over_front);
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
            let shape = inside(rect);
            fill(&mut row, shape, face);
            let light = if dark { white(0.24) } else { black(0.07) };
            row.stroke_rounded_rect_specular(shape, (ROUND * s).min(shape.width * 0.5).round(), light, with_alpha(light, 0.5));
            self.top_tab(&mut row, layout, view, palette, &look, n, tab, rect);
        }
    }

    /// What is on tab `index`, at `rect`: its icon, its name from the start, and its ×.
    #[allow(clippy::too_many_arguments)]
    fn top_tab(&mut self, canvas: &mut Canvas<'_>, layout: &Layout, view: &View<'_>, palette: &Palette, look: &Look, index: usize, tab: &Tab, rect: RectF) {
        let s = layout.scale;
        let (icon, cy) = (16.0 * s, rect.center_y());
        let mut within = canvas.with_clip(ClipRect::from_rect_f(rect));
        let narrow = rect.width < tab_bar::TITLE_LEAST * s;
        let alone = index < layout.pinned || narrow;
        let shows = view.show_icons || alone;
        let cx = if alone { rect.center_x() } else { rect.x + 14.0 * s + icon * 0.5 };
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
        let x = if shows { cx + icon * 0.5 + 8.0 * s } else { rect.x + 15.0 * s };
        let sounds = has_speaker(tab, view.tabs.active_id(), layout.mode);
        // The × is there under the pointer only: until then the name has its room.
        let cross = view.bar.crosses.get(&tab.id).copied().unwrap_or(0.0).clamp(0.0, 1.0);
        let end = rect.right() - if sounds { 50.0 } else { 12.0 + 18.0 * cross } * s;
        let label = tab_bar::name(tab, view.strings);
        let ink = if index == view.tabs.active_index() { with_alpha(look.ink | 0xFF00_0000, if look.focused { 0.95 } else { 0.6 }) } else { with_alpha(look.ink, 0.80) };
        let text = RectF::new(x, rect.y, (end - x).max(4.0), rect.height);
        self.fading_name(&mut within, &label, text, (Typography::FOOTNOTE * s).round(), ink, s);
        self.bar_extras(&mut within, layout, view, look, index, tab, rect);
    }

    /// `name` from the start of `room`, fading away at its end when there is more of it than room.
    fn fading_name(&mut self, canvas: &mut Canvas<'_>, name: &str, room: RectF, size: f32, ink: u32, s: f32) {
        let wide = self.text.measure_width(name, FontFace::Regular, size);
        if wide <= room.width {
            return self.text.draw_text_in_rect(canvas, name, room, FontFace::Regular, size, ink);
        }
        let mut within = canvas.with_clip(ClipRect::from_rect_f(room));
        let clip = within.clip.intersect(ClipRect::from_size(within.width, within.height));
        let from = (room.right() - FADES * s).max(room.x);
        let x0 = (from.floor() as i32).max(clip.x0);
        if clip.y0 >= clip.y1 || clip.x0 >= clip.x1 {
            return;
        }
        // What is behind its end, to be seen through it more and more.
        let columns = x0.min(clip.x1) as usize..clip.x1 as usize;
        let across = within.width;
        let row = |y: i32| y as usize * across + columns.start..y as usize * across + columns.end;
        let before: Vec<u32> = (clip.y0..clip.y1).flat_map(|y| within.pixels[row(y)].to_vec()).collect();
        // Room for all of it, so that it is cut by the clip and not by an ellipsis.
        self.text.draw_text_in_rect(&mut within, name, RectF::new(room.x, room.y, wide + 8.0, room.height), FontFace::Regular, size, ink);
        if columns.is_empty() {
            return;
        }
        for (y, was) in (clip.y0..clip.y1).zip(before.chunks_exact(columns.len())) {
            for ((x, now), &was) in columns.clone().zip(&mut within.pixels[row(y)]).zip(was) {
                *now = mix_argb(*now, was, (x as f32 + 0.5 - from) / (room.right() - from).max(1.0));
            }
        }
    }

    /// What only this toolbar has: the page's menu.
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

    }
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
                    assert!(l.new_tab.right() <= l.overview.x && l.overview.right() <= l.lights.group_rect.x, "{width} {tabs}");
                    let mut row: Vec<RectF> = vec![l.start.button, l.back, l.forward, l.reload];
                    row.extend(l.home);
                    row.push(l.address);
                    row.extend(l.privacy);
                    row.extend(l.extensions.iter().copied().chain(l.extensions_more));
                    row.extend(l.favorites_button);
                    row.push(l.share);
                    row.extend(l.downloads);
                    row.push(l.page_menu);
                    for pair in row.windows(2) {
                        assert!(pair[0].right() <= pair[1].x + 0.5, "{width} {all}: {pair:?}");
                    }
                    assert!(l.address.width >= 150.0 * scale, "{width} {all}: {:?}", l.address);
                    assert_eq!(l.page.y, l.chrome.bottom());
                    for (rect, hit) in [(l.reload, Hit::Reload), (l.page_menu, Hit::PageMenu), (l.new_tab, Hit::NewTab), (l.overview, Hit::Overview), (l.address, Hit::Address)] {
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
