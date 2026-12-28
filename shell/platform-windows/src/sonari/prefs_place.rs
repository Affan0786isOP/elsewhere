//! Where everything of the settings' window goes: the bar with the field that searches them, the
//! column of the sections, which is their marks alone in a narrow window, and beside it the page,
//! whose rows are on cards under one another. How it all looks is in `prefs_form.rs`.

use mako_ui::geom::RectF;
use mako_ui::text::{FontFace, TextEngine};
use mako_ui::tokens::Typography;
use shell_core::SonariStrings;

use super::dialog::wrap;
use super::prefs::{Control, Key, Pane, Row, control_width};
use super::prefs_form::{CHROME, Ink, PICTURES_TALL, PrefsGeom, RowGeom, SWITCH, Shape};
use super::prefs_list::Room;
use super::prefs_lists::Page;
use super::profile_picks::MARK;

/// The column of the sections, with their names and without, and the window from which it has them.
const NAV: f32 = 240.0;
const RAIL: f32 = 60.0;
pub(super) const NAMED_FROM: f32 = 820.0;
/// A section, which gives way in a low window; what is left around them, and around the line between
/// two parts of them.
const NAV_ROW: (f32, f32) = (20.0, 34.0);
const NAV_IN: f32 = 10.0;
const NAV_PART: f32 = 13.0;
/// The field of the bar, and what the Marbles take of its start.
const SEARCH: (f32, f32) = (480.0, 34.0);
const MARBLES: f32 = 88.0;

/// The page's column, and what is left around it.
const COLUMN: f32 = 680.0;
const MARGIN: f32 = 24.0;
const HEADING: f32 = 34.0;
/// The way back up, and the mark before a heading.
const UP: f32 = 30.0;
const HEAD_MARK: f32 = 28.0;
/// The names of the halves of a page.
const HALF_H: f32 = 30.0;

/// A row, how far in what is on it is, and the row of Sonari itself.
const ROW_H: f32 = 48.0;
const ROW_IN: f32 = 16.0;
const ROW_AIR: f32 = 12.0;
const UPDATE_H: f32 = 84.0;
const CONTROL_H: f32 = 28.0;
const NAME_H: f32 = 18.0;
const NOTE_LINE: f32 = 15.0;
const ROW_MARK: f32 = 26.0;
/// From a name to what is on its line.
const APART: f32 = 12.0;
/// What the chevron of a row that opens a page takes at its end.
const LEAD: f32 = 20.0;
/// How much of a row its control has at the most.
const CONTROL_MOST: f32 = 0.6;
/// What the symbol before a pop-up's words takes.
pub(super) const GLYPH_ROOM: f32 = 20.0;

/// Where everything is of `page`, in a window `area` pixels big at the scale `s`.
pub(super) fn lay_out(text: &mut TextEngine, area: RectF, s: f32, page: &Page, shape: &Shape<'_>, t: &SonariStrings) -> PrefsGeom {
    let mut g = PrefsGeom { scale: s, scrolled: shape.scroll, ..PrefsGeom::default() };
    place_nav(&mut g, area, shape, s);
    place_page(text, &mut g, page, shape, s, t);
    g
}

