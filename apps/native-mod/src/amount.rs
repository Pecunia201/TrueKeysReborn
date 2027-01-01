//! An amount typed at a cash machine: the number keys, the top row's or the number pad's. The amount is the title's to
//! change, so the typed one is gone to as a hand would with the arrows: the stick is pushed until the page shows it. So
//! it is never one the title does not allow: at its least or most it stops there. A 0 first is no number.
//!
//! The page is read each frame ([`larp_hle::mouselook::phone::machine_amount`]); held, the title goes faster and faster,
//! so near the typed amount the stick is let go, and the rest is pushed one by one.

use std::sync::{Mutex, PoisonError};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

/// More digits typed within this long (ms) are the same number, and it is gone to this long after the last.
const SAME_MS: u64 = 1500;
const WAIT_MS: u64 = 350;
const MOST_DIGITS: u32 = 9;
/// One push, and the rest after any.
const PUSH_MS: u64 = 60;
const REST_MS: u64 = 110;
/// Pushed this long without a change: the title's least or most.
const STUCK_MS: u64 = 900;
/// Let go when what is left is gone over in this long.
const AHEAD_MS: f32 = 120.0;
/// Never longer than this.
const MOST_MS: u64 = 30_000;

#[derive(Default)]
struct Typed {
    number: i64,
    at: u64,
}

impl Typed {
    /// A digit is typed. The number now, if it is one.
    fn digit(&mut self, digit: u32, now: u64) -> Option<i64> {
        if self.number == 0 || now.saturating_sub(self.at) > SAME_MS {
            self.number = 0;
        }
        if self.number >= 10_i64.pow(MOST_DIGITS - 1) {
            return None;
        }
        self.number = self.number * 10 + i64::from(digit);
        self.at = now;
        (self.number != 0).then_some(self.number)
    }
}

/// On the way to a typed amount.
struct Seek {
    to: i64,
    start: u64,
    /// The push now: its way, since when, and until when at most.
    push: Option<(i32, u64, u64)>,
    /// What was shown as it began.
    from: i64,
    rest: u64,
    /// The longest push still to be made: less each time one went over.
    most: u64,
    shown: i64,
    changed: u64,
    /// Changes of the amount: how much for each ms, lately.
    pace: f32,
    /// How long it was pushed since the last change.
    pushed: u64,
    looked: u64,
}

impl Seek {
    fn new(to: i64, shown: i64, now: u64) -> Self {
        Self { to, start: now, push: None, from: shown, rest: 0, most: MOST_MS, shown, changed: now, pace: 0.0, pushed: 0, looked: now }
    }

    /// The stick now (1 up, -1 down, 0 not), or `None`: there, or as near as it goes.
    fn step(&mut self, shown: i64, now: u64) -> Option<i32> {
        if self.push.is_some() {
            self.pushed += now.saturating_sub(self.looked);
        }
        self.looked = now;
        if shown != self.shown {
            let pace = (shown - self.shown).abs() as f32 / now.saturating_sub(self.changed).max(1) as f32;
            self.pace = if self.push.is_some_and(|p| self.changed > p.1) { pace } else { 0.0 };
            (self.shown, self.changed, self.pushed) = (shown, now, 0);
        }
        if now.saturating_sub(self.start) > MOST_MS || self.pushed > STUCK_MS {
            return None;
        }
        let left = self.to - shown;
        if let Some((way, since, until)) = self.push {
            let over = left.signum() as i32 != way;
            if !over && now < until && left.abs() as f32 > self.pace * AHEAD_MS {
                return Some(way);
            }
            if over && left != 0 {
                self.most = self.most.min(now.saturating_sub(since) / 2);
            }
            (self.push, self.rest) = (None, now + REST_MS);
            return Some(0);
        }
        if now < self.rest {
            return Some(0);
        }
        if left == 0 {
            return None;
        }
        // One push went over it: the title goes by more than what is left. The nearer of the two it is.
        let before = self.to - self.from;
        if self.most < PUSH_MS && before.signum() == -left.signum() && before.abs() >= left.abs() {
            return None;
        }
        let near = self.most < PUSH_MS || left.abs() <= 3;
        let way = left.signum() as i32;
        self.from = shown;
        self.push = Some((way, now, now + if near { PUSH_MS } else { self.most.max(PUSH_MS) }));
        Some(way)
    }
}

static BUSY: AtomicBool = AtomicBool::new(false);

/// A typed amount is waited for or gone to: nothing is selected meanwhile.
pub fn busy() -> bool {
    BUSY.load(Relaxed)
}

