//! A second key for what a controller's A does in the weapon wheel: takes the item pointed at (`WheelUse` in the
//! bindings file, the left mouse button). Pressed while the wheel is up, the key is the wheel's until it is let go, so
//! it does not also go through the slice's items, nor fire once the wheel closes.
//!
//! The title takes a weapon as the wheel's key is let go, but not an item of the wheel's other tab: there the key stays
//! held a moment longer here, with that press ([`LetGo`]).

use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock, PoisonError};

use crate::native_input::{WHEEL_DOWN_VK, WHEEL_UP_VK, action_hash, key_down, key_state, our_window_in_front};
use crate::native_live;
use crate::vehicle_menu::is_use;

/// The key whose press is the wheel's (0: none), and the one that was down at the last look.
static OURS: AtomicU32 = AtomicU32::new(0);
static DOWN: AtomicU32 = AtomicU32::new(0);
/// The wheel is still up: the press works it.
static WORKS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The key that is the wheel's from now on, from the one that is `down` (0: none), the one that `was` and the one that
/// is `ours` already.
fn next(down: u32, was: u32, ours: u32, up: bool) -> u32 {
    match down {
        0 => 0,
        _ if down == ours => ours,
        _ if up && was == 0 => down,
        _ => 0,
    }
}

/// Whether the left button takes what is pointed at in the wheel, which is up.
pub fn left_takes() -> bool {
    larp_hle::native::wheel_shown()
        && native_live::read(|live| live.wheel_use.contains(&0x01) && live.buttons.get(&0x3008).is_some_and(|keys| keys.iter().any(|&vk| key_state(vk))))
}

/// Letting go of the wheel's key takes an item: the press this long (ms), the wheel's key as long as this.
const TAKE_MS: u64 = 90;
const STAY_MS: u64 = 170;

/// What [`LetGo`] sees. `key`: the wheel's, by the hand; `shown`: the wheel; `tab`: a key to its other tab; `used`: one
/// that takes what is pointed at; `points`: at a slot.
#[derive(Clone, Copy, Default)]
struct Seen {
    key: bool,
    shown: bool,
    tab: bool,
    used: bool,
    points: bool,
}

/// The wheel opens on the weapons each time (the player, 2026-12-30), so the changes of its tab say which is up.
#[derive(Default)]
struct LetGo {
    up: bool,
    items: bool,
    used: bool,
    tab: bool,
    /// When the key was let go on an item; 0: it was not.
    at: u64,
}

impl LetGo {
    fn step(&mut self, see: Seen, now: u64) {
        let turned = !std::mem::replace(&mut self.tab, see.tab) && see.tab;
        let was = std::mem::replace(&mut self.up, see.key && see.shown);
        if self.up {
            if !was {
                (self.items, self.used) = (false, false);
            }
            if turned {
                (self.items, self.used) = (!self.items, false);
            }
            // Taken by a press: not again, that would put a mask back off.
            self.used |= see.used;
            self.at = 0;
        } else if was && !see.key && self.items && !self.used && see.points {
            self.at = now;
        } else if see.key || now.saturating_sub(self.at) >= STAY_MS {
            self.at = 0;
        }
    }

    fn stays(&self) -> bool {
        self.at != 0
    }

    fn takes(&self, now: u64) -> bool {
        self.at != 0 && now.saturating_sub(self.at) < TAKE_MS
    }
}

static STAYS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static TAKES: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// The wheel's keys while [`STAYS`].
const LB: u32 = 0x3008;
const A: u32 = 0x3006;

/// Each frame, before [`step`]. `front`: our window is.
pub fn let_go(front: bool) {
    static LET_GO: Mutex<LetGo> = Mutex::new(LetGo { up: false, items: false, used: false, tab: false, at: 0 });
    // SAFETY: a plain query.
    let hand = |vk: u32| crate::chords::held(vk, |vk| unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(vk as i32) } < 0);
    let see = native_live::read(|live| Seen {
        key: live.buttons.get(&LB).is_some_and(|keys| keys.iter().any(|&vk| hand(vk))),
        shown: larp_hle::native::wheel_shown(),
        tab: live.actions.get(&slice()[2]).is_some_and(|a| a.keys.iter().any(|&vk| key_state(vk))),
        used: live.wheel_use.iter().chain(live.buttons.get(&A).into_iter().flatten()).any(|&vk| key_state(vk)),
        points: larp_hle::native::wheel_points(),
    });
    let now = crate::reborn::now_ms();
    let mut go = LET_GO.lock().unwrap_or_else(PoisonError::into_inner);
    if !front {
        *go = LetGo::default();
    }
    go.step(see, now);
    TAKES.store(go.takes(now), Relaxed);
    if STAYS.swap(go.stays(), Relaxed) != go.stays() {
        larp_hle::native::set_wheel_longer(if go.stays() { STAY_MS as u32 } else { 0 });
        if go.stays() {
            tracing::info!("native input: the wheel's key let go on an item: it is taken");
        }
    }
}