fn place_nav(g: &mut PrefsGeom, area: RectF, shape: &Shape<'_>, s: f32) {
    let px = |v: f32| (v * s).round();
    g.rail = area.width < px(NAMED_FROM);
    let wide = px(if g.rail { RAIL } else { NAV });
    let chrome = px(CHROME);
    g.nav = RectF::new(area.x, area.y, wide, area.height);

    let (first, last) = match shape.end {
        None => (0.0, 0.0),
        Some(end) if end > 0.0 => (0.0, px(end)),
        Some(_) => (px(MARBLES), 0.0),
    };
    if !g.rail {
        let x = area.x + first.max(px(NAV_IN * 2.0));
        g.title = RectF::new(x, area.y, (area.x + wide - x - px(NAV_IN)).max(0.0), chrome);
    }
    let margin = px(MARGIN);
    let from = (area.x + wide + margin).max(area.x + first + px(8.0));
    let to = area.right() - margin.max(last + px(12.0));
    let field = px(SEARCH.0).min(to - from).max(0.0);
    let middle = area.x + wide + (area.width - wide) * 0.5;
    let x = (middle - field * 0.5).round().clamp(from, (to - field).max(from));
    g.search = RectF::new(x, area.y + ((chrome - px(SEARCH.1)) * 0.5).round(), field, px(SEARCH.1));

    let parts = Pane::ALL.iter().filter(|pane| pane.starts_a_part()).count() as f32;
    let (top, foot) = (area.y + chrome + px(4.0), px(NAV_IN));
    let room = area.bottom() - foot - top - parts * px(NAV_PART);
    let tall = (room / Pane::ALL.len() as f32).floor().clamp(px(NAV_ROW.0), px(NAV_ROW.1));
    let mut y = top;
    for pane in Pane::ALL {
        if pane.starts_a_part() {
            g.breaks.push(RectF::new(area.x + px(NAV_IN * 2.0), (y + px(NAV_PART) * 0.5).floor(), wide - px(NAV_IN * 4.0), s.round().max(1.0)));
            y += px(NAV_PART);
        }
        g.panes.push((pane, RectF::new(area.x + px(NAV_IN), y, wide - px(NAV_IN * 2.0), tall)));
        y += tall;
    }
    // In a very low window there is not room for all: those around the one shown are there, and
    // choosing the last of them brings the next.
    let bottom = area.bottom() - foot;
    let over = y - bottom;
    if over > 0.0 {
        let on = g.panes.iter().find(|(pane, _)| *pane == shape.pane).map_or(top, |(_, rect)| rect.center_y());
        let up = (on - (top + bottom) * 0.5).clamp(0.0, over).round();
        let there = |rect: &mut RectF| {
            rect.y -= up;
            rect.y >= top && rect.bottom() <= bottom + 0.5
        };
        g.panes.retain_mut(|(_, rect)| there(rect));
        g.breaks.retain_mut(there);
    }
    g.content = RectF::new(area.x + wide, area.y + chrome, area.width - wide, (area.height - chrome).max(0.0));
}

fn place_page(text: &mut TextEngine, g: &mut PrefsGeom, page: &Page, shape: &Shape<'_>, s: f32, t: &SonariStrings) {
    let px = |v: f32| (v * s).round();
    let small = px(Typography::FOOTNOTE);
    let content = g.content;
    let column = px(COLUMN).min(content.width - px(MARGIN) * 2.0);
    let left = (content.x + (content.width - column) * 0.5).round();
    let mut y = content.y + px(8.0) - shape.scroll;
    if !shape.searching {
        y = place_heading(text, g, page, shape, (left, column, y), s);
    }
    // The choices of a site are one under another: all as wide as the widest, for their words to
    // start at the same place.
    let of_site = page.groups.iter().flat_map(|group| &group.rows).filter(|row| is_own(row)).map(|row| control_width(text, &row.control, s)).fold(0.0f32, f32::max);
    for group in &page.groups {
        if !group.title.is_empty() {
            g.words.push((group.title.clone(), RectF::new(left + px(4.0), y, column - px(8.0), px(20.0)), Ink::Title));
            y += px(28.0);
        }
        if !group.rows.is_empty() {
            let top = y;
            // Its controls stay under one another, whether or not each row opens a page.
            let lead = if group.rows.iter().any(|row| row.page.is_some()) { px(LEAD) } else { 0.0 };
            for row in &group.rows {
                y = place_row(text, g, row, (left, column, y), lead, of_site, s);
            }
            g.cards.push(RectF::new(left, top, column, y - top));
        }
        if !group.note.is_empty() {
            y += px(8.0);
            for words in wrap(&group.note, column - px(8.0), 5, &mut |t| text.measure_width(t, FontFace::Regular, small)) {
                g.words.push((words, RectF::new(left + px(4.0), y, column - px(8.0), px(NOTE_LINE)), Ink::Note));
                y += px(NOTE_LINE);
            }
        }
        // One with only its name is that of the list under it, and one with nothing says nothing.
        if !group.rows.is_empty() || !group.note.is_empty() {
            y += px(22.0);
        }
    }
    if let Some(list) = &page.list {
        let room = Room { left, column, top: y, view: content, scale: s };
        let list = super::prefs_list::lay_out(text, list, shape.state, shape.undo, t, &room);
        y = list.bottom + px(4.0);
        g.list = Some(list);
    }
    g.height = y + shape.scroll - content.y + px(8.0);
}

