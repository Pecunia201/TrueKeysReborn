//! A keypad with a code to enter (a door's, a safe's): the arrow keys and the mouse go over its buttons beside the
//! movement keys; Space, Enter and the left mouse button press the one lit as its own key (`INPUT_MINIGAME_ACTION`) does,
//! and the right mouse button leaves it as the key of B does. A number typed goes to its button and presses it.
//!
//! A press of these begun there is the keypad's alone until it is let go, also if the keypad closes first: a click does
//! not shoot or aim, Space does not jump, and an arrow key is not a controller's D-pad too.
//!
//! At an edge the title goes on at the other side (from 3 right to 1, up to #). It does not say which button is lit, but
//! 1 is as a keypad opens (the player, 2026-12-30): every step is made here, one push of the stick for each, and counted
//! from there, and none goes over an edge.

use std::sync::{Mutex, OnceLock, PoisonError};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

use crate::native_input::{action_hash, key_state, our_window_in_front};
use crate::native_live;

const RIGHT_MOUSE: u32 = 0x02;
/// The left mouse button, Space, Enter.
const PRESS: [u32; 3] = [0x01, 0x20, 0x0D];
/// Up, down, left, right, in the order of the movement keys.
const ARROWS: [u32; 4] = [0x26, 0x28, 0x25, 0x27];

/// What is on at one (live, 2026-12-29).
const ON: [&str; 7] = [
    "INPUT_MINIGAME_ACTION", "INPUT_MINIGAME_MOVE_LR", "INPUT_MINIGAME_MOVE_UD", "INPUT_MINIGAME_QUIT", "INPUT_SCRIPT_LB", "INPUT_SCRIPT_RUP", "INPUT_SCRIPT_RLEFT",
];
/// Not at one: a gym's set, prying, and play, where for a moment nearly everything is on.
const OFF: [&str; 4] = ["INPUT_SCRIPT_RT", "INPUT_MINIGAME_ROTATE_LEFT_STICK_X", "INPUT_ENTER", "INPUT_FRONTEND_ACCEPT"];

