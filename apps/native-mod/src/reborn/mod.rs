//! TrueKeysReborn's own mouse on this base:
//! - The phone (`PhoneMouseMode = glide`): the mouse goes from item to item with nothing drawn on the screen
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
/// The movement the phone's own steps are made of, for one step.
const WHOLE: i32 = 100;
/// Movement nobody on the menus' thread took for this long goes to the phone's own steps.
const UNTAKEN_MS: u64 = 100;
/// Away for less than this it is still the same phone (an app opening).
const SAME_PHONE_MS: u64 = 1500;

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

fn now_ms() -> u64 {
    // SAFETY: no arguments.
    unsafe { windows_sys::Win32::System::SystemInformation::GetTickCount64() }.max(1)
}

/// Before the title runs and before any hook of ours is in its code.
pub fn install(base: usize) {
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
    if ((x, y) != (0, 0) || hover::due(now))
        && let hover::Done::Keys(x, y) = hover::moved((x, y), now, larp_hle::native::phone_step(), &mut |line| tracing::info!("phone: {line}"))
    {
        let mut steps = lock(&STEPS);
        *steps = (steps.0.saturating_add(x), steps.1.saturating_add(y));
    }
}

/// The phone by [`hover`], each input update: `motion` is its mouse movement, `up_down` an arrow or the wheel just
/// used (-1 up, 1 down), `other` a click or another key. The step the phone is to make itself: right and down positive.
pub fn glide(up: bool, motion: (i32, i32), up_down: i32, other: bool) -> (i32, i32) {
    let now = now_ms();
    if UP.swap(up, Relaxed) != up {
        *lock(&MOTION) = (0, 0, 0);
        *lock(&STEPS) = (0, 0);
        *lock(&PHONE) = phone::Phone::new();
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
    if let Some((x, y, _)) = untaken {
        by = (by.0.saturating_add(x), by.1.saturating_add(y));
    }
    let (counts, gap) = match hover::PACE.load(Relaxed) {
        hover::CALM => PICTURE,
        hover::QUICK => (hover::LIST_COUNTS, phone::GAP_MS),
        _ => (80, phone::GAP_MS),
    };
    let mut steps = lock(&PHONE);
    let step = steps.second(now).or_else(|| if by == (0, 0) { None } else { steps.add(by, now, counts, WHOLE, gap) });
    let (x, y) = step.unwrap_or_default();
    hover::went(y, now);
    (x.signum(), y.signum())
}