/// The name of the page with the way up from it and its mark, what it is about, and its halves.
/// Where what is under them starts.
fn place_heading(text: &mut TextEngine, g: &mut PrefsGeom, page: &Page, shape: &Shape<'_>, (left, column, y): (f32, f32, f32), s: f32) -> f32 {
    let px = |v: f32| (v * s).round();
    let line = RectF::new(left, y, column, px(HEADING));
    let square = |x: f32, side: f32| RectF::new(x, (line.center_y() - side * 0.5).round(), side, side);
    let mut x = left + px(4.0);
    if shape.inside {
        g.up = Some(square(left, px(UP)));
        x = left + px(UP + 10.0);
    }
    if page.mark.is_some() {
        g.mark = Some(square(x, px(HEAD_MARK)));
        x += px(HEAD_MARK + 10.0);
    }
    g.heading = Some(RectF::new(x, line.y, line.right() - x, line.height));
    let mut y = line.bottom() + px(4.0);
    let (body, wide) = (px(Typography::BODY), column - px(8.0));
    for words in wrap(&page.about, wide, 12, &mut |t| text.measure_width(t, FontFace::Regular, body)) {
        g.words.push((words, RectF::new(left + px(4.0), y, wide, px(18.0)), Ink::About));
        y += px(18.0);
    }
    y += px(12.0);
    if !page.halves.is_empty() {
        let widest = page.halves.iter().map(|(name, _)| text.measure_width(name, FontFace::Semibold, body)).fold(0.0f32, f32::max);
        let wide = (widest + px(36.0)).ceil().min((column / page.halves.len() as f32).floor());
        g.halves = (0..page.halves.len()).map(|n| RectF::new(left + n as f32 * wide, y, wide, px(HALF_H))).collect();
        y += px(HALF_H + 16.0);
    }
    y
}

fn is_own(row: &Row) -> bool {
    matches!((row.key, &row.control), (Key::Own(_), Control::Choice(..)))
}

/// One row from `y` down, and where it ends.
fn place_row(text: &mut TextEngine, g: &mut PrefsGeom, row: &Row, (left, column, y): (f32, f32, f32), lead: f32, of_site: f32, s: f32) -> f32 {
    let px = |v: f32| (v * s).round();
    let small = px(Typography::FOOTNOTE);
    let mark = row.mark.as_ref().map(|_| px(ROW_MARK));
    let x = left + px(ROW_IN) + mark.map_or(0.0, |side| side + px(APART));
    let end = left + column - px(ROW_IN) - lead;
    // The pictures are under the row's name; all else is at its end.
    if let Control::Pictures(..) = row.control {
        let label = RectF::new(x, y + px(ROW_AIR), end - x, px(NAME_H));
        let control = RectF::new(x, label.bottom() + px(10.0), control_width(text, &row.control, s).min(end - x).round(), px(PICTURES_TALL));
        let rect = RectF::new(left, y, column, control.bottom() + px(ROW_AIR) - y);
        g.rows.push(RowGeom { key: row.key, rect, control, label, mark: None });
        return rect.bottom();
    }
    let glyph = if row.glyph.is_some() { px(GLYPH_ROOM) } else { 0.0 };
    let wide = if is_own(row) { of_site } else { control_width(text, &row.control, s) + glyph };
    let wide = wide.min(column * CONTROL_MOST).round();
    let words = (end - wide - px(APART) - x).max(4.0);
    let notes = if row.note.is_empty() { Vec::new() } else { wrap(&row.note, words, 4, &mut |t| text.measure_width(t, FontFace::Regular, small)) };
    let words_h = px(NAME_H) + if notes.is_empty() { 0.0 } else { px(1.0) + notes.len() as f32 * px(NOTE_LINE) };
    let tall = match row.control {
        Control::Update { .. } => px(UPDATE_H),
        _ => px(ROW_H).max(words_h + px(ROW_AIR) * 2.0),
    };
    let rect = RectF::new(left, y, column, tall);
    let own_h = match row.control {
        Control::Toggle(_) => px(SWITCH.1),
        Control::Symbols(_) => px(MARK),
        _ => px(CONTROL_H),
    };
    let control = RectF::new((end - wide).round(), (rect.center_y() - own_h * 0.5).round(), wide, own_h);
    let line = (rect.center_y() - words_h * 0.5).round();
    let label = RectF::new(x, line, words, px(NAME_H));
    for (n, note) in notes.into_iter().enumerate() {
        g.words.push((note, RectF::new(x, label.bottom() + px(1.0) + n as f32 * px(NOTE_LINE), words, px(NOTE_LINE)), Ink::Note));
    }
    let mark = mark.map(|side| RectF::new(left + px(ROW_IN), (rect.center_y() - side * 0.5).round(), side, side));
    g.rows.push(RowGeom { key: row.key, rect, control, label, mark });
    rect.bottom()
}