static UP: AtomicBool = AtomicBool::new(false);
/// The keypad's keys: the right button, [`PRESS`], [`ARROWS`], then 0 to 9 and the number pad's.
const KEYS: [u32; 28] = {
    let mut keys = [RIGHT_MOUSE, PRESS[0], PRESS[1], PRESS[2], ARROWS[0], ARROWS[1], ARROWS[2], ARROWS[3], 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    let mut n = 0;
    while n < 10 {
        keys[DIGITS + n] = 0x30 + n as u32;
        keys[DIGITS + 10 + n] = 0x60 + n as u32;
        n += 1;
    }
    keys
};
const DIGITS: usize = 8;
/// Each at the last look: down, and whether the press is the keypad's.
static DOWN: [AtomicBool; 28] = [const { AtomicBool::new(false) }; 28];
static OURS: [AtomicBool; 28] = [const { AtomicBool::new(false) }; 28];
/// The numbers typed, not yet gone to.
static TYPED: Mutex<Vec<u32>> = Mutex::new(Vec::new());
/// The pressing key while a typed number is pressed, else 0.
static TYPES: AtomicU32 = AtomicU32::new(0);
/// The key of B while the right button leaves the keypad, else 0; the pressing key while one of [`PRESS`] presses.
static BACK: AtomicU32 = AtomicU32::new(0);
static ACTION: AtomicU32 = AtomicU32::new(0);

/// Mouse counts from one button to the next.
const COUNTS: i32 = 70;
/// How long (ms) the stick is pushed for one, and then let go.
const PUSH_MS: u64 = 70;
const REST_MS: u64 = 50;

/// A typed number is pressed this long (ms), and nothing moves for as long after: the hand presses.
const TYPE_MS: u64 = 80;
const TYPED_REST_MS: u64 = 220;
/// A key held goes on after this long (ms), then a button each time.
const HELD_MS: u64 = 380;
const AGAIN_MS: u64 = 170;
/// 1 2 3, 4 5 6, 7 8 9, * 0 #: the last column and row, from 0.
const LAST: (i32, i32) = (2, 3);

/// The steps over the buttons: a push of the stick for each.
struct Steps {
    sum: (i32, i32),
    push: [f32; 2],
    until: u64,
    /// The keys' (up, down, left, right): since when each is down, and when it steps next.
    keys: [Option<u64>; 4],
    /// Pressed and let go while another step was on its way.
    waits: [bool; 4],
    /// The numbers typed: their buttons, the next first.
    typed: Vec<(i32, i32)>,
    /// Until when one is pressed.
    press: u64,
    /// The button lit (column, row); `None`: a controller moved it, no edges then.
    at: Option<(i32, i32)>,
}

impl Steps {
    const fn new() -> Self {
        Self { sum: (0, 0), push: [0.0; 2], until: 0, keys: [None; 4], waits: [false; 4], typed: Vec::new(), press: 0, at: Some((0, 0)) }
    }

    /// The stick now (x right, y down). `held`: the keys up, down, left, right.
    fn step(&mut self, (dx, dy): (i32, i32), held: [bool; 4], now: u64) -> [f32; 2] {
        for (n, held) in held.into_iter().enumerate() {
            match self.keys[n] {
                _ if !held => self.keys[n] = None,
                None => (self.keys[n], self.waits[n]) = (Some(now + HELD_MS), true),
                Some(next) if now >= next => (self.keys[n], self.waits[n]) = (Some(now + AGAIN_MS), true),
                Some(_) => {}
            }
        }
        // One more waits at most: the light stops with the hand.
        let most = 2 * COUNTS;
        self.sum = (self.sum.0.saturating_add(dx).clamp(-most, most), self.sum.1.saturating_add(dy).clamp(-most, most));
        if now < self.until {
            return if now + REST_MS < self.until { self.push } else { [0.0; 2] };
        }
        if let Some(&to) = self.typed.first() {
            // A controller moved it: where from is not known.
            let Some(at) = self.at else {
                self.typed.clear();
                return [0.0; 2];
            };
            (self.sum, self.waits) = ((0, 0), [false; 4]);
            if at == to {
                self.typed.remove(0);
                (self.push, self.press, self.until) = ([0.0; 2], now + TYPE_MS, now + TYPE_MS + TYPED_REST_MS);
                return self.push;
            }
            self.go(if at.0 != to.0 { ((to.0 - at.0).signum(), 0) } else { (0, (to.1 - at.1).signum()) }, now);
            return self.push;
        }
        for n in 0..4 {
            let way = [(0, -1), (0, 1), (-1, 0), (1, 0)][n];
            if std::mem::take(&mut self.waits[n]) && self.go(way, now) {
                return self.push;
            }
        }
        let (x, y) = self.sum;
        if x.abs().max(y.abs()) < COUNTS {
            return [0.0; 2];
        }
        // One way at a time; what drifted to the side meanwhile is forgotten, unless it is nearly one itself.
        let keep = |v: i32| if v.abs() * 2 < COUNTS { 0 } else { v };
        let across = x.abs() >= y.abs();
        let way = if across { (x.signum(), 0) } else { (0, y.signum()) };
        if self.go(way, now) {
            self.sum = if across { (x - way.0 * COUNTS, keep(y)) } else { (keep(x), y - way.1 * COUNTS) };
            return self.push;
        }
        // At the edge: what was pushed against it does not count for the way back.
        self.sum = if across { (0, y) } else { (x, 0) };
        [0.0; 2]
    }

    fn types(&mut self, digit: u32) {
        // No more than a long code: a cat on the keys.
        if self.typed.len() < 8 {
            self.typed.push(button(digit));
        }
    }

    /// Starts the push that way, unless it is over the edge.
    fn go(&mut self, way: (i32, i32), now: u64) -> bool {
        if let Some(at) = &mut self.at {
            let to = (at.0 + way.0, at.1 + way.1);
            if !(0..=LAST.0).contains(&to.0) || !(0..=LAST.1).contains(&to.1) {
                return false;
            }
            *at = to;
        }
        self.push = [way.0 as f32, way.1 as f32];
        self.until = now + PUSH_MS + REST_MS;
        true
    }
}

/// The button (column, row) of a number.
fn button(digit: u32) -> (i32, i32) {
    match digit {
        0 => (1, 3),
        n => ((n as i32 - 1) % 3, (n as i32 - 1) / 3),
    }
}

/// The left stick at a keypad, each frame, `None` elsewhere; `counts`: the mouse's movement.
pub fn stick(counts: (i32, i32)) -> Option<[f32; 2]> {
    static STEPS: Mutex<Steps> = Mutex::new(Steps::new());
    let mut steps = STEPS.lock().unwrap_or_else(PoisonError::into_inner);
    if !up() {
        *steps = Steps::new();
        TYPED.lock().unwrap_or_else(PoisonError::into_inner).clear();
        TYPES.store(0, Relaxed);
        return None;
    }
    let pad = larp_hle::native::pad_sticks();
    if pad[0].abs().max(pad[1].abs()) > 0.3 {
        steps.at = None;
    }
    let held = std::array::from_fn(|way| our_window_in_front() && (MOVES[way].iter().any(|vk| pressed(vk.load(Relaxed))) || pressed(ARROWS[way]) && took(ARROWS[way])));
    for digit in TYPED.lock().unwrap_or_else(PoisonError::into_inner).drain(..) {
        steps.types(digit);
    }
    let now = crate::reborn::now_ms();
    let stick = steps.step(counts, held, now);
    TYPES.store(if now < steps.press { native_live::read(action_key) } else { 0 }, Relaxed);
    Some(stick)
}

fn pressed(vk: u32) -> bool {
    vk != 0 && key_state(vk)
}

/// The movement keys (up, down, left, right), two of each, while at a keypad: only [`stick`] hears them there.
static MOVES: [[AtomicU32; 2]; 4] = [const { [const { AtomicU32::new(0) }; 2] }; 4];

fn is_one(on: impl Fn(u32) -> bool) -> bool {
    static H: OnceLock<([u32; 7], [u32; 4])> = OnceLock::new();
    let (all, none) = H.get_or_init(|| (ON.map(action_hash), OFF.map(action_hash)));
    all.iter().all(|&h| on(h)) && !none.iter().any(|&h| on(h))
}

/// From the mapping scan: `on`, whether an action is.
pub fn note(on: impl Fn(u32) -> bool) {
    let up = is_one(on);
    if UP.swap(up, Relaxed) != up {
        tracing::info!(on = up, "native input: a keypad (the arrow keys and the mouse too, the right mouse button leaves it)");
    }
}

/// Whether a press is the keypad's: one begun there, until it is let go.
fn next(down: bool, was: bool, ours: bool, up: bool) -> bool {
    down && if was { ours } else { up }
}

pub fn up() -> bool {
    UP.load(Relaxed)
}

/// Each frame, before any key is fed.
pub fn step() {
    let (front, up) = (our_window_in_front(), up());
    native_live::read(|live| {
        for (keys, line) in MOVES.iter().zip(&live.moves) {
            for (n, key) in keys.iter().enumerate() {
                key.store(if up { line.get(n).copied().unwrap_or(0) } else { 0 }, Relaxed);
            }
        }
    });
    let plain = |vk: u32| native_live::read(|live| if vk == RIGHT_MOUSE { crate::reborn::shop::plain(live.buttons.get(&0x3005)) } else { action_key(live) });
    let (back, action) = if up { (plain(RIGHT_MOUSE), plain(PRESS[0])) } else { (0, 0) };
    // Nothing is pressed for a key by itself.
    (BACK.store(0, Relaxed), ACTION.store(0, Relaxed));
    for (n, &vk) in KEYS.iter().enumerate() {
        let down = front && key_state(vk);
        // The file has it as the pressing or leaving key: it is that already.
        let ours = next(down, DOWN[n].swap(down, Relaxed), OURS[n].load(Relaxed), up && vk != back && vk != action);
        if ours && !OURS[n].swap(ours, Relaxed) && n >= DIGITS {
            TYPED.lock().unwrap_or_else(PoisonError::into_inner).push((n - DIGITS) as u32 % 10);
        }
        OURS[n].store(ours, Relaxed);
    }
    let ours = |vks: &[u32]| up && KEYS.iter().zip(&OURS).any(|(vk, ours)| vks.contains(vk) && ours.load(Relaxed));
    BACK.store(if ours(&[RIGHT_MOUSE]) { back } else { 0 }, Relaxed);
    ACTION.store(if ours(&PRESS) { action } else { 0 }, Relaxed);
}

fn action_key(live: &native_live::Live) -> u32 {
    static H: OnceLock<u32> = OnceLock::new();
    let hash = *H.get_or_init(|| action_hash("INPUT_MINIGAME_ACTION"));
    crate::reborn::shop::plain(live.actions.get(&hash).map(|a| &a.keys))
}

/// Whether the press of `vk` is the keypad's: nothing else hears it.
pub fn took(vk: u32) -> bool {
    let whole = vk;
    let vk = crate::chords::bare(vk) as u32;
    whole != 0 && MOVES.iter().flatten().any(|key| key.load(Relaxed) == whole) || KEYS.iter().zip(&OURS).any(|(&key, ours)| key == vk && ours.load(Relaxed))
}

/// Whether `vk` is pressed for another of the keypad's keys.
pub fn presses(vk: u32) -> bool {
    vk != 0 && (vk == BACK.load(Relaxed) || vk == ACTION.load(Relaxed) || vk == TYPES.load(Relaxed))
}

#[cfg(test)]
mod tests {
    use super::{COUNTS, HELD_MS, OFF, ON, PUSH_MS, REST_MS, Steps, is_one, next};
    use crate::native_input::action_hash;

    #[test]
    fn a_keypad_is_told_from_the_other_minigames_and_from_play() {
        let on: Vec<u32> = ON.iter().chain(&["INPUT_SCRIPT_LT", "INPUT_INSPECT_ZOOM", "INPUT_LOOK_LR"]).map(|n| action_hash(n)).collect();
        assert!(is_one(|h| on.contains(&h)));
        for other in OFF {
            assert!(!is_one(|h| on.contains(&h) || h == action_hash(other)), "{other}");
        }
        assert!(!is_one(|h| on[1..].contains(&h)) && !is_one(|_| true) && !is_one(|_| false));
    }

    #[test]
    fn a_right_click_is_the_keypads_only_if_it_began_there_and_until_it_is_let_go() {
        // Aiming as it comes up: still that.
        assert!(!next(true, true, false, true));
        assert!(next(true, false, false, true));
        // The keypad closes first: no aim after it.
        assert!(next(true, true, true, false));
        assert!(!next(false, true, true, false) && !next(true, false, false, false));
    }
    const NONE: [bool; 4] = [false; 4];

    #[test]
    fn the_mouse_goes_a_button_at_a_time_and_stops_with_the_hand() {
        let mut s = Steps::new();
        assert_eq!(s.step((COUNTS - 1, 0), NONE, 1000), [0.0, 0.0]);
        assert_eq!((s.step((1, 9), NONE, 1008), s.step((0, 0), NONE, 1008 + PUSH_MS - 1), s.step((0, 0), NONE, 1008 + PUSH_MS)), ([1.0, 0.0], [1.0, 0.0], [0.0, 0.0]));
        assert_eq!((s.step((0, 0), NONE, 1008 + PUSH_MS + REST_MS), s.at), ([0.0, 0.0], Some((1, 0))), "one button");
        // Far and fast: no more than two after the hand stops.
        let mut s = Steps::new();
        for i in 0..200 {
            s.step(if i < 4 { (0, 100) } else { (0, 0) }, NONE, 1000 + i * 8);
        }
        assert_eq!(s.at, Some((0, 3)));
    }

    #[test]
    fn no_step_goes_over_an_edge() {
        // Way: up, down, left, right; `n` taps of its key.
        fn tap(s: &mut Steps, now: &mut u64, way: usize, n: usize) {
            for _ in 0..n {
                s.step((0, 0), std::array::from_fn(|w| w == way), *now);
                s.step((0, 0), NONE, *now + 60);
                *now += 200;
            }
        }
        let (mut s, mut now) = (Steps::new(), 1000);
        tap(&mut s, &mut now, 3, 5);
        assert_eq!(s.at, Some((2, 0)), "3");
        tap(&mut s, &mut now, 0, 2);
        assert_eq!(s.at, Some((2, 0)), "nor up");
        tap(&mut s, &mut now, 1, 1);
        assert_eq!(s.at, Some((2, 1)), "6");
        tap(&mut s, &mut now, 1, 9);
        tap(&mut s, &mut now, 2, 9);
        assert_eq!(s.at, Some((0, 3)), "*");
        // The mouse pushed against it: the way back is one button's movement.
        for i in 0..20 {
            assert_eq!(s.step((-40, 0), NONE, now + i * 8), [0.0, 0.0]);
        }
        assert_eq!(s.step((COUNTS * 2, 0), NONE, now + 200), [1.0, 0.0]);
        // Moved by a controller: not known, so as the title has it.
        let mut s = Steps { at: None, ..Steps::new() };
        assert_eq!((s.step((0, 0), [true, false, false, false], 1000), s.at), ([0.0, -1.0], None));
    }

    #[test]
    fn a_number_typed_goes_to_its_button_and_presses_it() {
        assert_eq!([1, 3, 5, 7, 9, 0].map(super::button), [(0, 0), (2, 0), (1, 1), (0, 2), (2, 2), (1, 3)]);
        for code in [[1, 1, 9, 0], [4, 6, 3, 7]] {
            let mut s = Steps::new();
            code.iter().for_each(|&digit| s.types(digit));
            let (mut pressed, mut was) = (Vec::new(), false);
            for now in (1000..6000).step_by(8) {
                let stick = s.step((3, 0), NONE, now);
                let down = now < s.press;
                assert!(!down || stick == [0.0, 0.0], "it does not move while it presses");
                if down && !was {
                    pressed.push(s.at.unwrap());
                }
                was = down;
                if s.typed.is_empty() && pressed.len() == 4 {
                    break;
                }
            }
            assert_eq!(pressed, code.map(super::button));
        }
        let mut s = Steps { at: None, ..Steps::new() };
        s.types(5);
        assert_eq!((s.step((0, 0), NONE, 1000), s.typed.len(), s.press), ([0.0, 0.0], 0, 0));
    }

    #[test]
    fn a_key_held_goes_on_and_a_quick_one_is_not_lost() {
        let mut s = Steps::new();
        let right = [false, false, false, true];
        s.step((0, 0), right, 1000);
        s.step((0, 0), right, 1000 + HELD_MS - 1);
        assert_eq!(s.at, Some((1, 0)));
        s.step((0, 0), right, 1000 + HELD_MS);
        assert_eq!(s.at, Some((2, 0)));
        // Down, tapped while that is on its way.
        s.step((0, 0), [false, true, false, false], 1010 + HELD_MS);
        s.step((0, 0), NONE, 1020 + HELD_MS);
        s.step((0, 0), NONE, 1000 + HELD_MS + PUSH_MS + REST_MS);
        assert_eq!(s.at, Some((2, 1)));
    }

    #[test]
    fn the_shipped_file_has_the_pressing_key() {
        let live = crate::native_live::parse(crate::native_input::DEFAULT_BINDINGS, crate::native_input::pad_source);
        assert_eq!(super::action_key(&live), 0x45);
    }
}
