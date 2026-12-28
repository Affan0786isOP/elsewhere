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
use shell_core::sonari::settings::TabLayout;
use shell_core::sonari::toolbar::{Item, Looks};

use super::glass::{EDGE, GAP};
use super::layout::{FIELD_MOST_W, Hit, ITEM_W, Layout, LayoutInput, SIDEBAR_W, snap};
use super::scene::{Scene, View, band_colours};
use super::start_buttons::{Beside, StartButtons};
use super::tab_bar::{self, Ask, Look, Row, Widths, has_speaker};
use super::win_buttons;

/// Sizes in DIPs. The row of tabs, and the toolbar under it.
const TABS_H: f32 = 39.0;
const BAR_H: f32 = 46.0;
/// The same, lower.
const LOW_TABS_H: f32 = 34.0;
const LOW_BAR_H: f32 = 40.0;
/// From the window's top to the tabs.
const TAB_TOP: f32 = 6.0;
const TAB_MOST: f32 = 240.0;
const TAB_LEAST: f32 = 36.0;
/// The tab in front keeps its name and its × for longer than the others.
const FRONT_LEAST: f32 = 110.0;
const PINNED: f32 = 42.0;
const ROUND: f32 = 10.0;
/// How much of the usual ink the signs up here have: Comet's are this quiet, and the page is not.
const QUIET: f32 = 0.70;
/// Over how much of its end a name that is too long fades away.
const FADES: f32 = 26.0;
/// Kept free after the tabs, to move the window by.
const GRIP: f32 = 44.0;
const FIELD_LEAST: f32 = 180.0;

/// How high the row of tabs and the toolbar are, in DIPs.
const fn heights(looks: Looks) -> (f32, f32) {
    if looks.low { (LOW_TABS_H, LOW_BAR_H) } else { (TABS_H, BAR_H) }
}

/// The most there is over a page, with the Favorites bar and some to spare, in pixels.
pub(super) fn most_over(looks: Looks, s: f32) -> u32 {
    let (tabs, bar) = heights(looks);
    ((tabs + bar + super::layout::FAVORITES_H + 4.0) * s).ceil() as u32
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

/// Where the "+" and the list of the tabs start, from the window's top.
fn plus_top(looks: Looks, s: f32) -> f32 {
    let px = |v: f32| (v * s).round();
    (((px(heights(looks).0) - px(ITEM_W)) * 0.5).round() + px(1.0)).max(0.0)
}

/// Something in the toolbar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Piece {
    Button(Item),
    /// The extensions, however many of them fit, and the "»" with the others.
    Extensions,
    Field,
    /// The page's menu, always there and the last.
    Menu,
}

/// What stands together: buttons of one kind beside each other share a capsule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Ways,
    Home,
    Lead,
    Field,
    Page,
}

impl Piece {
    const fn kind(self) -> Kind {
        match self {
            Self::Button(Item::Back | Item::Forward | Item::Reload) => Kind::Ways,
            Self::Button(Item::Home) => Kind::Home,
            Self::Button(Item::Privacy) | Self::Extensions => Kind::Lead,
            Self::Field => Kind::Field,
            Self::Button(_) | Self::Menu => Kind::Page,
        }
    }
}

/// What goes in the toolbar after the sidebar's button, in its order.
struct Pieces {
    row: Vec<Piece>,
    /// How many extensions there are.
    extensions: usize,
}

impl Pieces {
    fn of(input: &LayoutInput<'_>) -> Self {
        let there = |&item: &Item| match item {
            Item::Sidebar | Item::Tabs => false,
            Item::Home => input.home,
            Item::Privacy => input.privacy_button,
            Item::Extensions => input.extensions > 0,
            Item::Favorites => input.favorites_button,
            Item::Downloads => input.downloads,
            _ => true,
        };
        let piece = |item: Item| match item {
            Item::Address => Piece::Field,
            Item::Extensions => Piece::Extensions,
            _ => Piece::Button(item),
        };
        let row = input.items.iter().copied().filter(there).map(piece).chain([Piece::Menu]).collect();
        Self { row, extensions: input.extensions }
    }