#[cfg(test)]
mod tests {
    use super::super::prefs::PrefHit;
    use super::super::prefs_form::{TALL, WIDTH};
    use super::super::prefs_list::ListState;
    use super::super::prefs_page_tests::{Shot, sample};
    use super::super::prefs_places::Place;
    use super::super::prefs_window::PREFS_MIN;
    use super::super::scene::Scene;
    use super::super::win_buttons::room;
    use super::*;
    use crate::finder_fonts::Win32FontSource;
    use shell_core::Language;
    use shell_core::i18n::sonari_strings_in;
    use shell_core::sonari::settings::WindowButtons;
    use shell_ports::FontSourcePort;

    const LEAST: (f32, f32) = (PREFS_MIN.0 as f32, PREFS_MIN.1 as f32);

    #[test]
    fn the_sections_are_one_under_another_in_every_window_and_their_names_fit() {
        let mut scene = Scene::new(&Win32FontSource.load_ui_fonts());
        let (state, page) = (ListState::default(), Page::default());
        for (w, h) in [(WIDTH, TALL), (1600.0, 1000.0), (NAMED_FROM, LEAST.1), LEAST] {
            for (s, buttons) in [(1.0f32, WindowButtons::Windows), (1.25, WindowButtons::Marbles), (1.5, WindowButtons::Windows), (2.0, WindowButtons::Marbles)] {
                let area = RectF::new(0.0, 0.0, (w * s).round(), (h * s).round());
                let shape = Shape { scroll: 0.0, inside: false, searching: false, state: &state, undo: false, pane: Pane::General, end: Some(room(buttons, true)) };
                let geom = lay_out(&mut scene.text, area, s, &page, &shape, sonari_strings_in(Language::EnUs));
                assert_eq!(geom.rail, w < NAMED_FROM, "{w}");
                assert!(geom.panes.windows(2).all(|two| two[0].1.bottom() <= two[1].1.y), "{w} {h} {s}");
                let last = geom.panes.last().unwrap().1;
                assert!(last.bottom() <= area.bottom(), "{w} {h} {s}: {last:?}");
                assert!(geom.content.x >= geom.nav.right() && geom.search.x >= geom.content.x);
                assert!(geom.search.width >= 300.0 * s && geom.search.bottom() <= geom.content.y);
                assert!(geom.search.right() < area.right() - room(buttons, true) * s, "clear of the window's button");
                for &(pane, rect) in &geom.panes {
                    assert_eq!(geom.hit_on(&page, false, rect.center_x(), rect.center_y()), Some(PrefHit::Pane(pane)));
                }
                assert_eq!(geom.hit_on(&page, false, geom.search.center_x(), geom.search.center_y()), Some(PrefHit::Search));
                assert_eq!(geom.hit_on(&page, false, geom.nav.center_x(), 4.0 * s), None, "the window is taken by its bar");
                for lang in Language::ALL.into_iter().filter(|_| !geom.rail) {
                    for &(pane, rect) in &geom.panes {
                        let label = pane.label(sonari_strings_in(lang));
                        let wide = scene.text.measure_width(label, FontFace::Semibold, (Typography::BODY * s).round());
                        let room = super::super::prefs_form::nav_words(rect, s).width;
                        assert!(wide <= room, "{lang:?} {s} {label}: {wide} in {room}");
                    }
                }
            }
        }
    }

