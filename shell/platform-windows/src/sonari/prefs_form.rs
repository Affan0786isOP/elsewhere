//! How the settings' window looks and what of it is at a place: glass over the window's own colour,
//! with the sections down the side, the field that searches them all on top, and the rows of the
//! section shown on cards.
//!
//! Where it all goes is in `prefs_place.rs`, what each section has in `prefs.rs`, and what its lists
//! and pages have in `prefs_lists.rs`.

use mako_ui::canvas::{Canvas, ClipRect};
use mako_ui::color::with_alpha;
use mako_ui::cupertino as cup;
use mako_ui::geom::RectF;
use mako_ui::text::FontFace;
use mako_ui::tokens::{ThemeTokens as Palette, Typography};
use mako_ui::widgets::card::draw_card;
use mako_ui::widgets::scrollbar::draw_overlay_scrollbar;
use mako_ui::widgets::text_field::{SearchFieldLook, TextField, TextInputLook, draw_search_field, draw_text_input};
use shell_core::SonariStrings;
use shell_core::sonari::profiles::{Symbol, Tint};
use shell_core::sonari::site_list::Topic;
use shell_ui::WebIcon;

use super::prefs::{AppKey, Control, Key, Pane, PrefHit, Row, control_text, index_of};
use super::prefs_list::{List, ListGeom, ListHit, ListState, ListView, button_ink};
use super::prefs_lists::{Page, RowMark};
use super::prefs_place::GLYPH_ROOM;
pub(super) use super::prefs_place::lay_out;
use super::profile_picks::{ON_LINE, line_cells, on_line};
use super::scene::{Scene, mix};

/// The window as it opens, and what is over its page: the bar with the field that searches.
pub(super) const WIDTH: f32 = 1040.0;
pub(super) const TALL: f32 = 720.0;
pub(super) const CHROME: f32 = 56.0;

/// A switch, and what a pop-up button takes besides its words.
pub(super) const SWITCH: (f32, f32) = (36.0, 20.0);
pub(super) const POPUP_ROOM: f32 = 41.0;
/// From one picture to the next, one of them, and as tall as it is with its name.
pub(super) const PICTURE_STEP: f32 = 92.0;
const PICTURE: (f32, f32) = (70.0, 48.0);
pub(super) const PICTURES_TALL: f32 = 72.0;
pub(super) const UPDATE_ICON: f32 = 52.0;
/// How round what is on the page is: its buttons and fields, and what lies under a whole line.
const ROUND: f32 = 8.0;
/// How far down the light of the accent goes, and how much of it there is, in the light and in the
/// dark.
const WASH: f32 = 340.0;
const WASHED: [f32; 2] = [0.07, 0.09];

/// One row, as laid out.
#[derive(Clone, Debug)]
pub(super) struct RowGeom {
    pub key: Key,
    pub rect: RectF,
    pub control: RectF,
    /// Where its name goes, and the mark before it.
    pub label: RectF,
    pub mark: Option<RectF>,
}

#[derive(Clone, Debug, Default)]
pub(super) struct PrefsGeom {
    /// The scale it was laid out for.
    pub scale: f32,
    /// The column of the sections, which has their marks alone in a narrow window (`rail`): the
    /// window's name over it, the sections and the lines between their parts.
    pub nav: RectF,
    pub rail: bool,
    pub title: RectF,
    pub panes: Vec<(Pane, RectF)>,
    pub breaks: Vec<RectF>,
    pub search: RectF,
    /// The way back up and the mark before the heading, where there are; and the halves under it.
    pub up: Option<RectF>,
    pub mark: Option<RectF>,
    pub heading: Option<RectF>,
    pub halves: Vec<RectF>,
    /// Lines of words, by how they look.
    pub words: Vec<(String, RectF, Ink)>,
    pub cards: Vec<RectF>,
    pub rows: Vec<RowGeom>,
    pub list: Option<ListGeom>,
    /// The area that scrolls, and how tall what is in it is.
    pub content: RectF,
    pub height: f32,
    pub scrolled: f32,
}

/// How a line of words looks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ink {
    Title,
    Note,
    About,
}

/// What the layout of a page goes by besides the page: how far down it is, whether there is a way up
/// from it, whether something is looked for in all of the settings, what was done to its list and
/// whether that can be undone, and what the window's button takes of the bar's
/// end, in DIPs: nothing for the Marbles, which are at its start, and none in a
/// tab, where there are no buttons.
pub(super) struct Shape<'a> {
    pub scroll: f32,
    pub inside: bool,
    pub searching: bool,
    pub state: &'a ListState,
    pub undo: bool,
    pub end: Option<f32>,
    /// The section shown.
    pub pane: Pane,
}

/// The pictures of a control of pictures in its rect, or the few symbols of a profile's with the
/// button for the rest of them last.
fn cells(control: &Control, rect: RectF, s: f32) -> Vec<RectF> {
    let picture = |n: usize| RectF::new((rect.x + n as f32 * PICTURE_STEP * s).round(), rect.y, (PICTURE.0 * s).round(), (PICTURE.1 * s).round());
    match control {
        Control::Pictures(all, _) => (0..all.len()).map(picture).collect(),
        Control::Symbols(_) => line_cells(rect.x, rect.y, s).to_vec(),
        _ => Vec::new(),
    }
}

/// What the `cell`th of those is: each symbol goes by its place among them all.
fn cell_hit(key: Key, control: &Control, cell: usize) -> PrefHit {
    match control {
        Control::Symbols(chosen) => on_line(*chosen).get(cell).map_or(PrefHit::Control(key), |&symbol| PrefHit::Picture(key, index_of(&Symbol::ALL, symbol))),
        _ => PrefHit::Picture(key, cell),
    }
}