    /// How many buttons `piece` is, with `count` extensions having one.
    fn cells(&self, piece: Piece, count: usize) -> usize {
        match piece {
            Piece::Extensions => count + usize::from(count < self.extensions),
            Piece::Field => 0,
            Piece::Button(_) | Piece::Menu => 1,
        }
    }

    /// How wide they are with a field `field` wide, each capsule with a `gap` before it.
    fn wide(&self, count: usize, item: f32, gap: f32, field: f32) -> f32 {
        let capsules = self.row.chunk_by(|a, b| a.kind() == b.kind()).count();
        let cells: usize = self.row.iter().map(|&piece| self.cells(piece, count)).sum();
        capsules as f32 * gap + cells as f32 * item + field
    }

    /// How many extensions have a button in `room`. What there is no room for goes, what is missed
    /// least first; Back, Reload and the menu stay, and what is downloading.
    fn fit(&mut self, room: f32, item: f32, gap: f32, field: f32) -> usize {
        let fits = |row: &Self, count: usize| row.wide(count, item, gap, field) <= room;
        if fits(self, self.extensions) {
            return self.extensions;
        }
        for goes in [Item::Home, Item::Privacy, Item::Share, Item::Favorites, Item::Forward] {
            self.row.retain(|&piece| piece != Piece::Button(goes));
            if let Some(count) = (0..=self.extensions).rev().find(|&count| fits(self, count)) {
                return count;
            }
        }
        0
    }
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
        let (tabs_h, bar_h) = heights(input.looks);
        let (tabs_h, all_h) = (px(tabs_h), px(tabs_h + bar_h));
        l.mode = TabLayout::Top;
        l.looks = input.looks;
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
        let (gap, edge) = (px(GAP * 0.8), px(EDGE));
        let has = |item: Item| input.items.contains(&item);

        // The sidebar's button and what is beside it, which leave the others their room. Hidden, they
        // are there for as long as they say whose the window is, and on the open sidebar.
        let mut pieces = Pieces::of(input);
        let gives = [Item::Home, Item::Privacy].map(Piece::Button);
        let fixed = Pieces { row: pieces.row.iter().copied().filter(|piece| !gives.contains(piece)).collect(), ..pieces };
        let open = l.start.open;
        let shown = has(Item::Sidebar) || beside != Beside::Arrow || open >= 1.0;
        l.start = if shown {
            let room = w - edge * 2.0 - fixed.wide(0, item, gap, px(FIELD_LEAST));
            StartButtons::place(beside, RectF::new(edge, top, room, item), px(SIDEBAR_W).min(w * 0.5), open, s)
        } else {
            StartButtons { open, ..Default::default() }
        };
        l.sidebar_button = l.start.button;
        let from = if shown { l.start.right().max(left) } else { (edge - gap).max(left) };

        // The others: from the start up to the field, and from the end back to it.
        let count = pieces.fit(w - edge - from, item, gap, px(FIELD_LEAST));
        l.place_pieces(&pieces, count, from, w - edge, top, item, gap);
        let text_x = l.address.x + px(35.0);
        l.address_text = RectF::new(text_x, l.address.y, (l.field_end() - px(4.0) - text_x).max(4.0), item);

