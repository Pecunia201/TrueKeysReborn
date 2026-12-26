//! A phone call coming in: until it is answered, the left mouse button answers and the right one
//! declines. The game reads the same actions while it rings and while it is talked on, so what tells
//! them apart is whether anything answered yet. Pure, tested on its own.

/// What the game reads and which keys are down, now.
#[derive(Clone, Copy, Default)]
pub struct Now {
    /// PHONE_NOTIFICATION_REJECT is read, and not the phone's own menu: a call.
    pub call: bool,
    /// The phone is out and browsed.
    pub browsing: bool,
    /// The player walks or drives as usual (attack is read).
    pub playing: bool,
    pub left: bool,
    pub right: bool,
    /// N, Up or Backspace: answered or declined by hand.
    pub key: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Press {
    Answer,
    Decline,
}

/// Menus opening make the game read nearly everything for a moment: a call lasts longer.
const SETTLE_MS: u64 = 300;
/// A call that starts this soon after browsing the phone is the player's own.
const OUTGOING_MS: u64 = 4000;
const RING_MS: u64 = 60_000;

#[derive(Default)]
pub struct Call {
    since: Option<u64>,
    over_since: Option<u64>,
    browsed: Option<u64>,
    /// In a call, and it still rings.
    ringing: bool,
    in_call: bool,
    /// Buttons kept from the game until they are let go.
    keep: [bool; 2],
    was: [bool; 2],
}

impl Call {
    /// Returns the press to make, if any, and which mouse buttons (left, right) the game must not see.
    pub fn update(&mut self, n: Now, now: u64) -> (Option<Press>, [bool; 2]) {
        if n.browsing {
            self.browsed = Some(now);
        }
        if n.call {
            self.over_since = None;
            let since = *self.since.get_or_insert(now);
            if !self.in_call && now.saturating_sub(since) >= SETTLE_MS {
                self.in_call = true;
                self.ringing = !self.browsed.is_some_and(|t| since.saturating_sub(t) < OUTGOING_MS);
            }
        } else {
            self.since = None;
            // Over once the player plays on without it; a pause menu in between is no end.
            if n.playing {
                let t = *self.over_since.get_or_insert(now);
                if now.saturating_sub(t) >= SETTLE_MS {
                    (self.in_call, self.ringing) = (false, false);
                }
            }
        }
        if n.key && n.call && self.in_call || self.since.is_some_and(|t| now.saturating_sub(t) > RING_MS) {
            self.ringing = false;
        }
        let down = [n.left, n.right];
        let mut press = None;
        for i in 0..2 {
            if !down[i] {
                self.keep[i] = false;
            } else if !self.was[i] && n.call && self.ringing {
                self.keep[i] = true;
                self.ringing = false;
                press = Some(if i == 0 { Press::Answer } else { Press::Decline });
            }
        }
        self.was = down;
        (press, self.keep)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const PLAY: Now = Now { call: false, browsing: false, playing: true, left: false, right: false, key: false };
    const CALL: Now = Now { call: true, ..PLAY };
    const NONE: (Option<Press>, [bool; 2]) = (None, [false; 2]);

    fn run(c: &mut Call, n: Now, from: u64, to: u64) {
        for t in (from..to).step_by(10) {
            assert_eq!(c.update(n, t), NONE);
        }
    }

    #[test]
    fn left_answers_right_declines_and_the_game_never_sees_that_click() {
        for (n, press, keep) in [
            (Now { left: true, ..CALL }, Press::Answer, [true, false]),
            (Now { right: true, ..CALL }, Press::Decline, [false, true]),
        ] {
            let mut c = Call::default();
            run(&mut c, PLAY, 0, 1000);
            run(&mut c, CALL, 1000, 3000);
            assert_eq!(c.update(n, 3000), (Some(press), keep));
            assert_eq!(c.update(n, 3010), (None, keep), "one press per click");
            run(&mut c, CALL, 3020, 4000);
            assert_eq!(c.update(n, 4000), NONE, "talking: the buttons shoot and aim again");
        }
    }

    #[test]
    fn a_button_already_held_stays_the_games() {
        let mut c = Call::default();
        let aim = Now { right: true, ..CALL };
        run(&mut c, Now { right: true, ..PLAY }, 0, 1000);
        run(&mut c, aim, 1000, 3000);
        run(&mut c, CALL, 3000, 3100);
        assert_eq!(c.update(aim, 3100).0, Some(Press::Decline));
    }

    #[test]
    fn answered_by_key_or_called_by_the_player_the_mouse_is_the_games() {
        let mut c = Call::default();
        run(&mut c, CALL, 0, 1000);
        run(&mut c, Now { key: true, ..CALL }, 1000, 1100);
        run(&mut c, Now { left: true, ..CALL }, 1100, 1200);
        let mut c = Call::default();
        run(&mut c, Now { browsing: true, playing: false, ..PLAY }, 0, 1000);
        run(&mut c, CALL, 2000, 3000);
        run(&mut c, Now { right: true, ..CALL }, 3000, 3100);
    }

    #[test]
    fn a_menu_flicker_is_no_call_and_a_pause_does_not_ring_again() {
        let mut c = Call::default();
        run(&mut c, CALL, 0, 100);
        run(&mut c, Now { left: true, ..PLAY }, 100, 200);
        let mut c = Call::default();
        run(&mut c, CALL, 0, 1000);
        assert_eq!(c.update(Now { left: true, ..CALL }, 1000).0, Some(Press::Answer));
        run(&mut c, Now { playing: false, ..PLAY }, 1010, 5000);
        run(&mut c, CALL, 5000, 6000);
        run(&mut c, Now { left: true, ..CALL }, 6000, 6100);
        run(&mut c, PLAY, 6100, 7000);
        run(&mut c, CALL, 7000, 8000);
        assert_eq!(c.update(Now { left: true, ..CALL }, 8000).0, Some(Press::Answer), "the next call");
    }
}
