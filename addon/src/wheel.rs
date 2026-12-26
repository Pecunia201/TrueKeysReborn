//! The weapon wheel: letting go of Tab takes what the mouse points at, as a left click on it would.
//! The wheel's key stays down for truekeys and the game until that click is through. Pure.

/// Movement (counts) that means something was pointed at.
const POINTED: u64 = 30;
/// How long the click lasts, and the wheel after Tab: truekeys sees the click at its next step
/// (33 ms) and presses the game's action for tap_ms (120).
pub const CLICK_MS: u64 = 60;
const STAY_MS: u64 = 190;

#[derive(Default)]
pub struct Wheel {
    tab: bool,
    /// Movement when the wheel opened, or at the last thing done with it.
    from: Option<u64>,
    scrolled: u64,
    until: u64,
}

#[derive(Clone, Copy, Default)]
pub struct Now {
    pub tab: bool,
    /// The wheel is up.
    pub open: bool,
    /// A click: it took (or used) something itself, so letting go must not do it again (that would
    /// put it away).
    pub click: bool,
    /// Another item of the slot by key: to be taken.
    pub cycle: bool,
    /// Movement and scroll notches so far, ever growing.
    pub travel: u64,
    pub notches: u64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Out {
    /// The wheel's key is down.
    pub key: bool,
    /// Click now.
    pub click: bool,
    /// The mouse must rest: the click is under way.
    pub rest: bool,
}

impl Wheel {
    pub fn update(&mut self, n: Now, now: u64) -> Out {
        let was = std::mem::replace(&mut self.tab, n.tab);
        if now < self.until {
            return Out { key: true, click: false, rest: true };
        }
        if n.tab {
            if !was || n.click || self.from.is_none() {
                self.from = (n.open || self.from.is_some()).then_some(n.travel);
                self.scrolled = n.notches;
            }
            if !was {
                self.from = None;
            } else if n.cycle && self.from.is_some() {
                self.from = Some(n.travel.saturating_sub(POINTED));
            }
            return Out { key: true, ..Out::default() };
        }
        let picked = self.from.take().is_some_and(|f| n.travel - f >= POINTED || n.notches != self.scrolled);
        if was && picked && n.open {
            self.until = now + STAY_MS;
            return Out { key: true, click: true, rest: true };
        }
        Out::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const TAB: Now = Now { tab: true, open: true, click: false, cycle: false, travel: 500, notches: 3 };

    /// Tab down at 0, the wheel up at 200.
    fn opened() -> Wheel {
        let mut w = Wheel::default();
        for t in 0..60 {
            assert_eq!(w.update(Now { open: t > 25, ..TAB }, 1000 + t * 8), Out { key: true, ..Out::default() });
        }
        w
    }

    #[test]
    fn letting_go_over_an_item_clicks_it_and_then_closes() {
        let mut w = opened();
        w.update(Now { travel: 700, ..TAB }, 2000);
        let up = Now { tab: false, travel: 700, ..TAB };
        assert_eq!(w.update(up, 2008), Out { key: true, click: true, rest: true });
        assert_eq!(w.update(up, 2100), Out { key: true, click: false, rest: true });
        assert_eq!(w.update(up, 2200), Out::default());
        assert_eq!(w.update(up, 2300), Out::default());
    }

    #[test]
    fn nothing_pointed_at_or_clicked_already_only_closes() {
        assert_eq!(opened().update(Now { tab: false, travel: 510, ..TAB }, 2000), Out::default());
        let mut w = opened();
        w.update(Now { travel: 900, ..TAB }, 2000);
        w.update(Now { travel: 900, click: true, ..TAB }, 2008);
        w.update(Now { travel: 905, ..TAB }, 2016);
        assert_eq!(w.update(Now { tab: false, travel: 905, ..TAB }, 2100), Out::default());
    }

    #[test]
    fn a_tap_on_tab_is_untouched_however_the_mouse_moves() {
        let mut w = Wheel::default();
        for t in 0..10 {
            w.update(Now { open: false, travel: 500 + 50 * t, ..TAB }, 1000 + t * 8);
        }
        assert_eq!(w.update(Now { tab: false, open: false, travel: 2000, ..TAB }, 1090), Out::default());
    }

    #[test]
    fn another_item_of_the_slot_counts_without_moving() {
        for n in [Now { cycle: true, ..TAB }, Now { notches: 4, ..TAB }] {
            let mut w = opened();
            w.update(n, 2000);
            assert!(w.update(Now { tab: false, cycle: false, ..n }, 2100).click);
        }
    }
}