impl PrefsGeom {
    /// What is at `(x, y)` of `page`, laid out so. What is in a line of its list waits while lines
    /// are chosen (`choosing`), and what only says something there takes no click: the line does.
    pub(super) fn hit_on(&self, page: &Page, choosing: bool, x: f32, y: f32) -> Option<PrefHit> {
        if self.search.contains(x, y) {
            return Some(PrefHit::Search);
        }
        if let Some((pane, _)) = self.panes.iter().find(|(_, r)| r.contains(x, y)) {
            return Some(PrefHit::Pane(*pane));
        }
        if !self.content.contains(x, y) {
            return None;
        }
        if self.up.is_some_and(|up| up.contains(x, y)) {
            return Some(PrefHit::Up);
        }
        if let Some(n) = self.halves.iter().position(|half| half.contains(x, y)) {
            return Some(PrefHit::Half(n));
        }
        let rows = self.rows.iter().zip(page.groups.iter().flat_map(|g| &g.rows)).enumerate();
        if let Some((n, (at, row))) = rows.into_iter().find(|(_, (at, _))| at.rect.contains(x, y)) {
            return self.row_hit(n, at, row, x, y);
        }
        let (list, at) = (page.list.as_ref()?, self.list.as_ref()?);
        if let Some(&(key, _, _)) = at.controls.iter().find(|(_, _, control)| control.contains(x, y)) {
            let waits = matches!(key, Key::Line(n) if choosing || list.entries.get(n).is_none_or(|entry| matches!(entry.control, Some(Control::Info(_)))));
            if !waits {
                return Some(PrefHit::Control(key));
            }
        }
        at.hit(list, choosing, x, y).map(PrefHit::List)
    }

    fn row_hit(&self, n: usize, at: &RowGeom, row: &Row, x: f32, y: f32) -> Option<PrefHit> {
        let s = self.scale;
        let under = if matches!(row.control, Control::Pictures(..)) { 28.0 } else { 8.0 } * s;
        let near = |cell: &RectF| RectF::new(cell.x - 4.0 * s, cell.y - 4.0 * s, cell.width + 8.0 * s, cell.height + under).contains(x, y);
        if let Some(cell) = cells(&row.control, at.control, s).iter().position(near) {
            return (!row.off).then(|| cell_hit(row.key, &row.control, cell));
        }
        let control = (!row.off && row.key != Key::Info).then_some(PrefHit::Control(row.key));
        let used = !matches!(row.control, Control::Info(_) | Control::Pictures(..) | Control::Symbols(_));
        if used && at.control.contains(x, y) {
            return control;
        }
        match (&row.page, &row.control) {
            (Some(_), _) => Some(PrefHit::Page(n)),
            // All of the row turns its switch.
            (None, Control::Toggle(_)) => control,
            _ => None,
        }
    }

    /// Everything of the page moved sideways, as it comes in.
    pub(super) fn slide(&mut self, by: f32) {
        let rects = self.heading.as_mut().into_iter().chain(self.up.as_mut()).chain(self.mark.as_mut()).chain(&mut self.halves).chain(&mut self.cards);
        for rect in rects.chain(self.words.iter_mut().map(|(_, r, _)| r)) {
            rect.x += by;
        }
        for row in &mut self.rows {
            for rect in [&mut row.rect, &mut row.control, &mut row.label].into_iter().chain(row.mark.as_mut()) {
                rect.x += by;
            }
        }
        if let Some(list) = &mut self.list {
            list.slide(by);
        }
    }

    /// How far down the page can go.
    pub(super) fn most(&self) -> f32 {
        (self.height - self.content.height).max(0.0)
    }

    /// Where `at` is and how round it is, for the ring of the keyboard's focus; none for what shows
    /// it in its own way (a field).
    pub(super) fn ring(&self, page: &Page, at: PrefHit, s: f32) -> Option<(RectF, f32)> {
        let pill = |r: RectF| (r, (r.height * 0.5).round());
        let low = |r: RectF| (r, (ROUND * s).round());
        Some(match at {
            PrefHit::List(ListHit::Search | ListHit::AddField) | PrefHit::Search => return None,
            PrefHit::Control(Key::Homepage | Key::ProfileName | Key::App(AppKey::Name)) => return None,
            PrefHit::Pane(pane) => low(self.panes.iter().find(|(p, _)| *p == pane)?.1),
            PrefHit::Up => pill(self.up?),
            PrefHit::Half(n) => pill(*self.halves.get(n)?),
            PrefHit::Page(n) => low(inset(self.rows.get(n)?.rect, s)),
            PrefHit::List(hit) => {
                let r = self.list.as_ref()?.rect_of(page.list.as_ref()?, hit)?;
                if hit.is_in_line() { low(inset(r, s)) } else { pill(r) }
            }
            PrefHit::Picture(key, n) => {
                let (at, row) = self.rows.iter().zip(page.groups.iter().flat_map(|g| &g.rows)).find(|(at, _)| at.key == key)?;
                let all = cells(&row.control, at.control, s);
                let (_, cell) = all.into_iter().enumerate().find(|&(cell, _)| cell_hit(key, &row.control, cell) == PrefHit::Picture(key, n))?;
                match row.control {
                    Control::Pictures(..) => (cell, (7.0 * s).round()),
                    // Outside the ring the chosen one has.
                    _ => pill(mako_ui::geom::inflate(cell, 4.0 * s)),
                }
            }
            PrefHit::Control(key) => {
                let r = self.control(key)?;
                let own = page.groups.iter().flat_map(|g| &g.rows).find(|row| row.key == key).map(|row| &row.control);
                let of_line = || match key {
                    Key::Line(n) => page.list.as_ref()?.entries.get(n)?.control.as_ref(),
                    _ => None,
                };
                match own.or_else(of_line) {
                    Some(Control::Update { .. } | Control::Tints(_) | Control::Toggle(_)) => pill(r),
                    Some(Control::Symbols(_)) => pill(self.more_marks(key, s)?),
                    _ => low(r),
                }
            }
        })
    }

    /// The button for the rest of the symbols, on the row of them.
    pub(super) fn more_marks(&self, key: Key, s: f32) -> Option<RectF> {
        let row = self.control(key)?;
        Some(line_cells(row.x, row.y, s)[ON_LINE])
    }