        // The row of tabs.
        let strip_x = if theirs { left } else { left.max(l.lights.group_rect.right()) } + px(4.0);
        let strip_end = if theirs { l.lights.group_rect.x } else { w };
        let tabs_x = strip_x + px(4.0);
        // All the tabs are at the end, before the window's buttons, where Comet has its list of them,
        // while that leaves the tab in front its name.
        let after = item + px(4.0);
        let listed = has(Item::Tabs) && strip_end - after - px(GRIP) - item - tabs_x >= px(FRONT_LEAST);
        let strip_end = if listed { strip_end - after } else { strip_end };
        l.overview = if listed { RectF::new(strip_end, plus_top(l.looks, s), item, item) } else { RectF::default() };
        let strip = RectF::new(tabs_x, 0.0, (strip_end - px(GRIP) - item - tabs_x).max(0.0), tabs_h);
        l.tab_strip = Some(strip);
        l.pinned = input.pinned.min(input.tabs);
        l.front = input.active;
        let row = place(&Ask { tabs: input.tabs, pinned: input.pinned, front: input.active, ..Default::default() }, strip, s);
        (l.tabs, l.track) = (row.tabs, Some(row.track).filter(|t| t.width > 0.0));
        l.new_tab_follows();
        l
    }

    /// Puts the pieces of `row` between `from` and `end`, the field taking all that is left.
    #[allow(clippy::too_many_arguments)]
    fn place_pieces(&mut self, row: &Pieces, count: usize, from: f32, end: f32, top: f32, item: f32, gap: f32) {
        // None is where the other layouts have it.
        let none = RectF::default();
        (self.back, self.forward, self.reload, self.share, self.nav_group, self.lead) = (none, none, none, none, none, none);
        (self.home, self.privacy, self.favorites_button, self.downloads, self.extensions_more) = (None, None, None, None, None);
        self.extensions.clear();
        let runs: Vec<&[Piece]> = row.row.chunk_by(|a, b| a.kind() == b.kind()).collect();
        let wide = |run: &[Piece]| item * run.iter().map(|&piece| row.cells(piece, count)).sum::<usize>() as f32;
        let field = runs.iter().position(|run| run[0] == Piece::Field).unwrap_or(0);
        let mut places = vec![0.0; runs.len()];
        let mut start = from + gap;
        for (n, run) in runs.iter().enumerate().take(field) {
            places[n] = start;
            start += wide(run) + gap;
        }
        let mut stop = end;
        for (n, run) in runs.iter().enumerate().skip(field + 1).rev() {
            stop -= wide(run);
            places[n] = stop;
            stop -= gap;
        }
        let room = (stop - start).max(0.0);
        // In the middle of the window, or as near to it as what is beside it lets it be.
        let wide_field = if self.looks.centred { room.min((FIELD_MOST_W * self.scale).round()) } else { room };
        let field_x = ((self.width - wide_field) * 0.5).max(start).min(stop.max(start) - wide_field);
        self.address = snap(RectF::new(field_x, top, wide_field, item));
        for (run, &x) in runs.iter().zip(&places).filter(|(run, _)| run[0] != Piece::Field) {
            let capsule = snap(RectF::new(x, top, wide(run), item));
            self.capsules.push(capsule);
            let mut next = x;
            let mut cell = || {
                next += item;
                snap(RectF::new(next - item, top, item, item))
            };
            for &piece in *run {
                match piece {
                    Piece::Extensions => {
                        self.lead = capsule;
                        self.extensions = (0..count).map(|_| cell()).collect();
                        self.extensions_more = (count < row.extensions).then(&mut cell);
                    }
                    Piece::Menu => (self.page_menu, self.actions_group) = (cell(), capsule),
                    Piece::Button(Item::Back) => (self.back, self.nav_group) = (cell(), capsule),
                    Piece::Button(Item::Forward) => self.forward = cell(),
                    Piece::Button(Item::Reload) => self.reload = cell(),
                    Piece::Button(Item::Home) => self.home = Some(cell()),
                    Piece::Button(Item::Privacy) => self.privacy = Some(cell()),
                    Piece::Button(Item::Favorites) => self.favorites_button = Some(cell()),
                    Piece::Button(Item::Share) => self.share = cell(),
                    Piece::Button(Item::Downloads) => self.downloads = Some(cell()),
                    // Not among these.
                    Piece::Field | Piece::Button(Item::Sidebar | Item::Address | Item::Extensions | Item::Tabs) => {}
                }
            }
        }
    }

    /// How much of their ink the signs of the toolbar have.
    pub(super) const fn quiet(&self) -> f32 {
        if self.looks.clear { 1.0 } else { QUIET }
    }

    /// How much of the × of tab `index` there is.
    pub(super) fn cross_of(&self, view: &View<'_>, index: usize, id: u64) -> f32 {
        if self.looks.cross && index == self.front { 1.0 } else { view.bar.crosses.get(&id).copied().unwrap_or(0.0).clamp(0.0, 1.0) }
    }

    /// What is on this toolbar.
    pub(super) fn has_button(&self, item: Item) -> bool {
        match item {
            Item::Sidebar => self.sidebar_button.width > 0.0,
            Item::Back => self.back.width > 0.0,
            Item::Forward => self.forward.width > 0.0,
            Item::Reload => self.reload.width > 0.0,
            Item::Home => self.home.is_some(),
            Item::Address => true,
            Item::Privacy => self.privacy.is_some(),
            Item::Extensions => !self.extensions.is_empty() || self.extensions_more.is_some(),
            Item::Favorites => self.favorites_button.is_some(),
            Item::Share => self.share.width > 0.0,
            Item::Downloads => self.downloads.is_some(),
            Item::Tabs => self.overview.width > 0.0,
        }
    }

    /// The "+" stands right after the last tab, wherever that is on its way.
    pub(super) fn new_tab_follows(&mut self) {
        let Some(strip) = self.tab_strip else {
            return;
        };
        let last = self.tabs.iter().filter(|r| r.width > 0.0).map(|r| r.right()).fold(strip.x, f32::max);
        let gap = (3.0 * self.scale).round();
        let side = (ITEM_W * self.scale).round();
        self.new_tab = RectF::new(last.min(strip.right()) + gap, plus_top(self.looks, self.scale), side, side);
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
        // The × is there under the pointer only, unless it is asked for: until then the name has its room.
        let cross = layout.cross_of(view, index, tab.id);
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
        let ink = with_alpha(super::glass::ink(palette.dark, super::glass::Weight::Full, true, front), layout.quiet());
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
            items: Item::ALL.into(),
            looks: Default::default(),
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

    /// Every rectangle of the toolbar and round it, as x, y, width and height.
    fn told(l: &Layout) -> String {
        let mut all = vec![("start", l.start.button), ("back", l.back), ("forward", l.forward), ("reload", l.reload), ("nav", l.nav_group)];
        all.extend(l.home.map(|r| ("home", r)));
        all.extend([("address", l.address), ("text", l.address_text), ("lead", l.lead)]);
        all.extend(l.privacy.map(|r| ("privacy", r)));
        all.extend(l.extensions.iter().map(|&r| ("ext", r)));
        all.extend(l.extensions_more.map(|r| ("more", r)));
        all.extend(l.favorites_button.map(|r| ("favorites", r)));
        all.push(("share", l.share));
        all.extend(l.downloads.map(|r| ("downloads", r)));
        all.extend([("menu", l.page_menu), ("actions", l.actions_group), ("overview", l.overview), ("plus", l.new_tab), ("tab", l.tabs[0]), ("chrome", l.chrome), ("page", l.page)]);
        all.iter().map(|(name, r)| format!("{name} {} {} {} {}", r.x, r.y, r.width, r.height)).collect::<Vec<_>>().join("; ")
    }

    #[test]
    fn the_usual_toolbar_is_where_it_always_was() {
        let was = [
            ((1251, 1.0, false), "start 10 44 67 36; back 84 44 36 36; forward 120 44 36 36; reload 156 44 36 36; nav 84 44 108 36; address 199 44 927 36; text 234 44 880 36; lead 0 0 0 0; favorites 1133 44 36 36; share 1169 44 36 36; menu 1205 44 36 36; actions 1133 44 108 36; overview 1073 3 36 36; plus 731 3 36 36; tab 8 6 240 33; chrome 0 0 1251 85; page 0 85 1251 815"),
            ((1251, 1.0, true), "start 10 44 67 36; back 84 44 36 36; forward 120 44 36 36; reload 156 44 36 36; nav 84 44 108 36; home 199 44 36 36; address 242 44 373 36; text 277 44 326 36; lead 622 44 468 36; privacy 622 44 36 36; ext 658 44 36 36; ext 694 44 36 36; ext 730 44 36 36; ext 766 44 36 36; ext 802 44 36 36; ext 838 44 36 36; ext 874 44 36 36; ext 910 44 36 36; ext 946 44 36 36; ext 982 44 36 36; ext 1018 44 36 36; ext 1054 44 36 36; favorites 1097 44 36 36; share 1133 44 36 36; downloads 1169 44 36 36; menu 1205 44 36 36; actions 1097 44 144 36; overview 1073 3 36 36; plus 731 3 36 36; tab 8 6 240 33; chrome 0 0 1251 85; page 0 85 1251 815"),
            ((1900, 1.5, true), "start 15 67 101 54; back 127 67 54 54; forward 181 67 54 54; reload 235 67 54 54; nav 127 67 162 54; home 300 67 54 54; address 365 67 580 54; text 418 67 509 54; lead 956 67 702 54; privacy 956 67 54 54; ext 1010 67 54 54; ext 1064 67 54 54; ext 1118 67 54 54; ext 1172 67 54 54; ext 1226 67 54 54; ext 1280 67 54 54; ext 1334 67 54 54; ext 1388 67 54 54; ext 1442 67 54 54; ext 1496 67 54 54; ext 1550 67 54 54; ext 1604 67 54 54; favorites 1669 67 54 54; share 1723 67 54 54; downloads 1777 67 54 54; menu 1831 67 54 54; actions 1669 67 216 54; overview 1633 5 54 54; plus 1097 5 54 54; tab 12 9 360 50; chrome 0 0 1900 128; page 0 128 1900 772"),
            ((2600, 2.0, false), "start 20 88 134 72; back 168 88 72 72; forward 240 88 72 72; reload 312 88 72 72; nav 168 88 216 72; address 398 88 1952 72; text 468 88 1858 72; lead 0 0 0 0; favorites 2364 88 72 72; share 2436 88 72 72; menu 2508 88 72 72; actions 2364 88 216 72; overview 2244 5 72 72; plus 1462 5 72 72; tab 16 12 480 66; chrome 0 0 2600 170; page 0 170 2600 730"),
        ];
        for ((width, scale, all), was) in was {
            assert_eq!(told(&of(width, scale, 3, all)), was, "{width} {scale} {all}");
        }
    }

    const EVERY: [Item; 12] = Item::ALL;

    /// The toolbar with only `items`, and what goes with them.
    fn only(width: u32, scale: f32, extensions: usize, items: &[Item], beside: Beside, sidebar: bool, looks: Looks) -> Layout {
        let has = |item| items.contains(&item);
        let input = LayoutInput {
            width: (width as f32 * scale) as u32,
            height: 900,
            scale,
            mode: TabLayout::Top,
            tabs: 3,
            pinned: 0,
            active: 2,
            favorites: None,
            sidebar,
            full_screen: false,
            close_right: false,
            downloads: has(Item::Downloads),
            slide: None,
            extensions,
            home: has(Item::Home),
            favorites_button: has(Item::Favorites),
            privacy_button: has(Item::Privacy),
            items: items.into(),
            looks,
            buttons: WindowButtons::Windows,
            drops: &[],
        };
        Layout::compute_with(input, beside)
    }

    /// The buttons of a layout with what each of them is.
    fn buttons(l: &Layout) -> Vec<(RectF, Hit)> {
        let some = |r: RectF| Some(r).filter(|r| r.width > 0.0);
        let mut all = vec![(some(l.start.icon), Hit::Sidebar), (some(l.back), Hit::Back), (some(l.forward), Hit::Forward), (some(l.reload), Hit::Reload)];
        all.extend([(l.home, Hit::Home), (l.privacy, Hit::Privacy), (l.extensions_more, Hit::MoreExtensions), (l.favorites_button, Hit::Favorites)]);
        all.extend(l.extensions.iter().enumerate().map(|(n, &r)| (Some(r), Hit::Extension(n))));
        all.extend([(some(l.share), Hit::Share), (l.downloads, Hit::Downloads), (some(l.page_menu), Hit::PageMenu), (some(l.address), Hit::Address)]);
        all.into_iter().filter_map(|(r, hit)| r.map(|r| (r, hit))).collect()
    }

    #[test]
    fn whatever_is_hidden_the_rest_is_in_order_and_apart() {
        let without = |gone: Item| EVERY.into_iter().filter(|&item| item != gone).collect::<Vec<_>>();
        let mut sets: Vec<Vec<Item>> = EVERY.into_iter().filter(|&item| item != Item::Address).map(without).collect();
        sets.push(EVERY.into());
        sets.push(vec![Item::Back, Item::Forward, Item::Reload, Item::Address, Item::Extensions]);
        sets.push(vec![Item::Address]);
        // Ordered as somebody may: the field first, and what usually is together apart.
        sets.push(vec![Item::Sidebar, Item::Address, Item::Back, Item::Share, Item::Forward, Item::Extensions, Item::Home, Item::Privacy, Item::Reload, Item::Downloads, Item::Favorites, Item::Tabs]);
        sets.push(vec![Item::Sidebar, Item::Share, Item::Extensions, Item::Forward, Item::Privacy, Item::Back, Item::Address]);
        let other = Looks { centred: true, low: true, ..Default::default() };
        for (items, looks) in sets.iter().flat_map(|items| [(items, Looks::default()), (items, other)]) {
            for (width, scale) in [500, 560, 640, 760, 1000, 1251, 1900, 2600].into_iter().flat_map(|w| [(w, 1.0), (w, 1.25), (w, 1.5), (w, 2.0)]) {
                for (extensions, beside, sidebar) in [(0, Beside::Arrow, false), (12, Beside::Arrow, false), (3, Beside::Named(150.0 * scale), false), (12, Beside::Arrow, true)] {
                    let l = only(width, scale, if items.contains(&Item::Extensions) { extensions } else { 0 }, items, beside, sidebar, looks);
                    let told = format!("{width} x{scale} {extensions} {beside:?} {sidebar} {looks:?} {items:?}");
                    let mut all = buttons(&l);
                    for &(rect, hit) in &all {
                        assert_eq!(l.hit_test(rect.center_x(), rect.center_y(), &[]), Some(hit), "{told}");
                        assert!(rect.right() <= l.width + 0.5, "{hit:?} is out of the window: {told}");
                    }
                    all.sort_by(|a, b| a.0.x.total_cmp(&b.0.x));
                    for pair in all.windows(2) {
                        assert!(pair[0].0.right() <= pair[1].0.x + 0.5, "{pair:?}: {told}");
                    }
                    if width >= 560 && !sidebar {
                        assert!(l.address.width >= (FIELD_LEAST * scale).round() - 1.0, "{}: {told}", l.address.width);
                    }
                    // What is hidden is nowhere, not at the corner either.
                    for hit in [l.hit_test(0.0, 0.0, &[]), l.hit_test(1.0, l.toolbar.bottom() - 1.0, &[])] {
                        assert!(matches!(hit, None | Some(Hit::Tab(_))), "{hit:?}: {told}");
                    }
                    assert_eq!(all.iter().any(|b| b.1 == Hit::Sidebar), items.contains(&Item::Sidebar) || beside != Beside::Arrow || sidebar, "{told}");
                    // Each button is in a capsule, and there are no more than are drawn.
                    assert!(l.capsules.len() <= 10, "{told}");
                    for (rect, hit) in all.iter().filter(|b| !matches!(b.1, Hit::Sidebar | Hit::Address)) {
                        assert!(l.capsules.iter().any(|c| c.x <= rect.x && rect.right() <= c.right()), "{hit:?}: {told}");
                    }
                    assert_eq!((l.new_tab.width, l.page_menu.width), ((ITEM_W * scale).round(), (ITEM_W * scale).round()), "{told}");
                }
            }
        }
    }

    #[test]
    fn a_centred_field_is_in_the_middle_while_there_is_room() {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            let looks = Looks { centred: true, ..Default::default() };
            let of = |width| (only(width, scale, 3, &EVERY, Beside::Arrow, false, looks), only(width, scale, 3, &EVERY, Beside::Arrow, false, Looks::default()));
            let (wide, usual) = of(1900);
            assert_eq!(wide.address.width, 640.0 * scale);
            assert!((wide.address.center_x() - wide.width * 0.5).abs() <= 1.0);
            assert_eq!((wide.reload, wide.page_menu, wide.toolbar), (usual.reload, usual.page_menu, usual.toolbar));
            assert!(wide.address_text.x > wide.address.x && wide.address_text.right() < wide.address.right());
            let (narrow, usual) = of(700);
            assert_eq!(narrow.address, usual.address, "no room to be in the middle of");
        }
    }

    #[test]
    fn a_lower_top_gives_the_page_what_it_gives_up() {
        for scale in [1.0f32, 1.25, 1.5, 1.75, 2.0, 3.0] {
            let of = |low| only(1251, scale, 3, &EVERY, Beside::Arrow, false, Looks { low, ..Default::default() });
            let (low, usual) = (of(true), of(false));
            assert!((usual.page.y - low.page.y - 11.0 * scale).abs() <= 1.0, "{scale}");
            assert_eq!(low.page.bottom(), usual.page.bottom());
            assert_eq!(low.address.height, usual.address.height, "what is pressed is as big");
            assert!(low.address.bottom() <= low.toolbar.bottom() && low.address.y >= low.new_tab.bottom() - 1.0, "{scale} {:?} {:?}", low.address, low.new_tab);
            assert!(low.new_tab.y >= 0.0 && low.lights.close.bottom() <= low.address.y, "{scale}");
            assert!(low.page.y <= most_over(low.looks, scale) as f32 && most_over(low.looks, scale) < most_over(usual.looks, scale));
            for n in 0..3 {
                let close = low.bar_close(n).unwrap();
                assert!(close.y >= low.tabs[n].y && close.bottom() <= low.tabs[n].bottom(), "{scale}");
            }
        }
    }

    #[test]
    fn a_narrow_window_loses_first_what_is_missed_least() {
        let order: [fn(&Layout) -> bool; 5] =
            [|l| l.home.is_some(), |l| l.extensions_more.is_none(), |l| l.privacy.is_some(), |l| l.share.width > 0.0, |l| l.favorites_button.is_some()];
        let mut before = [true; 5];
        for width in (400..1300).rev() {
            let l = only(width, 1.0, 6, &EVERY, Beside::Arrow, false, Looks::default());
            let now = order.map(|there| there(&l));
            assert!(now.iter().zip(now.iter().skip(1)).all(|(first, second)| *second || !*first), "{width}: {now:?}");
            assert!(now.iter().zip(before).all(|(&now, before)| before || !now), "{width}: nothing comes back");
            assert!(l.back.width > 0.0 && l.reload.width > 0.0 && l.page_menu.width > 0.0);
            before = now;
        }
        assert_eq!(before, [false; 5]);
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
