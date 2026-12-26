//! The phone's camera: the right mouse button and Backspace go back, as Ctrl does. Pure, tested on its own.

/// Menus opening make the game read nearly everything for a moment: the camera lasts longer.
const SETTLE_MS: u64 = 250;

#[derive(Default)]
pub struct Camera {
    since: Option<u64>,
    was: bool,
    keep: bool,
}

impl Camera {
    /// `open` = the game reads what it does with the camera up. Returns whether to go back now, and
    /// whether the button is kept from the game (until let go).
    pub fn update(&mut self, open: bool, right: bool, now: u64) -> (bool, bool) {
        self.since = open.then(|| self.since.unwrap_or(now));
        let back = right && !self.was && self.since.is_some_and(|t| now.saturating_sub(t) >= SETTLE_MS);
        self.keep = right && (self.keep || back);
        self.was = right;
        (back, self.keep)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_right_click_goes_back_once_and_only_with_the_camera_up() {
        let mut c = Camera::default();
        assert_eq!(c.update(false, true, 1000), (false, false), "aiming");
        assert_eq!(c.update(true, true, 1008), (false, false));
        assert_eq!(c.update(true, true, 1400), (false, false), "held since before");
        assert_eq!(c.update(true, false, 1408), (false, false));
        assert_eq!(c.update(true, true, 1416), (true, true));
        assert_eq!(c.update(false, true, 1500), (false, true), "kept until let go");
        assert_eq!(c.update(false, false, 1508), (false, false));
        assert_eq!(c.update(false, true, 1516), (false, false));
        // A menu opening reads everything for a moment.
        c.update(false, false, 2000);
        c.update(true, false, 2008);
        assert_eq!(c.update(true, true, 2100), (false, false));
    }
}