    pub(super) fn control(&self, key: Key) -> Option<RectF> {
        let own = self.rows.iter().find(|row| row.key == key).map(|row| row.control);
        own.or_else(|| self.list.as_ref()?.controls.iter().find(|(k, _, _)| *k == key).map(|(_, _, control)| *control))
    }
}

/// A row's room for the pointer, inside its card.
fn inset(row: RectF, s: f32) -> RectF {
    RectF::new(row.x + 4.0 * s, row.y + 3.0 * s, row.width - 8.0 * s, row.height - 6.0 * s)
}

pub(super) struct PrefsView<'a> {
    /// The section it is on.
    pub pane: Pane,
    /// The window is the one in front.
    pub active: bool,
    /// The extensions' own icons, by id, and the sites'.
    pub icons: &'a std::collections::HashMap<String, shell_core::IconBitmap>,
    pub site_icons: &'a std::collections::HashMap<String, shell_core::IconBitmap>,
    /// Sonari's own icon, once read, and whether a new version of it waits for the person.
    pub app_icon: Option<&'a shell_core::IconBitmap>,
    pub update_waits: bool,
    pub page: &'a Page,
    pub geom: &'a PrefsGeom,
    pub state: &'a ListState,
    /// What was last done to the list, said over it.
    pub said: Option<&'a str>,
    pub hovered: Option<PrefHit>,
    pub pressed: Option<PrefHit>,
    /// What the keyboard is on, once it was used to get there.
    pub focus: Option<PrefHit>,
    /// How much of a page coming in is still covered.
    pub veil: f32,
    /// The field typed in, and what the others say.
    pub field: Option<(Key, &'a TextField)>,
    pub homepage: &'a str,
    pub search: &'a TextField,
    pub search_focused: bool,
    pub strings: &'a SonariStrings,
}

impl PrefsView<'_> {
    fn over(&self, hit: PrefHit) -> bool {
        self.hovered == Some(hit)
    }

    fn held(&self, hit: PrefHit) -> bool {
        self.pressed == Some(hit) && self.over(hit)
    }
}

/// The colours of this window: its cards are of glass, which lets the light behind them through.
fn own_palette(palette: &Palette) -> Palette {
    let mut own = *palette;
    if palette.dark {
        own.card = 0x0D_FFFFFF;
        (own.card_rim, own.card_rim_low) = (0x1C_FFFFFF, 0x0A_FFFFFF);
        own.separator = 0x12_FFFFFF;
        (own.search_top, own.search) = (0x14_FFFFFF, 0x0C_FFFFFF);
        (own.search_rim, own.search_rim_low) = (0x24_FFFFFF, 0x10_FFFFFF);
    } else {
        own.card = 0xD2_FFFFFF;
        (own.card_rim, own.card_rim_low) = (0x0C_000000, 0x18_000000);
        own.separator = 0x12_000000;
        (own.search_top, own.search) = (0xB4_FFFFFF, 0xDC_FFFFFF);
        (own.search_rim, own.search_rim_low) = (0x12_000000, 0x1E_000000);
    }
    own
}

/// The same for a field to write in, with an even line around it.
pub(super) fn written_palette(palette: &Palette) -> Palette {
    let mut own = *palette;
    own.search = if palette.dark { 0x0D_FFFFFF } else { 0xFF_FFFFFF };
    (own.search_rim, own.search_rim_low) = if palette.dark { (0x2E_FFFFFF, 0x2E_FFFFFF) } else { (0x2B_000000, 0x2B_000000) };
    own
}

/// What the page is on, `shown` of it: the window's colour with a little of the accent from above.
/// `area` is the whole window, of which `canvas` may show a part.
fn draw_ground(canvas: &mut Canvas<'_>, area: RectF, shown: f32, palette: &Palette, s: f32) {
    let of = |argb: u32| with_alpha(argb, shown);
    let lit = mix(palette.background, palette.blue, WASHED[usize::from(palette.dark)]);
    let tall = (WASH * s).round().min(area.height);
    canvas.fill_rounded_gradient(RectF::new(area.x, area.y, area.width, tall), 0.0, of(lit), of(palette.background));
    canvas.fill_rect(RectF::new(area.x, area.y + tall, area.width, area.height - tall), of(palette.background));
}

/// Where a section's name goes in its row.
pub(super) fn nav_words(row: RectF, s: f32) -> RectF {
    let x = row.x + 38.0 * s;
    RectF::new(x, row.y, row.right() - 6.0 * s - x, row.height)
}

/// The colour of a kind of setting's mark.
fn topic_color(topic: Topic, dark: bool) -> u32 {
    use shell_core::sonari::settings::PermissionKind as P;
    let [light, darker] = match topic {
        Topic::Reader | Topic::Darken => [0xFF_262629; 2],
        Topic::Hidden | Topic::Permission(P::Screen) => [0xFF_32ADE6; 2],
        Topic::Notices => [0xFF_A2845E, 0xFF_AC8E68],
        Topic::Trackers | Topic::Permission(P::Sensors) => [0xFF_28A745, 0xFF_30D158],
        Topic::AutoPlay | Topic::Zoom | Topic::Apps | Topic::Permission(P::FileEditing) => [0xFF_FF9500, 0xFF_FF9F0A],
        Topic::Permission(P::Midi) => [0xFF_FF2D55, 0xFF_FF375F],
        Topic::Permission(P::Camera | P::Microphone | P::WindowManagement | P::Clipboard) => [0xFF_8E8E93, 0xFF_98989D],
        Topic::Permission(P::Downloads) | Topic::Profile => [0xFF_AF52DE, 0xFF_BF5AF2],
        Topic::Permission(P::Notifications) => [0xFF_FF3B30, 0xFF_FF453A],
        Topic::PopUps | Topic::Translation | Topic::Pause | Topic::Permission(P::Location | P::LocalFonts) => BLUE,
    };
    if dark { darker } else { light }
}

/// The blue of the marks, in the light and in the dark.
const BLUE: [u32; 2] = [0xFF_007AFF, 0xFF_0A84FF];

