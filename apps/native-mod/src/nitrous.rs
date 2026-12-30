//! Nitrous on a key of its own (`Nitrous` in the bindings file).
//!
//! The game has no nitrous action: in a car that has nitrous, the horn (`INPUT_VEH_HORN`, a controller's left stick
//! click) fires it, and the horn key reaches it as the pretend pad's left stick click ([`crate::native_input`]). In such a
//! car, with a `Nitrous` key, both keys press that click: while only the nitrous key is held the horn is off, while only
//! the horn key is held the car's nitrous capacity is 0 (no nitrous, so the click only honks), given back once it is let
//! go. (The game's horn call, `_PLAY_VEHICLE_HORN_FOR_DURATION`, made no sound in a driven car; the horn's keyboard key
//! honks only briefly.) Anywhere else nothing changes: the horn key is the click, the nitrous key does nothing.

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock, PoisonError};

use crate::item_use::{Native, PLAYER_PED_ID, fits, native};
use crate::native_live::Live;

const VEHICLE_PED_IS_USING: Native = (0x4bf_5050, 0xe5d1_5782_9f6b_52fe);
const HAS_NITROUS: Native = (0x4a8_8170, 0xcac4_3a3d_f623_52dd);
/// Vehicle, on. The stick click is horn and nitrous at once in such a car: the horn is off while the nitrous key is held.
const SET_HORN_ENABLED: Native = (0x4bf_8ae0, 0xf7a6_b2f1_8929_7c3e);
/// Vehicle, capacity (a float): the car has nitrous while it is above 0.
const OVERRIDE_NITROUS_CAPACITY: Native = (0x4a8_c300, 0x2004_0cd6_e831_8d64);
/// `_HAS_NITROUS`'s work: the vehicle's entity from its handle, then its nitrous part, capacity at +0xa8.
const HAS_NITROUS_WORK: usize = 0x4aa_94d0;
const ENTITY_OF: usize = 0xd3_5050;
const NITROUS_PART: usize = 0x505_72a0;
/// How long (ms) the capacity stays 0 after the horn key is let go, while the game sees the click go up.
const GIVE_BACK_AFTER: u64 = 250;
/// The horn goes off this long (ms) after the nitrous key goes down: off before the game has the click, there was no
/// nitrous either (live, 2026-12-29).
const MUTE_AFTER: u64 = 150;
/// Frames the horn key's click waits once the capacity is 0, or the game takes it for nitrous first.
const CLICK_WAITS: u32 = 2;

/// The player's vehicle has nitrous and a `Nitrous` key is set: the split is on.
static SPLIT: AtomicBool = AtomicBool::new(false);
/// The vehicle whose horn is off, while the nitrous key is held.
static MUTED: Mutex<Option<[u64; 2]>> = Mutex::new(None);
/// The vehicle whose nitrous capacity is 0 while the horn key is held.
static EMPTIED: Mutex<Option<Emptied>> = Mutex::new(None);
/// The horn key's click still waits for that.
static WAITS: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy)]
struct Emptied {
    vehicle: [u64; 2],
    /// Its own.
    capacity: f32,
    /// Frames since it was emptied, and when the horn key was last down.
    frames: u32,
    held_at: u64,
}

#[derive(Debug, PartialEq)]
enum Do {
    Nothing,
    Empty,
    GiveBack,
}

/// Whether the horn is off: `held`, for how long the nitrous key has been down; `up`, or since when it is not. On again
/// only once the game has seen the click go up, or it honks then.
fn mutes(was: bool, held: Option<u64>, up: u64) -> bool {
    match held {
        Some(held) => was || held >= MUTE_AFTER,
        None => was && up < GIVE_BACK_AFTER,
    }
}

/// `emptied`: the vehicle emptied, and for how long the horn key has been up since; `vehicle`: the player's, with nitrous.
fn next(emptied: Option<([u64; 2], u64)>, vehicle: Option<[u64; 2]>, horn: bool, nitrous: bool) -> Do {
    match emptied {
        // Another vehicle, or none: its capacity goes back at once. So it does for the nitrous key.
        Some((v, up_for)) if vehicle != Some(v) || nitrous || !horn && up_for >= GIVE_BACK_AFTER => Do::GiveBack,
        None if vehicle.is_some() && horn && !nitrous => Do::Empty,
        _ => Do::Nothing,
    }
}