/// The wheel's key was let go, and is held on here.
pub fn stays() -> bool {
    STAYS.load(Relaxed)
}

/// Whether the key `vk` is held on here.
pub fn holds(vk: u32) -> bool {
    stays() && native_live::read(|live| live.buttons.get(&LB).is_some_and(|keys| keys.first() == Some(&vk)))
}

/// Each frame, before any key is fed. `up`: the weapon wheel shows, by its key.
pub fn step(up: bool) {
    let held = if our_window_in_front() { slice_keys() } else { Vec::new() };
    KEYS.lock().unwrap_or_else(PoisonError::into_inner).step(up, &held);
    let down = if our_window_in_front() { native_live::read(|live| live.wheel_use.iter().copied().find(|&vk| key_state(vk))).unwrap_or(0) } else { 0 };
    let was = DOWN.swap(down, Relaxed);
    let ours = next(down, was, OURS.load(Relaxed), up);
    OURS.store(ours, Relaxed);
    if !WORKS.swap(up && ours != 0, Relaxed) && up && ours != 0 {
        tracing::info!(key = ours, "native input: the weapon wheel's item is taken by its second key");
    }
}

/// What goes through a slice's items and to the wheel's other tab.
const SLICE: [&str; 3] = ["INPUT_HUD_QUICK_SELECT_PREV_ITEM", "INPUT_HUD_QUICK_SELECT_NEXT_ITEM", "INPUT_HUD_QUICK_SELECT_NEXT_WHEEL"];

fn slice() -> &'static [u32; 3] {
    static HASHES: OnceLock<[u32; 3]> = OnceLock::new();
    HASHES.get_or_init(|| SLICE.map(action_hash))
}

fn notch(vk: u32) -> bool {
    matches!(vk, WHEEL_UP_VK | WHEEL_DOWN_VK)
}

/// The keys of [`SLICE`] (Q and E have other uses): one pressed while the wheel is up is the wheel's until it is let go.
#[derive(Default)]
struct Keys {
    up: bool,
    /// Down at the last look, and whether the press is the wheel's.
    down: Vec<(u32, bool)>,
}

impl Keys {
    fn step(&mut self, up: bool, now: &[u32]) {
        self.up = up;
        let was = std::mem::take(&mut self.down);
        self.down = now.iter().map(|&vk| (vk, was.iter().find(|w| w.0 == vk).map_or(up, |w| w.1))).collect();
    }

    /// Whether `action` is not to hear `vk`. The mouse wheel's notches go to whatever else is on them as ever.
    fn masked(&self, slice: &[u32; 3], action: u32, vk: u32) -> bool {
        match slice.iter().position(|&a| a == action) {
            // The radio's menu has these on too, with its own key held (Q) and E on its volume.
            Some(which) => !self.up && (which == 2 || !notch(vk)),
            None => !notch(vk) && self.down.iter().any(|&(k, ours)| k == vk && ours),
        }
    }
}

static KEYS: Mutex<Keys> = Mutex::new(Keys { up: false, down: Vec::new() });

pub fn masked(action: u32, vk: u32) -> bool {
    KEYS.lock().unwrap_or_else(PoisonError::into_inner).masked(slice(), action, crate::chords::bare(vk))
}

/// The keys of the wheel's own actions that are down.
fn slice_keys() -> Vec<u32> {
    let all: Vec<u32> = native_live::read(|live| slice().iter().filter_map(|a| live.actions.get(a)).flat_map(|a| a.keys.iter().map(|&vk| crate::chords::bare(vk))).collect());
    all.into_iter().filter(|&vk| !notch(vk) && key_down(vk)).collect()
}

/// One scroll of the mouse wheel changes the tab once, however many notches it has: two would be back where it was.
struct Scroll(u64);

const SCROLL_REST_MS: u64 = 220;

impl Scroll {
    fn step(&mut self, notches: i32, now: u64) -> i32 {
        if notches == 0 {
            return 0;
        }
        let on = now.saturating_sub(std::mem::replace(&mut self.0, now)) < SCROLL_REST_MS;
        if on { 0 } else { notches.signum() }
    }
}

/// The notches left of `notches` for the keys, where the wheel is up and they change its tab.
pub fn notches(notches: i32) -> i32 {
    static SCROLL: Mutex<Scroll> = Mutex::new(Scroll(0));
    let tabs = || native_live::read(|live| live.actions.get(&slice()[2]).is_some_and(|a| a.keys.iter().any(|&vk| notch(vk))));
    if notches == 0 || !KEYS.lock().unwrap_or_else(PoisonError::into_inner).up || !tabs() {
        return notches;
    }
    SCROLL.lock().unwrap_or_else(PoisonError::into_inner).step(notches, crate::reborn::now_ms())
}

/// Whether the press of `vk` is the wheel's: nothing else hears it.
pub fn took(vk: u32) -> bool {
    vk != 0 && vk == OURS.load(Relaxed)
}

