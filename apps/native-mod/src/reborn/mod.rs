//! TrueKeysReborn's own mouse on this base:
//! - The phone (`PhoneMouseMode = glide`): on the home screen the mouse goes from app to app, in the apps it is
//!   an unseen pointer (`larp_hle`'s `phone`); or from item to item there too, if that finds nothing to go by
//!   ([`hover`], [`pointer`]); where the items are not known it makes the phone's own steps ([`phone`]).
//! - The radio while its key is held, on foot on the cover key too, and the character picker ([`held`]).
//! - A pointer in shops and the wardrobe ([`shop`]).
#![allow(unsafe_op_in_unsafe_fn)]

mod cursor;
pub mod held;
pub mod hover;
mod phone;
mod pointer;
pub mod shop;
mod steps;

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, MutexGuard, PoisonError};

/// Mouse counts and the least time (ms) for one item among big pictures.
const PICTURE: (i32, u64) = (120, 200);
/// From one app to the next on the home screen: this much (percent) of the player's step, or one goes past it.
const HOME_PART: i32 = 115;
/// The movement the phone's own steps are made of, for one step.
const WHOLE: i32 = 100;
/// Whether another screen shows is looked at this often.
const LOOK_MS: u64 = 40;
/// Movement nobody on the menus' thread took for this long goes to the phone's own steps.
const UNTAKEN_MS: u64 = 100;
/// Away for less than this it is still the same phone (an app opening).
const SAME_PHONE_MS: u64 = 1500;

/// When [`frame`] last looked. While the menus only hang, an app opening, movement is dropped and not made up for.
static LOOKED: AtomicU64 = AtomicU64::new(0);
const HANGS_MS: u64 = 5000;
static UP: AtomicBool = AtomicBool::new(false);
static LEFT_AT: AtomicU64 = AtomicU64::new(0);
/// The mouse's movement for the menus' thread, and since when it waits (0: none).
static MOTION: Mutex<(i32, i32, u64)> = Mutex::new((0, 0, 0));
/// Movement for the phone's own steps.
static STEPS: Mutex<(i32, i32)> = Mutex::new((0, 0));
static PHONE: Mutex<phone::Phone> = Mutex::new(phone::Phone::new());

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn now_ms() -> u64 {
    // SAFETY: no arguments.
    unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount64() }.max(1)
}

/// Before the title runs and before any hook of ours is in its code.
pub fn install(base: usize) {
    larp_hle::native::set_menu_arrow(cursor::for_menus);
    if hover::check(base) {
        larp_hle::mouselook::before_menus(frame);
        larp_hle::mouselook::after_menus(shop::up, shop::after);
    } else {
        tracing::warn!("phone: items are not picked directly (the title's code is not as expected): one step at a time");
    }
}

/// On the menus' thread, before their input job.
fn frame() {
    hover::watch();
    shop::before();
    if !UP.load(Relaxed) {
        return;
    }
    let (x, y, _) = std::mem::take(&mut *lock(&MOTION));
    let now = now_ms();
    // Another screen is seen without the mouse too: it is the pointer's in the one, and picks in the other.
    let look = now.saturating_sub(LOOKED.load(Relaxed)) >= LOOK_MS;
    if look {
        LOOKED.store(now, Relaxed);
    }
    if ((x, y) != (0, 0) || look || hover::due(now))
        && let hover::Done::Keys(x, y) = hover::moved((x, y), now, larp_hle::native::phone_step() * HOME_PART / 100, &mut |line| tracing::info!("phone: {line}"))
    {
        let mut steps = lock(&STEPS);
        *steps = (steps.0.saturating_add(x), steps.1.saturating_add(y));
    }
}

/// The phone's select was pressed: on the home screen that opens an app.
pub fn selected() {
    if UP.load(Relaxed) {
        hover::SELECTED.store(true, Relaxed);
    }
}

/// Whether an app shows on the phone, and not the home screen: the mouse is an unseen pointer there, if it can be
/// (`larp_hle`'s `phone`), and [`points`] says it is.
pub fn in_app() -> bool {
    UP.load(Relaxed) && hover::APP.load(Relaxed)
}
pub fn points(on: bool) {
    hover::POINTER.store(on, Relaxed);
}