/// A call to `target` at `at` (`e8` and its offset).
pub(crate) fn calls(base: usize, at: usize, target: usize) -> bool {
    crate::native_input::copy((base + at) as u64, 5)
        .is_some_and(|b| b[0] == 0xe8 && (at as i64 + 5 + i32::from_le_bytes([b[1], b[2], b[3], b[4]]) as i64) == target as i64)
}

/// The vehicle's nitrous capacity, read as `_HAS_NITROUS` does (no call reads it back).
fn capacity(base: usize, vehicle: [u64; 2]) -> Option<f32> {
    static FITS: OnceLock<bool> = OnceLock::new();
    let fits = *FITS.get_or_init(|| {
        let fits = calls(base, 0x4a8_819e, HAS_NITROUS_WORK)
            && calls(base, HAS_NITROUS_WORK + 0x1f, ENTITY_OF)
            && calls(base, HAS_NITROUS_WORK + 0x2f, NITROUS_PART);
        if !fits {
            tracing::warn!("native input: the title's nitrous reading is not the expected one; the horn key fires nitrous too there");
        }
        fits
    });
    if !fits {
        return None;
    }
    // SAFETY: the two calls `_HAS_NITROUS`'s work makes (checked above), with what it gives them: the handle's copy, and
    // the entity's +0x9c; the part is read only where it gives one.
    unsafe {
        let entity_of: extern "system" fn(*const [u64; 2]) -> *const u8 = std::mem::transmute(base + ENTITY_OF);
        let part_of: extern "system" fn(u32) -> *const u8 = std::mem::transmute(base + NITROUS_PART);
        let entity = entity_of(&vehicle);
        if entity.is_null() {
            return None;
        }
        let part = part_of(entity.add(0x9c).cast::<u32>().read_unaligned());
        if part.is_null() {
            return None;
        }
        Some(part.add(0xa8).cast::<f32>().read_unaligned())
    }
}

fn set_capacity(base: usize, vehicle: [u64; 2], capacity: f32) {
    native(base, OVERRIDE_NITROUS_CAPACITY, &mut [vehicle[0], vehicle[1], capacity.to_bits() as u64]);
}

fn ready(base: usize) -> bool {
    static READY: OnceLock<bool> = OnceLock::new();
    *READY.get_or_init(|| {
        let fits = fits(base, &[PLAYER_PED_ID, VEHICLE_PED_IS_USING, HAS_NITROUS, SET_HORN_ENABLED, OVERRIDE_NITROUS_CAPACITY]);
        if !fits {
            tracing::warn!("native input: the title's nitrous and horn calls are not the expected ones; nitrous stays on the horn key");
        }
        fits
    })
}

/// The pretend pad's left stick click: the horn key's, and in a car with nitrous the nitrous key's too.
pub fn stick_click(horn_key: bool, nitrous_key: bool) -> bool {
    horn_key && !WAITS.load(Relaxed) || (SPLIT.load(Relaxed) && nitrous_key)
}

/// The nitrous key is pressed for nothing else in a car with nitrous: anything it also does on the keyboard there (its
/// `LS` line, a lean's axis) would make the game take the keyboard's horn, which only honks.
pub fn masked(live: &Live, vk: u32) -> bool {
    SPLIT.load(Relaxed) && live.nitrous.contains(&vk)
}

