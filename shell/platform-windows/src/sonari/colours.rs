//! Comet's colours over Mako's: warm paper and near black, and teal for what stands out.

use mako_ui::tokens::ThemeTokens;

/// What stands out, in light and in dark.
const TEAL: (u32, u32) = (0xFF_21808D, 0xFF_2FB3C0);

#[cfg(not(test))]
mod flag {
    use std::sync::atomic::{AtomicBool, Ordering};

    /// The windows share one Sonari, and one set of settings.
    static ON: AtomicBool = AtomicBool::new(false);

    pub fn get() -> bool {
        ON.load(Ordering::Relaxed)
    }

    pub fn set(on: bool) {
        ON.store(on, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod flag {
    use std::cell::Cell;

    thread_local! {
        /// Of a test alone: others draw at the same time.
        static ON: Cell<bool> = const { Cell::new(false) };
    }

    pub fn get() -> bool {
        ON.get()
    }

    pub fn set(on: bool) {
        ON.set(on);
    }
}

pub(super) use flag::set;

/// `palette` in Comet's colours when they are asked for. An accent of the user's own stays.
pub(super) fn dressed(palette: ThemeTokens, own_accent: bool) -> ThemeTokens {
    if !flag::get() {
        return palette;
    }
    let mut out = if own_accent { palette } else { palette.with_accent(if palette.dark { TEAL.1 } else { TEAL.0 }) };
    if out.dark {
        out.blue_row = 0xFF_1F6E79;
        out.background = 0xFF_202222;
        out.sidebar = 0xFF_191A1A;
        out.card = 0xFF_272A2A;
        out.control = 0xFF_343838;
        out.control_hover = 0xFF_3F4444;
        out.control_pressed = 0xFF_4A5050;
        out.separator = 0xFF_343838;
        out.row_alt = 0xFF_242727;
    } else {
        out.background = 0xFF_FCFCF9;
        out.sidebar = 0xFF_F3F3EE;
        out.card = 0xFF_F5F5F0;
        out.control_hover = 0xFF_EBEBE5;
        out.control_pressed = 0xFF_E0E0D9;
        out.separator = 0xFF_E5E5DF;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_when_asked_for() {
        let plain = ThemeTokens::new(true);
        assert_eq!(dressed(plain, false).background, plain.background);
        set(true);
        let (dark, own) = (dressed(plain, false), dressed(plain, true));
        assert_ne!(dark.background, plain.background);
        assert_ne!(dark.blue, plain.blue);
        assert_eq!(own.blue, plain.blue);
        set(false);
    }
}
