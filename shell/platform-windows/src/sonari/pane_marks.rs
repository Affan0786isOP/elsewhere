//! The marks of the settings' sections, drawn here with the strokes of the menus'
//! ([`super::menu_marks`]): light outlines, all of about the same size.
//!
//! Each is laid in a room of [`ROOM`] DIPs a side; its numbers are DIPs from the room's corner.

use std::collections::HashMap;

use mako_ui::canvas::Canvas;

use super::menu_marks::{Drawing, Point, Shape};
use super::prefs::Pane;
use super::toolbar_marks::Frame;

/// The side of a mark's room.
const ROOM: f32 = 32.0;
/// Half the width of its strokes.
const HALF: f32 = 0.74;
const MIDDLE: Point = (16.0, 16.0);

fn puzzle(d: &mut Drawing) {
    // Open on its left side, where a round piece goes in, and out on its right one.
    let piece = Frame { x: 5.6, y: 7.2, w: 17.0, h: 17.6, r: 2.2 };
    let (y, neck, radius) = (16.0, 1.9, 2.9);
    let turn = f32::asin(neck / radius) / std::f32::consts::TAU;
    d.frame(piece, HALF);
    for edge in [piece.x, piece.x + piece.w] {
        d.clear(Shape::Full(Frame { x: edge - 1.4, y: y - neck, w: 2.8, h: neck * 2.0, r: 0.0 }), 0.0);
    }
    for edge in [piece.x, piece.x + piece.w] {
        let middle = (edge + 3.1, y);
        let start = middle.0 - radius * (turn * std::f32::consts::TAU).cos();
        d.lay(Shape::Arc(middle, radius, 0.75 + turn, 1.75 - turn), HALF);
        for y in [y - neck, y + neck] {
            d.path(&[(edge, y), (start, y)], HALF);
        }
    }
}

/// Someone's head and shoulders.
fn person(d: &mut Drawing) {
    d.ring((16.0, 11.6), 4.2, HALF).lay(Shape::Arc((16.0, 25.4), 7.6, 0.75, 1.25), HALF);
    d.path(&[(8.4, 25.4), (23.6, 25.4)], HALF);
}