/// Each frame, on the input update and before the keys are given to the game: `horn_on` is whether the horn action is live (in a vehicle).
pub fn frame(base: usize, horn_on: bool, front: bool, horn_hash: u32) {
    let (has_key, horn_held, nitrous_held) = crate::native_live::read(|live: &Live| {
        let down = |keys: &[u32]| front && keys.iter().any(|&vk| crate::native_input::vk_down(vk));
        let horn_keys: &[u32] = live.actions.get(&horn_hash).map_or(&[], |a| &a.keys);
        // A key on both lines is the horn as on a controller: the game picks nitrous where there is some, no split.
        let shared = live.nitrous.iter().any(|vk| horn_keys.contains(vk));
        (!live.nitrous.is_empty() && !shared, down(horn_keys), down(&live.nitrous))
    });
    let mut emptied = EMPTIED.lock().unwrap_or_else(PoisonError::into_inner);
    let vehicle = (horn_on && has_key && base != 0 && ready(base))
        .then(|| {
            let ped = native(base, PLAYER_PED_ID, &mut []);
            let vehicle = native(base, VEHICLE_PED_IS_USING, &mut [ped[0], ped[1], 0]);
            let vehicle = [vehicle[0], vehicle[1]];
            // The game says no of the one emptied here.
            let has = emptied.is_some_and(|e| e.vehicle == vehicle) || native(base, HAS_NITROUS, &mut [vehicle[0], vehicle[1]])[0] & 0xff != 0;
            has.then_some(vehicle)
        })
        .flatten();
    if SPLIT.swap(vehicle.is_some(), Relaxed) != vehicle.is_some() {
        tracing::info!(on = vehicle.is_some(), "native input: nitrous on its own key (the horn key is the horn's keyboard key)");
    }
    let now = crate::reborn::now_ms();
    if let Some(e) = emptied.as_mut() {
        e.frames = e.frames.saturating_add(1);
        if horn_held {
            e.held_at = now;
        }
    }
    match next(emptied.map(|e| (e.vehicle, now.saturating_sub(e.held_at))), vehicle, horn_held, nitrous_held) {
        Do::Nothing => {}
        Do::GiveBack => {
            if let Some(e) = emptied.take() {
                set_capacity(base, e.vehicle, e.capacity);
                tracing::info!(capacity = e.capacity, "native input: nitrous given back after the horn key");
            }
        }
        Do::Empty => {
            if let Some(vehicle) = vehicle
                && let Some(capacity) = capacity(base, vehicle).filter(|&capacity| capacity > 0.0)
            {
                set_capacity(base, vehicle, 0.0);
                *emptied = Some(Emptied { vehicle, capacity, frames: 0, held_at: now });
                tracing::info!(capacity, "native input: nitrous off while the horn key is held");
            }
        }
    }
    WAITS.store(emptied.is_some_and(|e| e.frames < CLICK_WAITS), Relaxed);
    drop(emptied);
    let mut muted = MUTED.lock().unwrap_or_else(PoisonError::into_inner);
    // Since when the nitrous key is down, and when it last was.
    static KEY: Mutex<(Option<u64>, u64)> = Mutex::new((None, 0));
    let mute = {
        let mut key = KEY.lock().unwrap_or_else(PoisonError::into_inner);
        if nitrous_held {
            *key = (key.0.or(Some(now)), now);
        } else {
            key.0 = None;
        }
        let off = mutes(muted.is_some(), key.0.map(|since| now.saturating_sub(since)), now.saturating_sub(key.1));
        vehicle.filter(|_| off && !horn_held)
    };
    if *muted != mute {
        if let Some(old) = muted.take() {
            native(base, SET_HORN_ENABLED, &mut [old[0], old[1], 1]);
        }
        if let Some(v) = mute {
            native(base, SET_HORN_ENABLED, &mut [v[0], v[1], 0]);
            *muted = Some(v);
        }
        tracing::info!(off = muted.is_some(), "native input: horn off while the nitrous key is held");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_horn_key_never_fires_nitrous_however_long_it_is_held() {
        let (car, other) = ([7, 0], [8, 0]);
        assert_eq!(next(None, Some(car), true, false), Do::Empty);
        assert_eq!(next(None, None, true, false), Do::Nothing, "no nitrous in it");
        assert_eq!(next(Some((car, 0)), Some(car), true, false), Do::Nothing, "still held");
        // Let go: not before the game has seen the click go up.
        assert_eq!(next(Some((car, GIVE_BACK_AFTER - 1)), Some(car), false, false), Do::Nothing);
        assert_eq!(next(Some((car, GIVE_BACK_AFTER)), Some(car), false, false), Do::GiveBack);
        for vehicle in [None, Some(other)] {
            assert_eq!(next(Some((car, 0)), vehicle, true, false), Do::GiveBack, "left it");
        }
    }

    #[test]
    fn the_horn_goes_off_after_the_click_and_on_after_it_is_over() {
        assert!(!mutes(false, Some(0), 0) && !mutes(false, Some(MUTE_AFTER - 1), 0) && mutes(false, Some(MUTE_AFTER), 0));
        assert!(mutes(true, Some(0), 0) && mutes(true, None, GIVE_BACK_AFTER - 1) && !mutes(true, None, GIVE_BACK_AFTER));
        assert!(!mutes(false, None, 0), "a tap");
    }

    #[test]
    fn the_nitrous_key_has_its_nitrous_at_once() {
        let car = [7, 0];
        assert_eq!(next(None, Some(car), false, true), Do::Nothing);
        assert_eq!(next(Some((car, 10)), Some(car), false, true), Do::GiveBack);
        assert_eq!(next(None, Some(car), true, true), Do::Nothing);
    }
}