/// Whether it works `action` now.
pub fn presses(action: u32) -> bool {
    (WORKS.load(Relaxed) || TAKES.load(Relaxed)) && is_use(action)
}

#[cfg(test)]
mod tests {
    use super::{Keys, LetGo, STAY_MS, Seen, TAKE_MS, SCROLL_REST_MS, SLICE, Scroll, next};
    use crate::native_input::{DEFAULT_BINDINGS, WHEEL_DOWN_VK, WHEEL_UP_VK, action_hash, pad_source};

    #[test]
    fn the_wheels_key_let_go_on_an_item_takes_it() {
        let on = Seen { key: true, shown: true, points: true, ..Seen::default() };
        let off = Seen { key: false, ..on };
        let (tab, used) = (Seen { tab: true, ..on }, Seen { used: true, ..on });
        // Whether the last of these is a take; each a frame.
        let takes = |seen: &[Seen]| {
            let mut go = LetGo::default();
            seen.iter().zip((1000..).step_by(16)).for_each(|(s, now)| go.step(*s, now));
            (go.takes(1000 + 16 * seen.len() as u64), go.stays())
        };
        assert_eq!(takes(&[on, on, off]), (false, false), "a weapon: the title's own");
        assert_eq!(takes(&[on, tab, tab, on, off]), (true, true));
        assert_eq!(takes(&[on, tab, on, tab, on, off]), (false, false), "back on the weapons");
        assert_eq!(takes(&[on, tab, on, off, on, off]), (false, false), "opened again: on the weapons");
        assert_eq!(takes(&[on, tab, on, used, on, off]), (false, false), "taken by a click");
        assert_eq!(takes(&[on, tab, on, Seen { points: false, ..off }]), (false, false), "in the middle");
        assert_eq!(takes(&[on, tab, on, Seen { shown: false, ..on }, off]), (false, false), "the title closed it");
        assert_eq!(takes(&[on, tab, on, off, on]), (false, false), "held again");
        let mut go = LetGo::default();
        for (s, now) in [on, tab, on, off].into_iter().zip(1000..) {
            go.step(s, now);
        }
        go.step(off, 1003 + TAKE_MS);
        assert!(!go.takes(1003 + TAKE_MS) && go.stays(), "the press ends in the wheel");
        go.step(off, 1003 + STAY_MS);
        assert!(!go.stays());
    }

    #[test]
    fn q_and_e_are_the_wheels_alone_until_they_are_let_go() {
        const Q: u32 = 0x51;
        let (slice, cover) = ([1, 2, 3], 9);
        let mut keys = Keys::default();
        // The radio's menu, its key held: no item before.
        keys.step(false, &[Q]);
        assert!(keys.masked(&slice, 1, Q) && !keys.masked(&slice, cover, Q));
        assert!(keys.masked(&slice, 3, WHEEL_UP_VK) && !keys.masked(&slice, 1, WHEEL_UP_VK));
        // Held as the wheel came: still the other's.
        keys.step(true, &[Q]);
        assert!(!keys.masked(&slice, cover, Q));
        keys.step(true, &[]);
        keys.step(true, &[Q]);
        assert!(!keys.masked(&slice, 1, Q) && keys.masked(&slice, cover, Q) && !keys.masked(&slice, cover, WHEEL_UP_VK));
        keys.step(false, &[Q]);
        assert!(keys.masked(&slice, 1, Q) && keys.masked(&slice, cover, Q), "the wheel closed first: no cover");
        keys.step(false, &[]);
        keys.step(false, &[Q]);
        assert!(!keys.masked(&slice, cover, Q));
    }

    #[test]
    fn one_scroll_is_one_tab() {
        let mut s = Scroll(0);
        assert_eq!([s.step(3, 1000), s.step(1, 1100), s.step(-1, 1300), s.step(0, 1400)], [1, 0, 0, 0]);
        assert_eq!(s.step(-2, 1300 + SCROLL_REST_MS), -1);
    }

    #[test]
    fn the_shipped_file_has_items_on_q_and_e_and_the_tab_on_the_mouse_wheel() {
        let live = crate::native_live::parse(DEFAULT_BINDINGS, pad_source);
        let keys = SLICE.map(|a| live.actions[&action_hash(a)].keys.clone());
        assert_eq!(keys, [vec![0x51], vec![0x45], vec![0x52, WHEEL_UP_VK, WHEEL_DOWN_VK]]);
    }

    #[test]
    fn a_press_is_the_wheels_only_if_it_began_there_and_until_it_is_let_go() {
        // Firing as the wheel opens: still firing.
        assert_eq!(next(1, 0, 0, false), 0);
        assert_eq!(next(1, 1, 0, true), 0);
        // Pressed in it, then the wheel closes first.
        assert_eq!(next(1, 0, 0, true), 1);
        assert_eq!(next(1, 1, 1, false), 1);
        assert_eq!(next(0, 1, 1, false), 0);
        assert_eq!(next(1, 0, 0, false), 0);
    }
}