fn drawing(pane: Pane) -> Drawing {
    let mut d = Drawing::default();
    match pane {
        Pane::General => {
            d.lay(Shape::Cog(MIDDLE, 9.2, 1.15, 8.0), HALF).ring(MIDDLE, 3.4, HALF);
        }
        Pane::Appearance => {
            // Dark on one side.
            d.dot(MIDDLE, 6.4).clear(Shape::Beyond((16.0, 4.0), (16.0, 28.0)), 0.0).ring(MIDDLE, 9.4, HALF);
        }
        Pane::Tabs => {
            d.pair(Frame { x: 11.2, y: 11.2, w: 13.8, h: 13.8, r: 2.5 }, (-4.4, -4.4), 0.9, HALF);
        }
        Pane::AutoFill => {
            // A key, lying down.
            d.ring((10.8, 16.0), 4.9, HALF).dot((9.2, 16.0), 1.15);
            d.path(&[(15.7, 16.0), (26.2, 16.0), (26.2, 20.2)], HALF).path(&[(21.8, 16.0), (21.8, 19.0)], HALF);
        }
        Pane::Search => {
            d.ring((14.6, 14.4), 7.4, HALF).path(&[(20.0, 19.9), (25.2, 25.2)], 1.05);
        }
        Pane::Privacy => {
            // A shield, with a tick on it.
            d.path(&[(16.0, 6.2), (24.2, 9.0), (24.2, 15.6), (22.6, 20.0), (19.8, 23.2), (16.0, 25.8), (12.2, 23.2), (9.4, 20.0), (7.8, 15.6), (7.8, 9.0), (16.0, 6.2)], HALF);
            d.path(&[(12.6, 15.8), (15.2, 18.4), (19.8, 13.0)], HALF);
        }
        Pane::Websites => {
            d.ring(MIDDLE, 9.6, HALF).lay(Shape::Oval(MIDDLE, 4.4, 9.6), 0.62);
            d.path(&[(16.0, 6.4), (16.0, 25.6)], 0.62).path(&[(6.4, 16.0), (25.6, 16.0)], 0.62);
            for y in [11.3, 20.7] {
                d.path(&[(7.9, y), (24.1, y)], 0.62);
            }
        }
        Pane::Profiles => person(&mut d),
        Pane::Downloads => {
            d.path(&[(16.0, 6.6), (16.0, 19.0)], HALF).path(&[(11.2, 14.4), (16.0, 19.2), (20.8, 14.4)], HALF);
            d.path(&[(7.2, 19.8), (7.2, 24.8), (24.8, 24.8), (24.8, 19.8)], HALF);
        }
        Pane::Languages => {
            // What someone says, with an A in it.
            d.frame(Frame { x: 6.4, y: 6.8, w: 19.2, h: 15.4, r: 3.4 }, HALF);
            d.path(&[(10.6, 22.2), (10.6, 26.4), (15.0, 22.2)], HALF);
            d.path(&[(12.7, 18.6), (16.0, 10.2), (19.3, 18.6)], HALF).path(&[(13.9, 15.8), (18.1, 15.8)], HALF);
        }
        Pane::Accessibility => {
            // Someone with the arms out, in a ring.
            d.ring(MIDDLE, 9.6, HALF).dot((16.0, 11.2), 1.35).path(&[(11.4, 14.2), (16.0, 15.0), (20.6, 14.2)], HALF);
            d.path(&[(16.0, 15.0), (16.0, 17.8), (13.6, 21.8)], HALF).path(&[(16.0, 17.8), (18.4, 21.8)], HALF);
        }
        Pane::Performance => {
            // A dial with its needle well up.
            d.lay(Shape::Arc((16.0, 18.4), 9.4, 0.70, 1.30), HALF).path(&[(16.0, 18.4), (20.4, 12.8)], HALF).dot((16.0, 18.4), 1.5);
        }
        Pane::Extensions => puzzle(&mut d),
        Pane::Apps => {
            // Four icons, one of them the last to come.
            for (x, y) in [(7.0, 7.0), (17.4, 7.0), (7.0, 17.4)] {
                d.frame(Frame { x, y, w: 7.6, h: 7.6, r: 2.2 }, HALF);
            }
            d.path(&[(21.2, 17.8), (21.2, 24.6)], HALF).path(&[(17.8, 21.2), (24.6, 21.2)], HALF);
        }
        Pane::Advanced => {
            for (middle, radius) in [((11.6, 12.6), 6.0), ((22.6, 20.4), 4.6)] {
                d.lay(Shape::Cog(middle, radius, radius * 0.135, 8.0), HALF).ring(middle, radius * 0.36, 0.66);
            }
        }
        Pane::About => {
            d.ring(MIDDLE, 9.6, HALF).dot((16.0, 11.4), 1.15).path(&[(14.4, 14.9), (16.2, 14.9), (16.2, 20.9)], HALF).path(&[(14.0, 20.9), (18.4, 20.9)], HALF);
        }
    }
    d
}

/// The most marks kept drawn: those of a window at a scale are far fewer.
const MOST_KEPT: usize = 160;

/// The marks drawn so far, each kept with the scale it was drawn at.
#[derive(Default)]
pub(super) struct PaneMarks {
    drawn: HashMap<(Pane, u32), Vec<u8>>,
}

impl PaneMarks {
    /// The mark of `pane` with the middle of its room at `(cx, cy)`.
    pub(super) fn draw(&mut self, canvas: &mut Canvas<'_>, pane: Pane, (cx, cy): Point, argb: u32, s: f32) {
        // The window went from a screen of one scale to another's a few times.
        if self.drawn.len() > MOST_KEPT {
            self.drawn.clear();
        }
        let side = (ROOM * s).ceil().max(1.0) as usize;
        let mask = self.drawn.entry((pane, s.to_bits())).or_insert_with(|| drawing(pane).cover(side, s, (0.0, 0.0), 0.0));
        let corner = |middle: f32| (middle - side as f32 * 0.5).round() as i32;
        canvas.blit_alpha_mask(mask, side, side, corner(cx), corner(cy), argb);
    }
}