    #[test]
    fn in_a_low_tab_the_sections_about_the_one_shown_are_there_and_the_next_can_be_reached() {
        let mut scene = Scene::new(&Win32FontSource.load_ui_fonts());
        let (state, page) = (ListState::default(), Page::default());
        for s in [1.0f32, 1.5, 2.0] {
            // The page of the least window that browses, beside its sidebar and under its toolbar.
            let area = RectF::new((180.0 * s).round(), (92.0 * s).round(), (380.0 * s).round(), (288.0 * s).round());
            let mut at = |pane: Pane| {
                let shape = Shape { scroll: 0.0, inside: false, searching: false, state: &state, undo: false, pane, end: None };
                lay_out(&mut scene.text, area, s, &page, &shape, sonari_strings_in(Language::EnUs))
            };
            for (n, &pane) in Pane::ALL.iter().enumerate() {
                let geom = at(pane);
                let there: Vec<Pane> = geom.panes.iter().map(|&(pane, _)| pane).collect();
                assert!(there.contains(&pane), "{pane:?} is shown and not among {there:?}");
                assert!(n == 0 || there.contains(&Pane::ALL[n - 1]), "the one before {pane:?}");
                assert!(Pane::ALL.get(n + 1).is_none_or(|next| there.contains(next)), "the one after {pane:?}");
                assert!(geom.panes.iter().all(|(_, rect)| rect.x >= area.x && rect.y >= geom.content.y && rect.bottom() <= area.bottom()));
                assert!(geom.search.x >= geom.content.x && geom.search.right() <= area.right() && geom.search.width >= 200.0 * s);
            }
        }
    }

    #[test]
    fn a_row_has_its_name_and_its_control_apart_and_all_of_a_switch_turns() {
        let mut scene = Scene::new(&Win32FontSource.load_ui_fonts());
        let full = sample(3, 3);
        for lang in Language::ALL {
            let t = sonari_strings_in(lang);
            for (w, h) in [(WIDTH, 4000.0), (LEAST.0, 6000.0)] {
                for pane in Pane::ALL {
                    let (page, geom) = Shot::of(&full, Place::Pane(pane)).placed(&mut scene, t, RectF::new(0.0, 0.0, w, h), 1.0);
                    let rows = page.groups.iter().flat_map(|group| &group.rows);
                    for (n, (row, at)) in rows.zip(&geom.rows).enumerate() {
                        assert!(at.label.width > 60.0 && at.control.right() <= at.rect.right(), "{lang:?} {w} {pane:?} {:?}: {at:?}", row.key);
                        let on_name = geom.hit_on(&page, false, at.label.x + 2.0, at.label.center_y());
                        let on_control = geom.hit_on(&page, false, at.control.center_x(), at.control.center_y());
                        match (&row.page, &row.control) {
                            (Some(_), _) => assert_eq!(on_name, Some(PrefHit::Page(n)), "{pane:?} {:?}", row.key),
                            (None, Control::Toggle(_)) => assert_eq!(on_name, (!row.off).then_some(PrefHit::Control(row.key))),
                            _ => assert_eq!(on_name, None, "{pane:?} {:?}", row.key),
                        }
                        if matches!(row.control, Control::Toggle(_)) {
                            assert_eq!(on_control, (!row.off).then_some(PrefHit::Control(row.key)));
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn what_is_scrolled_under_the_bar_takes_no_click() {
        let mut scene = Scene::new(&Win32FontSource.load_ui_fonts());
        let (full, t) = (sample(3, 3), sonari_strings_in(Language::EnUs));
        let shot = Shot { scroll: 120.0, ..Shot::of(&full, Place::Pane(Pane::Privacy)) };
        let (page, geom) = shot.placed(&mut scene, t, RectF::new(0.0, 0.0, WIDTH, TALL), 1.0);
        assert!(geom.most() > 0.0);
        assert!(geom.rows.iter().any(|row| row.rect.y < geom.content.y));
        let x = geom.content.x + 8.0;
        assert_eq!(geom.hit_on(&page, false, x, geom.content.y - 6.0), None);
    }
}