/// Each frame. `there`: at a cash machine, on a page with an amount, the title in front; `down`: whether a key is;
/// `stops`: the hand changes the amount itself. The stick's push now (1 up, -1 down).
pub fn step(there: bool, down: impl Fn(u32) -> bool, stops: bool) -> i32 {
    static STATE: Mutex<(Typed, Option<Seek>, Option<i64>, u16)> = Mutex::new((Typed { number: 0, at: 0 }, None, None, 0));
    let mut state = STATE.lock().unwrap_or_else(PoisonError::into_inner);
    let (typed, seek, waits, was) = &mut *state;
    let now = crate::reborn::now_ms();
    let mut held = 0;
    for digit in 0..10 {
        if there && (down(0x30 + digit) || down(0x60 + digit)) {
            held |= 1 << digit;
            if *was & 1 << digit == 0 && let Some(number) = typed.digit(digit, now) {
                (*waits, *seek) = (Some(number), None);
            }
        }
    }
    *was = held;
    if !there || stops {
        (*typed, *seek, *waits) = (Typed::default(), None, None);
    }
    let shown = larp_hle::mouselook::phone::machine_amount();
    if let Some(to) = *waits && now.saturating_sub(typed.at) >= WAIT_MS {
        *waits = None;
        *seek = shown.map(|shown| Seek::new(to, shown, now));
        tracing::info!(to, ?shown, "native input: an amount is typed at a cash machine");
    }
    let mut way = 0;
    if let Some(on) = seek {
        match shown.and_then(|shown| on.step(shown, now)) {
            Some(push) => way = push,
            None => {
                tracing::info!(to = on.to, ?shown, ms = now.saturating_sub(on.start), "native input: the typed amount, or as near as the title goes");
                *seek = None;
            }
        }
    }
    let busy = seek.is_some() || waits.is_some();
    BUSY.store(busy, Relaxed);
    larp_hle::mouselook::phone::set_machine_typing(busy);
    way
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_does_not_begin_with_a_0() {
        let mut typed = Typed::default();
        assert_eq!([0, 0, 5, 0, 0].map(|d| typed.digit(d, 1000)), [None, None, Some(5), Some(50), Some(500)]);
        assert_eq!(typed.digit(7, 1000 + SAME_MS + 1), Some(7), "later it is another");
        assert_eq!(typed.digit(0, 1100 + SAME_MS), Some(70));
        for _ in 0..20 {
            typed.digit(9, 1200 + SAME_MS);
        }
        assert!(typed.number < 10_i64.pow(MOST_DIGITS));
    }

    /// The title's page: changes at once as the stick is pushed, and then again and again, more each time; seen late.
    fn go(from: i64, to: i64, most: i64, grain: i64, grows: bool) -> (i64, u64) {
        let (mut value, mut seen, mut now) = (from, [from; 3], 1000);
        let mut seek = Seek::new(to, from, now);
        let (mut since, mut next, mut was) = (0, 0, 0);
        loop {
            let Some(way) = seek.step(seen[2], now) else { return (seen[2], now - 1000) };
            if way == 0 {
                was = 0;
            } else if way != was || now >= next {
                let first = way != was;
                if first {
                    since = now;
                }
                let held = now - since;
                let by = grain * if !grows || held < 800 { 1 } else if held < 2000 { 10 } else { 100 };
                value = (value + i64::from(way) * by).clamp(0, most);
                (was, next) = (way, now + if first { 300 } else { 50 });
            }
            seen = [value, seen[0], seen[1]];
            now += 16;
            assert!(now < 60_000);
        }
    }

    #[test]
    fn the_typed_amount_is_gone_to_and_no_further_than_the_title_goes() {
        for (from, to) in [(0, 500), (0, 7), (2000, 1), (100, 101), (40, 12_345), (9999, 500)] {
            let (at, ms) = go(from, to, 50_000, 1, true);
            assert_eq!(at, to, "from {from}");
            assert!(ms < 20_000, "{from} to {to}: {ms} ms");
        }
        assert_eq!(go(0, 5000, 320, 1, true).0, 320, "no more than there is");
        assert_eq!(go(0, 500, 0, 1, true).0, 0, "nothing in the wallet");
        assert_eq!(go(0, 500, 50_000, 20, false).0, 500);
    }

    #[test]
    fn between_two_amounts_of_the_titles_it_is_the_nearer() {
        let (at, _) = go(0, 510, 50_000, 50, true);
        assert!((at - 510).abs() <= 50 && at % 50 == 0, "{at}");
    }
}