/// The colour a profile's symbol is in where there is no round under it: the first one's is grey until
/// it is given one, and another's the accent.
fn mark_colour(tint: Tint, first: bool, palette: &Palette) -> u32 {
    tint.argb().unwrap_or(if first { 0xFF_8E8E93 } else { palette.blue })
}

impl Scene {
    /// The whole of the settings' window but its own buttons.
    pub(super) fn draw_prefs(&mut self, canvas: &mut Canvas<'_>, area: RectF, view: &PrefsView<'_>, palette: &Palette, s: f32) {
        let palette = &own_palette(palette);
        let mut canvas = canvas.with_clip(ClipRect::from_rect_f(area));
        draw_ground(&mut canvas, area, 1.0, palette, s);
        self.draw_nav(&mut canvas, view, palette, s);
        let look = SearchFieldLook { focused: view.search_focused, ..SearchFieldLook::default() };
        draw_search_field(&mut canvas, &mut self.text, &mut self.icons, view.geom.search, view.search, view.strings.settings_search, look, palette, s);

        let content = view.geom.content;
        let within = |canvas: &mut Canvas<'_>, draw: &mut dyn FnMut(&mut Canvas<'_>)| draw(&mut canvas.with_clip(ClipRect::from_rect_f(content)));
        within(&mut canvas, &mut |canvas| self.draw_pref_page(canvas, view, palette, s));
        if let Some((rect, radius)) = view.focus.and_then(|at| view.geom.ring(view.page, at, s)) {
            let on = if matches!(view.focus, Some(PrefHit::Pane(_))) { area } else { content };
            canvas.with_clip(ClipRect::from_rect_f(on)).focus_ring(rect, radius, with_alpha(palette.blue, 0.6), s);
        }
        if view.geom.scrolled > 0.5 {
            // What goes on under the bar.
            canvas.fill_rect(RectF::new(content.x, content.y, content.width, s.round().max(1.0)), palette.separator);
        }
        within(&mut canvas, &mut |canvas| draw_overlay_scrollbar(canvas, content, view.geom.scrolled, view.geom.most(), 1.0, false, palette, s));
        if view.veil > 0.004 {
            within(&mut canvas, &mut |canvas| draw_ground(canvas, area, view.veil.min(1.0), palette, s));
        }
    }

    /// The column of the sections, a little apart from the page.
    fn draw_nav(&mut self, canvas: &mut Canvas<'_>, view: &PrefsView<'_>, palette: &Palette, s: f32) {
        let (g, t) = (view.geom, view.strings);
        let body = (Typography::BODY * s).round();
        let line = s.round().max(1.0);
        canvas.fill_rect(g.nav, if palette.dark { 0x2E_000000 } else { 0x08_000000 });
        canvas.fill_rect(RectF::new(g.nav.right() - line, g.nav.y, line, g.nav.height), palette.separator);
        let faded = if view.active { 1.0 } else { 0.6 };
        if g.title.width > 0.0 {
            self.text.draw_text_in_rect(canvas, t.page_settings, g.title, FontFace::Semibold, (16.0 * s).round(), with_alpha(palette.primary, faded));
        }
        for &rect in &g.breaks {
            canvas.fill_rect(rect, palette.separator);
        }
        let searching = !view.search.is_empty();
        for &(pane, rect) in &g.panes {
            let hit = PrefHit::Pane(pane);
            let on = pane == view.pane && !searching;
            let radius = (ROUND * s).round().min((rect.height * 0.5).floor());
            if on {
                canvas.fill_rounded_rect(rect, radius, with_alpha(palette.blue, if palette.dark { 0.20 } else { 0.13 }));
                let rim = if palette.dark { (0x1E_FFFFFF, 0x08_FFFFFF) } else { (0x08_000000, 0x10_000000) };
                canvas.stroke_rounded_rect_specular(rect, radius, rim.0, rim.1);
            } else if view.over(hit) {
                canvas.fill_rounded_rect(rect, radius, with_alpha(palette.primary, if view.held(hit) { 0.10 } else { 0.055 }));
            }
            let x = if g.rail { rect.center_x() } else { rect.x + 19.0 * s };
            let ink = if on { palette.blue } else { with_alpha(palette.primary, 0.72 * faded) };
            self.pane_marks.draw(canvas, pane, (x, rect.center_y()), ink, s * 0.86);
            if !g.rail {
                let face = if on { FontFace::Semibold } else { FontFace::Regular };
                let ink = with_alpha(palette.primary, if on { 1.0 } else { 0.86 } * faded);
                self.text.draw_text_in_rect(canvas, pane.label(t), nav_words(rect, s), face, body, ink);
            }
            if pane == Pane::About && view.update_waits {
                let (cx, cy) = if g.rail { (x + 9.0 * s, rect.center_y() - 8.0 * s) } else { (rect.right() - 14.0 * s, rect.center_y()) };
                canvas.fill_circle(cx, cy, 4.0 * s, palette.blue);
            }
        }
    }

    /// The names of the halves of a page: one capsule, with the one shown standing out.
    fn draw_halves(&mut self, canvas: &mut Canvas<'_>, view: &PrefsView<'_>, palette: &Palette, s: f32) {
        let (Some(first), Some(last)) = (view.geom.halves.first(), view.geom.halves.last()) else {
            return;
        };
        let whole = RectF::new(first.x, first.y, last.right() - first.x, first.height);
        canvas.fill_rounded_rect(whole, (whole.height * 0.5).round(), with_alpha(palette.primary, 0.06));
        for (n, (rect, (name, _))) in view.geom.halves.iter().zip(&view.page.halves).enumerate() {
            let (hit, on) = (PrefHit::Half(n), n == view.page.half);
            let within = mako_ui::geom::inflate(*rect, -(2.0 * s).round());
            let radius = (within.height * 0.5).round();
            if on {
                canvas.fill_rounded_rect(within, radius, with_alpha(palette.blue, if palette.dark { 0.30 } else { 0.18 }));
            } else if view.over(hit) {
                canvas.fill_rounded_rect(within, radius, with_alpha(palette.primary, if view.held(hit) { 0.12 } else { 0.06 }));
            }
            let face = if on { FontFace::Semibold } else { FontFace::Regular };
            self.text.draw_text_centered(canvas, name, *rect, face, (Typography::BODY * s).round(), with_alpha(palette.primary, if on { 1.0 } else { 0.8 }));
        }
    }

    #[allow(clippy::too_many_arguments)]
    /// What stands before a row's name, or a page's: a site's or an extension's own icon, a profile's
    /// symbol, or the sign of a kind of setting on a tile of its colour.
    fn draw_row_mark(&mut self, canvas: &mut Canvas<'_>, mark: &RowMark, rect: RectF, view: &PrefsView<'_>, palette: &Palette, s: f32) {
        use shell_core::sonari::settings::PermissionKind as P;
        let color = match mark {
            RowMark::Topic(topic) => topic_color(*topic, palette.dark),
            RowMark::Sites => BLUE[usize::from(palette.dark)],
            RowMark::Profile(symbol, tint, first) => {
                let ink = mark_colour(*tint, *first, palette);
                return self.profile_marks.draw(canvas, *symbol, (rect.center_x(), rect.center_y()), rect.width * 0.72, ink);
            }
            RowMark::Site(site) => return self.draw_site_mark(canvas, site, rect, view.site_icons),
            RowMark::Extension(id, enabled) => return self.draw_extension_mark(canvas, id, *enabled, rect, view.icons, palette, s),
        };
        let radius = (7.0 * s).round();
        canvas.fill_rounded_gradient(rect, radius, mix(color, 0xFF_FFFFFF, 0.16), mix(color, 0xFF_000000, 0.08));
        let glyph = match mark {
            RowMark::Topic(Topic::Permission(kind @ (P::Camera | P::Microphone | P::Location))) => {
                return self.permit_icon(canvas, *kind, false, rect.center_x(), rect.center_y(), (15.0 * s).round(), 0xFF_FFFFFF);
            }
            RowMark::Topic(topic) => match topic {
                Topic::Reader => cup::LIST_BULLET,
                Topic::Pause => cup::PAUSE_FILL,
                Topic::Trackers => cup::EYE_SLASH,
                Topic::AutoPlay => cup::PLAY_FILL,
                Topic::Zoom => cup::SEARCH,
                Topic::Darken => cup::CIRCLE_LEFTHALF_FILL,
                Topic::Notices => return self.symbols.draw(canvas, WebIcon::Cookie, (rect.center_x(), rect.center_y()), 0xFF_FFFFFF, s),
                Topic::Translation => return self.symbols.draw(canvas, WebIcon::Translate, (rect.center_x(), rect.center_y()), 0xFF_FFFFFF, s),
                Topic::PopUps => cup::RECTANGLE_ON_RECTANGLE,
                // The struck out eye is the trackers'.
                Topic::Hidden => cup::MINUS_CIRCLE,
                Topic::Apps => cup::SQUARE_GRID_2X2_FILL,
                Topic::Profile => return self.profile_marks.draw(canvas, Symbol::Person, (rect.center_x(), rect.center_y()), rect.width * 0.54, 0xFF_FFFFFF),
                Topic::Permission(P::Screen) => cup::TV,
                Topic::Permission(P::Notifications) => cup::BELL_FILL,
                Topic::Permission(P::Downloads) => cup::ARROW_DOWN_CIRCLE,
                Topic::Permission(P::FileEditing) => cup::PENCIL,
                Topic::Permission(P::Clipboard) => cup::DOC_ON_CLIPBOARD_FILL,
                Topic::Permission(P::LocalFonts) => cup::DOC_FILL,
                Topic::Permission(P::Midi) => cup::MUSIC_NOTE,
                Topic::Permission(P::WindowManagement) => cup::MACWINDOW,
                Topic::Permission(_) => cup::VIEWFINDER,
            },
            _ => cup::GLOBE,
        };
        let mask = self.glyphs.mask(glyph, (15.0 * s).round() as u32);
        canvas.blit_centered_mask(mask, rect.center_x(), rect.center_y(), 0xFF_FFFFFF);
    }

    fn draw_pref_page(&mut self, canvas: &mut Canvas<'_>, view: &PrefsView<'_>, palette: &Palette, s: f32) {
        let (g, t) = (view.geom, view.strings);
        let (body, small) = ((Typography::BODY * s).round(), (Typography::FOOTNOTE * s).round());
        if let Some(up) = g.up {
            let hit = PrefHit::Up;
            if view.over(hit) {
                canvas.fill_circle(up.center_x(), up.center_y(), up.width * 0.5, with_alpha(palette.primary, if view.held(hit) { 0.13 } else { 0.08 }));
            }
            let mask = self.glyphs.mask(cup::CHEVRON_LEFT, (16.0 * s).round() as u32);
            canvas.blit_centered_mask(mask, up.center_x() - s, up.center_y(), with_alpha(palette.primary, 0.85));
        }
        if let (Some(mark), Some(rect)) = (&view.page.mark, g.mark) {
            self.draw_row_mark(canvas, mark, rect, view, palette, s);
        }
        if let Some(heading) = g.heading {
            self.text.draw_text_in_rect(canvas, &view.page.title, heading, FontFace::Semibold, (22.0 * s).round(), palette.primary);
        }
        self.draw_halves(canvas, view, palette, s);
        if !view.search.is_empty() && view.page.groups.is_empty() {
            let r = RectF::new(g.content.x, g.content.y + 40.0 * s, g.content.width, 22.0 * s);
            self.text.draw_text_centered(canvas, t.settings_no_results, r, FontFace::Regular, body, palette.secondary);
        }
        for card in &g.cards {
            draw_card(canvas, *card, palette, s);
        }
        let mut above = f32::MIN;
        for (n, (row, at)) in view.page.groups.iter().flat_map(|group| &group.rows).zip(&g.rows).enumerate() {
            let joined = (at.rect.y - above).abs() < 0.5;
            above = at.rect.bottom();
            if canvas.is_visible(at.rect) {
                if joined {
                    let x = at.label.x;
                    canvas.fill_rect(RectF::new(x, at.rect.y, at.rect.right() - 16.0 * s - x, s.round().max(1.0)), palette.separator);
                }
                self.draw_pref_row(canvas, view, n, row, at, palette, s);
            }
        }
        for (words, rect, ink) in &g.words {
            if !canvas.is_visible(*rect) {
                continue;
            }
            let (face, size, ink) = match ink {
                Ink::Title => (FontFace::Semibold, body, with_alpha(palette.primary, 0.9)),
                Ink::Note => (FontFace::Regular, small, palette.secondary),
                Ink::About => (FontFace::Regular, body, palette.secondary),
            };
            self.text.draw_text_in_rect(canvas, words, *rect, face, size, ink);
        }
        let (Some(list), Some(geom)) = (&view.page.list, &g.list) else {
            return;
        };
        let of_list = |hit: Option<PrefHit>| match hit {
            Some(PrefHit::List(hit)) => Some(hit),
            Some(PrefHit::Control(Key::Line(n))) => Some(ListHit::Line(n)),
            _ => None,
        };
        let shown = ListView {
            list,
            geom,
            state: view.state,
            hovered: of_list(view.hovered),
            // One of its controls is held, and not the line it is in.
            pressed: view.pressed.filter(|hit| matches!(hit, PrefHit::List(_))).and_then(|hit| of_list(Some(hit))),
            sites: view.site_icons,
            extensions: view.icons,
            strings: t,
            said: view.said,
        };
        self.draw_list(canvas, &shown, palette, s);
        for &(key, rect, control) in &geom.controls {
            if canvas.is_visible(rect) {
                self.draw_list_control(canvas, view, list, key, control, palette, s);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_pref_row(&mut self, canvas: &mut Canvas<'_>, view: &PrefsView<'_>, n: usize, row: &Row, at: &RowGeom, palette: &Palette, s: f32) {
        let body = (Typography::BODY * s).round();
        let hit = PrefHit::Control(at.key);
        let faded = if row.off { 0.35 } else { 1.0 };
        if matches!(row.control, Control::Update { .. }) {
            return self.draw_update(canvas, row, at.rect, at.control, view.app_icon, view.over(hit), palette, s);
        }
        let page = PrefHit::Page(n);
        let mut label = at.label;
        // All of a row that opens a page, or turns a switch, is there to click.
        let all = if row.page.is_some() { page } else { hit };
        let answers = row.page.is_some() || matches!(row.control, Control::Toggle(_)) && !row.off;
        if answers && view.over(all) {
            canvas.fill_rounded_rect(inset(at.rect, s), (ROUND * s).round(), with_alpha(palette.primary, if view.held(all) { 0.08 } else { 0.045 }));
        }
        if let (Some(mark), Some(rect)) = (&row.mark, at.mark) {
            self.draw_row_mark(canvas, mark, rect, view, palette, s);
        }
        if let Some((_, said)) = &row.page {
            let mask = self.glyphs.mask(cup::CHEVRON_RIGHT, (11.0 * s).round() as u32);
            canvas.blit_centered_mask(mask, at.rect.right() - 19.0 * s, at.rect.center_y(), with_alpha(palette.primary, if view.over(page) { 0.6 } else { 0.35 }));
            // What it says of the page gives way to the name of the row.
            let named = self.text.measure_width(&row.label, FontFace::Regular, body) + 14.0 * s;
            let wide = (self.text.measure_width(said, FontFace::Regular, body) + 2.0).min((label.width - named).max(0.0));
            let words = RectF::new(label.right() - wide, at.rect.y, wide, at.rect.height);
            self.text.draw_text_in_rect(canvas, said, words, FontFace::Regular, body, palette.secondary);
            label.width -= wide;
        }
        if label.width > 0.0 {
            self.text.draw_text_in_rect(canvas, &row.label, label, FontFace::Regular, body, with_alpha(palette.primary, 0.92 * faded));
        }
        match &row.control {
            Control::Toggle(on) => draw_switch(canvas, at.control, *on, row.off, view.over(hit), palette, s),
            Control::Choice(..) => {
                self.draw_popup(canvas, at.control, control_text(row), row.glyph.is_some(), row.off, view.over(hit), view.held(hit), palette, s);
                if let Some(glyph) = row.glyph {
                    let ink = with_alpha(palette.primary, 0.9 * faded);
                    self.symbols.draw(canvas, glyph, (at.control.x + 19.0 * s, at.control.center_y()), ink, s);
                }
            }
            Control::Button(caption) => self.draw_push(canvas, at.control, caption, Typography::BODY, view.over(hit), view.held(hit), row.off, palette, s),
            Control::Info(value) => self.text.draw_text_right(canvas, value, at.control, FontFace::Regular, body, palette.secondary),
            Control::Pictures(names, chosen) => self.draw_pictures(canvas, view, at, &row.control, names, *chosen, palette, s),
            Control::Symbols(chosen) => {
                let all = cells(&row.control, at.control, s);
                for (cell, symbol) in all.iter().zip(on_line(*chosen)) {
                    let hit = PrefHit::Picture(at.key, index_of(&Symbol::ALL, symbol));
                    self.draw_symbol(canvas, symbol, *cell, 0.11, symbol == *chosen, view.over(hit), view.held(hit), palette, s);
                }
                if let Some(more) = all.last() {
                    self.draw_more(canvas, *more, view.over(hit), view.held(hit), palette, s);
                }
            }
            Control::Tints(tint) => self.draw_well(canvas, *tint, at.control, view.over(hit), view.held(hit), palette, s),
            Control::Text => {
                let own = if at.key == Key::Homepage { view.homepage } else { &view.page.title };
                let shown = TextField::new(own, 2048);
                let field = view.field.filter(|(key, _)| *key == at.key).map(|(_, field)| field);
                let look = TextInputLook { focused: field.is_some(), radius_dip: ROUND, ..TextInputLook::default() };
                draw_text_input(canvas, &mut self.text, at.control, field.unwrap_or(&shown), "", look, &written_palette(palette), s);
            }
            Control::Update { .. } => {}
        }
    }

    /// A control of the list that ends the page: of a line, or the list's own order and filter.
    #[allow(clippy::too_many_arguments)]
    fn draw_list_control(&mut self, canvas: &mut Canvas<'_>, view: &PrefsView<'_>, list: &List, key: Key, control: RectF, palette: &Palette, s: f32) {
        let Some(row) = list.row(key, view.strings) else {
            return;
        };
        let hit = PrefHit::Control(key);
        // While lines are chosen, what is in them waits.
        let waits = view.state.choosing && matches!(key, Key::Line(_));
        match &row.control {
            Control::Toggle(on) => draw_switch(canvas, control, *on, waits, view.over(hit), palette, s),
            Control::Choice(..) => self.draw_popup(canvas, control, control_text(&row), false, waits, view.over(hit), view.held(hit), palette, s),
            Control::Button(caption) => self.draw_push(canvas, control, caption, Typography::BODY, view.over(hit), view.held(hit), waits, palette, s),
            Control::Info(value) => self.text.draw_text_right(canvas, value, control, FontFace::Regular, (Typography::BODY * s).round(), palette.secondary),
            _ => {}
        }
    }

    /// A push button, with its words `size` DIPs tall.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_push(&mut self, canvas: &mut Canvas<'_>, rect: RectF, caption: &str, size: f32, over: bool, held: bool, off: bool, palette: &Palette, s: f32) {
        let (fill, ink) = button_ink(palette, false, off, over, held);
        canvas.fill_rounded_rect(rect, (ROUND * s).round(), fill);
        self.text.draw_text_centered(canvas, caption, rect, FontFace::Regular, (size * s).round(), ink);
    }

    /// The button of a menu of choices, with what is chosen; `marked` leaves room for a symbol before
    /// it.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_popup(&mut self, canvas: &mut Canvas<'_>, rect: RectF, caption: &str, marked: bool, off: bool, over: bool, held: bool, palette: &Palette, s: f32) {
        let (fill, ink) = button_ink(palette, false, off, over && !off, held);
        canvas.fill_rounded_rect(rect, (ROUND * s).round(), fill);
        let before = if marked { 12.0 + GLYPH_ROOM } else { 12.0 };
        let words = RectF::new(rect.x + before * s, rect.y, rect.width - (before + 22.0) * s, rect.height);
        // A folder inside another is so in the menu; here it goes by its name alone.
        self.text.draw_text_in_rect(canvas, caption.trim_start(), words, FontFace::Regular, (Typography::BODY * s).round(), ink);
        let (x, y) = (rect.right() - 15.0 * s, rect.center_y() + 0.5 * s);
        for side in [-1.0, 1.0] {
            super::marks::stroke(canvas, (x + 4.0 * side * s, y - 2.0 * s), (x, y + 2.0 * s), 1.4 * s, with_alpha(ink, 0.8));
        }
    }

    /// The layouts of the tabs, each as a little window.
    #[allow(clippy::too_many_arguments)]
    fn draw_pictures(&mut self, canvas: &mut Canvas<'_>, view: &PrefsView<'_>, at: &RowGeom, control: &Control, names: &[String], chosen: usize, palette: &Palette, s: f32) {
        let px = |v: f32| (v * s).round();
        for (n, (cell, name)) in cells(control, at.control, s).into_iter().zip(names).enumerate() {
            let hit = PrefHit::Picture(at.key, n);
            let radius = px(6.0);
            if n == chosen {
                let ring = px(3.0);
                canvas.fill_rounded_rect(RectF::new(cell.x - ring, cell.y - ring, cell.width + ring * 2.0, cell.height + ring * 2.0), radius + ring, palette.blue);
            }
            // A corner of a window on a desktop of our own.
            let lit = if view.held(hit) { 0.18 } else if view.over(hit) { 0.10 } else { 0.0 };
            let paper = [mix(palette.blue, 0xFF_FFFFFF, 0.18), mix(palette.blue, 0xFF_000000, 0.30)].map(|argb| mix(argb, palette.primary, lit));
            canvas.fill_rounded_gradient(cell, radius, paper[0], paper[1]);
            let (window, page, piece) = if palette.dark { (0xFF_47474B, 0xFF_333336, 0xFF_78787E) } else { (0xFF_ECECEF, 0xFF_FFFFFF, 0xFF_BFBFC5) };
            let (left, top) = (cell.x + px(8.0), cell.y + px(9.0));
            canvas.fill_rounded_rect(RectF::new(left, top, cell.right() - left, cell.bottom() - top), radius, window);
            // It goes on past the picture: only the picture is round there.
            canvas.fill_rect(RectF::new(cell.right() - radius, top, radius, radius), window);
            canvas.fill_rect(RectF::new(left, cell.bottom() - radius, radius, radius), window);
            // The page under the bars, or beside the sidebar.
            let (x, y) = [(8.0, 28.0), (8.0, 27.0), (8.0, 19.0), (30.0, 19.0), (8.0, 28.0)][n.min(4)];
            let under = RectF::new(cell.x + px(x), cell.y + px(y), cell.right() - cell.x - px(x), cell.bottom() - cell.y - px(y));
            canvas.fill_rounded_rect(under, radius, page);
            canvas.fill_rect(RectF::new(under.x, under.y, under.width, under.height - radius), page);
            canvas.fill_rect(RectF::new(under.x, under.bottom() - radius, radius, radius), page);
            let mut bar = |x: f32, y: f32, w: f32, h: f32, argb: u32| {
                canvas.fill_rounded_rect(RectF::new(cell.x + px(x), cell.y + px(y), px(w), px(h)), px(h) * 0.5, argb);
            };
            let accent = palette.blue;
            match n {
                // The tabs on top, and the address all the way under them.
                0 => {
                    bar(26.0, 11.0, 18.0, 5.0, accent);
                    bar(46.0, 11.0, 14.0, 5.0, piece);
                    bar(12.0, 20.0, 54.0, 5.0, piece);
                }
                // The address over the tabs, on lines apart.
                1 => {
                    bar(29.0, 12.0, 28.0, 4.0, piece);
                    bar(12.0, 20.0, 26.0, 4.0, accent);
                    bar(41.0, 20.0, 26.0, 4.0, piece);
                }
                // All on one line.
                2 => {
                    bar(26.0, 12.0, 20.0, 4.0, accent);
                    bar(48.0, 12.0, 9.0, 4.0, piece);
                    bar(59.0, 12.0, 9.0, 4.0, piece);
                }
                // Down the sidebar.
                3 => {
                    bar(35.0, 12.0, 28.0, 4.0, piece);
                    bar(12.0, 21.0, 14.0, 4.0, accent);
                    bar(12.0, 28.0, 14.0, 4.0, piece);
                    bar(12.0, 35.0, 14.0, 4.0, piece);
                }
                // Drops: each a round of its own.
                _ => {
                    bar(29.0, 12.0, 28.0, 4.0, piece);
                    for (n, x) in [27.0, 34.0, 41.0, 48.0, 55.0].into_iter().enumerate() {
                        bar(x, 20.0, 5.0, 5.0, if n == 0 { accent } else { piece });
                    }
                }
            }
            for (n, w) in [30.0, 22.0].into_iter().enumerate() {
                bar(x + 5.0, y + 5.0 + n as f32 * 6.0, w, 2.0, with_alpha(piece, 0.6));
            }
            let words = RectF::new(cell.x - px(11.0), cell.y + px(53.0), cell.width + px(22.0), px(18.0));
            self.text.draw_text_centered(canvas, name, words, FontFace::Regular, px(Typography::BODY), with_alpha(palette.primary, 0.92));
        }
    }

    /// The row of Sonari itself: its icon, how it stands with newer versions, how much of one came
    /// and the button for what comes next.
    #[allow(clippy::too_many_arguments)]
    fn draw_update(
        &mut self,
        canvas: &mut Canvas<'_>,
        row: &Row,
        rect: RectF,
        button: RectF,
        icon: Option<&shell_core::IconBitmap>,
        over: bool,
        palette: &Palette,
        s: f32,
    ) {
        let Control::Update { detail, progress, caption, main } = &row.control else {
            return;
        };
        let side = (UPDATE_ICON * s).round();
        let icon_rect = RectF::new((rect.x + 16.0 * s).round(), (rect.center_y() - side * 0.5).round(), side, side);
        if let Some(icon) = icon {
            canvas.blit_bitmap(icon, icon_rect, 1.0);
        }
        let x = icon_rect.right() + 14.0 * s;
        let end = if caption.is_empty() { rect.right() - 16.0 * s } else { button.x - 14.0 * s };
        let wide = (end - x).max(4.0);
        let body = (Typography::BODY * s).round();
        let small = (Typography::FOOTNOTE * s).round();
        let line_h = (18.0 * s).round();
        let bar_h = (4.0 * s).round().max(2.0);
        // The lines there are, one under the other, in the middle of the row.
        let gap = (if progress.is_some() { 6.0 } else { 2.0 } * s).round();
        let mut tall = line_h;
        if progress.is_some() {
            tall += gap + bar_h;
        }
        if !detail.is_empty() {
            tall += gap + line_h;
        }
        let mut y = (rect.center_y() - tall * 0.5).round();
        self.text.draw_text_in_rect(canvas, &row.label, RectF::new(x, y, wide, line_h), FontFace::Semibold, body, palette.primary);
        y += line_h + gap;
        if let Some(progress) = progress {
            let rail = RectF::new(x, y, wide, bar_h);
            canvas.fill_rounded_rect(rail, bar_h * 0.5, palette.track);
            let done = (wide * progress).round();
            if done >= 1.0 {
                canvas.fill_rounded_rect(RectF::new(x, y, done.max(bar_h), bar_h), bar_h * 0.5, palette.blue);
            }
            y += bar_h + gap;
        }
        if !detail.is_empty() {
            self.text.draw_text_in_rect(canvas, detail, RectF::new(x, y, wide, line_h), FontFace::Regular, small, palette.secondary);
        }
        if caption.is_empty() {
            return;
        }
        if *main {
            let fill = if over { super::scene::mix(palette.blue, 0xFF_FFFFFF, 0.14) } else { palette.blue };
            canvas.fill_rounded_rect(button, (button.height * 0.5).round(), fill);
            self.text.draw_text_centered(canvas, caption, button, FontFace::Semibold, body, 0xFF_FFFFFF);
        } else {
            canvas.fill_rounded_rect(button, (button.height * 0.5).round(), with_alpha(palette.primary, if over { 0.13 } else { 0.08 }));
            self.text.draw_text_centered(canvas, caption, button, FontFace::Regular, body, palette.primary);
        }
    }
}

/// A switch: a round piece at the end of its track that says how it is.
fn draw_switch(canvas: &mut Canvas<'_>, rect: RectF, on: bool, off: bool, over: bool, palette: &Palette, s: f32) {
    let faded = if off { 0.4 } else { 1.0 };
    let radius = rect.height * 0.5;
    if on {
        let fill = if over && !off { palette.blue_hover } else { palette.blue };
        canvas.fill_rounded_rect(rect, radius, with_alpha(fill, faded));
    } else {
        canvas.fill_rounded_rect(rect, radius, with_alpha(palette.primary, if over && !off { 0.20 } else { 0.14 } * faded));
        let rim = with_alpha(palette.primary, 0.16 * faded);
        canvas.stroke_rounded_rect_specular(rect, radius, rim, rim);
    }
    let x = if on { rect.right() - radius } else { rect.x + radius };
    let knob = radius - if on { 3.0 } else { 4.0 } * s;
    let ink = match (on, palette.dark) {
        (true, _) => 0xFF_FFFFFF,
        (false, true) => 0xFF_C9CCCC,
        (false, false) => 0xFF_6E7272,
    };
    canvas.fill_circle(x, rect.center_y(), knob, with_alpha(ink, if off { 0.6 } else { 1.0 }));
}
