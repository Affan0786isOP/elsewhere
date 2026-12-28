//! Settings and Customize in the Start Page's top right corner: out of sight until the pointer touches
//! the page's edge there, and gone again once it leaves them.

use mako_ui::geom::RectF;
use shell_core::GlassProfile;

use super::pages::PageHit;
use super::{Damage, SonariApp, Surface};

/// How near the page's edge touches it, and how far along it from the corner, in DIPs.
const TOUCH: f32 = 14.0;
const ALONG: (f32, f32) = (210.0, 130.0);
/// How far from the buttons the pointer may go with them still there.
const NEAR: f32 = 22.0;
/// How long they take to come or go, in seconds.
const TAKES: f32 = 0.22;

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Corner {
    out: bool,
    t: f32,
}

/// What the page draws them with: how much of them there is, and the glass they are of.
#[derive(Clone, Copy)]
pub(super) struct Shown {
    pub much: f32,
    pub glass: GlassProfile,
}

impl Corner {
    /// The pointer is at `(x, y)` on `page`, whose two buttons are in `buttons`. True when they are
    /// to come or go.
    fn pointed(&mut self, (x, y): (f32, f32), page: RectF, buttons: RectF, s: f32) -> bool {
        let there = buttons.width > 0.0 && page.contains(x, y);
        let (right, top) = (page.right() - x, y - page.y);
        let touches = top <= TOUCH * s && right <= ALONG.0 * s || right <= TOUCH * s && top <= ALONG.1 * s;
        let by = NEAR * s;
        let near = RectF::new(buttons.x - by, page.y, page.right() - buttons.x + by, buttons.bottom() + by - page.y).contains(x, y);
        let out = there && (touches || self.out && near);
        std::mem::replace(&mut self.out, out) != out
    }

    pub(super) fn is_out(&self) -> bool {
        self.out
    }

    fn goal(&self) -> f32 {
        if self.out { 1.0 } else { 0.0 }
    }

    pub(super) fn moving(&self) -> bool {
        self.t != self.goal()
    }

    fn step(&mut self, dt: f32, reduced: bool) {
        let by = if reduced { 1.0 } else { dt / TAKES };
        self.t = if self.out { (self.t + by).min(1.0) } else { (self.t - by).max(0.0) };
    }

    /// How much of them is seen.
    fn much(&self) -> f32 {
        self.t * self.t * (3.0 - 2.0 * self.t)
    }
}

impl SonariApp {
    /// The pointer went to `(x, y)`, or away from the page with a place that is none.
    pub(super) fn corner_hover(&mut self, x: f32, y: f32) {
        let start = self.surfaces.start.as_ref().filter(|_| self.surface() == Surface::Start);
        let buttons = start.map_or(RectF::default(), |(_, geom)| geom.corner());
        if self.corner.pointed((x, y), self.layout.page, buttons, self.scale) {
            self.damage.mark(Damage::Redraw);
        }
    }

    /// Whether `hit` can be pressed: what is not seen cannot.
    pub(super) fn is_seen(&self, hit: PageHit) -> bool {
        self.corner.is_out() || !matches!(hit, PageHit::StartSettings | PageHit::StartCustomize)
    }

    pub(super) fn corner_shown(&self) -> Option<Shown> {
        let much = self.corner.much();
        (much > 0.0).then_some(Shown { much, glass: self.appearance.glass })
    }

    pub(super) fn step_corner(&mut self, dt: f32) {
        if self.corner.moving() {
            let reduced = self.reduced_motion();
            self.corner.step(dt, reduced);
            self.damage.mark(Damage::Redraw);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_come_when_the_edge_is_touched_and_go_when_left() {
        let page = RectF::new(0.0, 85.0, 1200.0, 700.0);
        let buttons = RectF::new(1006.0, 101.0, 170.0, 30.0);
        let mut corner = Corner::default();
        let mut at = |x: f32, y: f32| {
            corner.pointed((x, y), page, buttons, 1.0);
            corner.is_out()
        };
        assert!(!at(1100.0, 115.0), "over where they would be, with no edge touched");
        assert!(!at(600.0, 86.0) && !at(1199.0, 500.0), "the edges far from the corner");
        assert!(!at(1100.0, 70.0), "the toolbar");
        assert!(at(1199.0, 140.0) && at(1100.0, 115.0), "touched, and then on them");
        assert!(!at(1100.0, 300.0), "left");
        assert!(at(1100.0, 86.0) && !at(-1.0, -1.0), "from the top, and out of the window");
    }

    #[test]
    fn they_fade_all_the_way() {
        let mut corner = Corner { out: true, t: 0.0 };
        for _ in 0..30 {
            corner.step(1.0 / 60.0, false);
        }
        assert!(!corner.moving() && corner.much() == 1.0);
        corner.out = false;
        corner.step(0.0, true);
        assert!(!corner.moving() && corner.much() == 0.0);
    }
}
