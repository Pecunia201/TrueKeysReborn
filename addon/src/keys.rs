//! Which menu the held keys have open. Pure, tested on its own.

use crate::steps::Mode;

/// The keys as they are now (all false while the game's window is not in front).
#[derive(Clone, Copy, Default)]
pub struct Held {
    pub q: bool,
    pub alt: bool,
    pub tab: bool,
    pub right_button: bool,
}

/// truekeys' hold_ms: a shorter Q is a tap (cover).
const Q_HOLD_MS: u64 = 220;
const ALT_HOLD_MS: u64 = 220; // a shorter one is a tap: the minimap

#[derive(Default)]
pub struct Keys {
    q_since: Option<u64>,
    alt_since: Option<u64>,
    mode: Option<Mode>,
}

impl Keys {
    /// `radio_open`: whether the radio menu is up; None = can't tell (another Darner version), then
    /// it goes by how long Q is held.
    pub fn update(&mut self, h: Held, radio_open: Option<bool>, now: u64) -> Option<Mode> {
        // Not with the weapon wheel (Tab): the mouse picks from it.
        // Not a Q pressed while aiming: that is cover. The right button pressed later is the
        // radio menu's own (its left rail), so an open menu stays open.
        let q = h.q && !h.tab && (!h.right_button || self.mode == Some(Mode::Radio));
        let alt = h.alt && !h.tab;
        self.q_since = q.then(|| self.q_since.unwrap_or(now));
        self.alt_since = alt.then(|| self.alt_since.unwrap_or(now));
        let past = |since: Option<u64>, ms: u64| since.is_some_and(|t| now.saturating_sub(t) >= ms);
        // Alt first: with it held, Q steps through the characters.
        self.mode = if alt {
            past(self.alt_since, ALT_HOLD_MS).then_some(Mode::Switch)
        } else {
            let open = match radio_open {
                Some(open) => h.q && open,
                None => past(self.q_since, Q_HOLD_MS),
            };
            open.then_some(Mode::Radio)
        };
        self.mode
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const Q: Held = Held { q: true, alt: false, tab: false, right_button: false };

    #[test]
    fn q_does_nothing_until_the_radio_is_really_open() {
        let mut k = Keys::default();
        assert!((0..200).all(|i| k.update(Q, Some(false), 1000 + i * 20).is_none()), "no headphones");
        assert_eq!(k.update(Q, Some(true), 6000), Some(Mode::Radio));
        assert_eq!(k.update(Held::default(), Some(true), 6010), None, "closing");
    }

    #[test]
    fn without_a_way_to_tell_q_counts_once_held() {
        let mut k = Keys::default();
        assert_eq!(k.update(Q, None, 1000), None);
        assert_eq!(k.update(Q, None, 1230), Some(Mode::Radio));
        assert_eq!(k.update(Held { right_button: true, ..Q }, None, 1300), Some(Mode::Radio));
        assert_eq!(k.update(Held::default(), None, 1400), None);
        for h in [Held { right_button: true, ..Q }, Held { tab: true, ..Q }] {
            let mut k = Keys::default();
            assert!((0..50).all(|i| k.update(h, None, 1000 + i * 20).is_none()));
        }
    }

    #[test]
    fn alt_wins_over_q() {
        let mut k = Keys::default();
        let h = Held { alt: true, ..Q };
        k.update(h, Some(true), 1000);
        assert_eq!(k.update(h, Some(true), 1230), Some(Mode::Switch));
    }
}