/// The mouse's forward button: the app opened last again, once the home screen shows.
pub fn forward() {
    if UP.load(Relaxed) {
        hover::FORWARD.store(now_ms(), Relaxed);
    }
}

/// That app is picked now: the select button opens it.
pub fn opens_again() -> bool {
    hover::OPEN.swap(false, Relaxed)
}

/// The wheel's notches for the phone's arrows: none on the home screen, where they pick at once; among big pictures and posts one turn of it is one of them, however far it went.
pub fn phone_wheel(notches: i32) -> i32 {
    static LAST: Mutex<(i32, u64)> = Mutex::new((0, 0));
    if notches != 0 && UP.load(Relaxed) && hover::HOME.load(Relaxed) {
        hover::NOTCHES.fetch_add(notches, Relaxed);
        return 0;
    }
    if notches == 0 || hover::PACE.load(Relaxed) != hover::CALM {
        return notches;
    }
    one_post(&mut lock(&LAST), notches, now_ms())
}

fn one_post(last: &mut (i32, u64), notches: i32, now: u64) -> i32 {
    let way = notches.signum();
    if way == last.0 && now.saturating_sub(last.1) < PICTURE.1 {
        return 0;
    }
    *last = (way, now);
    way
}

/// The phone by [`hover`], each input update: `motion` is its mouse movement, `up_down` an arrow or the wheel just
/// used (-1 up, 1 down), `other` a click or another key. The step the phone is to make itself: right and down positive.
pub fn glide(up: bool, motion: (i32, i32), up_down: i32, other: bool) -> (i32, i32) {
    let now = now_ms();
    if UP.swap(up, Relaxed) != up {
        *lock(&MOTION) = (0, 0, 0);
        *lock(&STEPS) = (0, 0);
        *lock(&PHONE) = phone::Phone::new();
        hover::FORWARD.store(0, Relaxed);
        hover::OPEN.store(false, Relaxed);
        for on in [&hover::HOME, &hover::APP, &hover::POINTER] {
            on.store(false, Relaxed);
        }
        hover::NOTCHES.store(0, Relaxed);
        if !up {
            LEFT_AT.store(now, Relaxed);
        } else if now.saturating_sub(LEFT_AT.load(Relaxed)) > SAME_PHONE_MS {
            hover::other_phone();
        }
        hover::other_input(now);
    }
    if !up {
        return (0, 0);
    }
    if other || up_down != 0 {
        hover::other_input(now);
    }
    hover::went(up_down, now);
    let untaken = {
        let mut waiting = lock(&MOTION);
        if motion != (0, 0) {
            let since = if waiting.2 == 0 { now } else { waiting.2 };
            *waiting = (waiting.0.saturating_add(motion.0), waiting.1.saturating_add(motion.1), since);
        }
        (waiting.2 != 0 && now.saturating_sub(waiting.2) >= UNTAKEN_MS).then(|| std::mem::take(&mut *waiting))
    };
    let mut by = std::mem::take(&mut *lock(&STEPS));
    if let Some((x, y, _)) = untaken.filter(|_| now.saturating_sub(LOOKED.load(Relaxed)) > HANGS_MS) {
        by = (by.0.saturating_add(x), by.1.saturating_add(y));
    }
    let (counts, gap) = match hover::PACE.load(Relaxed) {
        hover::CALM => PICTURE,
        hover::QUICK => (hover::LIST_COUNTS, phone::GAP_MS),
        _ => (80, phone::GAP_MS),
    };
    let mut steps = lock(&PHONE);
    let step = steps.second(now).or_else(|| match by {
        (0, 0) => None,
        _ if (counts, gap) == PICTURE => steps.post(by, now, counts, WHOLE, gap),
        _ => steps.add(by, now, counts, WHOLE, gap),
    });
    let (x, y) = step.unwrap_or_default();
    hover::went(y, now);
    (x.signum(), y.signum())
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_turn_of_the_wheel_is_one_post() {
        let mut last = (0, 0);
        let mut turn = |notches, now| super::one_post(&mut last, notches, now);
        assert_eq!([turn(-3, 1000), turn(-1, 1040), turn(-2, 1150)], [-1, 0, 0], "a flick");
        assert_eq!(turn(1, 1160), 1, "back at once");
        assert_eq!([turn(1, 1300), turn(1, 1360)], [0, 1], "turned on");
    }
}
