//! What truekeys knows, read from its own variables. A truekeys built from this repository says where
//! they are (`attached`); in one built into the host they are found by its code (`within`, find.rs).

use crate::addon_api::{AddonApi, VERSION};
use crate::find;
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};

/// Actions looked up in a truekeys that was found, not handed over: more than the ids below.
const ACTIONS: usize = 0x350;
const PHONE_READS: u32 = 64; // its bit that is on while the phone shows

pub const STICK_UP: usize = 0x31B;
pub const SELECTION_NEXT: usize = 0x33D;
pub const FRONTEND_ACCEPT: usize = 0x18C;
pub const FRONTEND_NAV_UP: usize = 0x19E;
pub const FRONTEND_NAV_DOWN: usize = 0x19F;
pub const GAME_MENU_ACCEPT: usize = 0x1A9;
pub const GAME_MENU_CANCEL: usize = 0x1AA;
pub const GAME_MENU_UP: usize = 0x1AD;
pub const GAME_MENU_DOWN: usize = 0x1AE;
pub const VIEWFINDER_ENTER: usize = 0x2E;
pub const VIEWFINDER_TAKE_PHOTO: usize = 0x2F;
pub const QUICK_USE: usize = 0x30C; // HUD_QUICK_SELECT_QUICK_USE_RDOWN: the weapon wheel, the radio
pub const PHONE_REJECT: usize = 0x347;
pub const PLAY: [usize; 3] = [0x33, 0xA3, 0x128]; // ATTACK, VEH_ATTACK, VEH_CAR_ATTACK
/// What truekeys tells a call by (its phone_call.rs): SPRINT, ATTACK, VEH_ATTACK.
const CALL_SIGNS: [usize; 3] = [0x30, 0x33, 0xA3];

/// Where its variables are; they stay there as long as the process lives.
#[derive(Clone, Copy)]
pub struct TrueKeys {
    /// The jump that makes its address check slow, with one that was found (quick_checks).
    slow_jump: Option<usize>,
    read: usize,
    actions: usize,
    frame: usize,
    tracking: usize,
    map_seen: usize,
    /// On, from x, from y, to x, to y.
    drag: [usize; 5],
}

impl TrueKeys {
    /// The truekeys built into the module loaded at `base`.
    pub fn within(base: usize) -> Option<Self> {
        let p = find::in_module(base)?;
        Some(Self {
            slow_jump: p.readable_jump.map(|at| base + at),
            read: base + p.read,
            actions: ACTIONS,
            frame: base + p.frame,
            tracking: base + p.tracking,
            map_seen: base + p.map_seen,
            drag: p.drag.map(|at| base + at),
        })
    }
    /// The places as truekeys gives them; None: from another version.
    ///
    /// # Safety
    /// `api` is what truekeys handed over.
    pub unsafe fn attached(api: *const AddonApi) -> Option<Self> {
        if api.is_null() || (*api).size as usize != size_of::<AddonApi>() || (*api).version != VERSION {
            return None;
        }
        let a = *api;
        Some(Self {
            slow_jump: None,
            read: a.read as usize,
            actions: a.actions,
            frame: a.frame as usize,
            tracking: a.tracking as usize,
            map_seen: a.map_seen as usize,
            drag: a.drag.map(|p| p as usize),
        })
    }
    fn u32(at: usize) -> &'static AtomicU32 {
        // SAFETY: an aligned variable of truekeys', which stays loaded.
        unsafe { &*(at as *const AtomicU32) }
    }
    /// Whether the game read the action within the last `frames` frames (needs log_reads = on).
    pub fn read(self, id: usize, frames: u32) -> bool {
        if id >= self.actions {
            return false;
        }
        let at = Self::u32(self.read + 4 * id).load(Ordering::Relaxed);
        at != 0 && Self::u32(self.frame).load(Ordering::Relaxed).wrapping_sub(at) <= frames
    }
    pub fn map_seen(self) -> u64 {
        // SAFETY: as above.
        unsafe { &*(self.map_seen as *const AtomicU64) }.load(Ordering::Relaxed)
    }
    /// Drags the map picture by a share of the screen, as truekeys' own left-button drag.
    pub fn drag(self, dx: f32, dy: f32) {
        let on = Self::u32(self.drag[0]);
        for (i, d) in [dx, dy].into_iter().enumerate() {
            let (from, to) = (Self::u32(self.drag[1 + i]), Self::u32(self.drag[3 + i]));
            if on.load(Ordering::Acquire) == 0 {
                from.store(0.5f32.to_bits(), Ordering::Relaxed);
                to.store((0.5 + d).to_bits(), Ordering::Relaxed);
            } else {
                to.store((f32::from_bits(to.load(Ordering::Relaxed)) + d).to_bits(), Ordering::Relaxed);
            }
        }
        on.store(1, Ordering::Release);
    }
    pub fn phone_up(self) -> bool {
        Self::u32(self.tracking).load(Ordering::Relaxed) & PHONE_READS != 0
    }
    /// The phone is browsed, whatever truekeys makes of it: it takes attack or sprint being read for a
    /// call, and the game goes on reading VEH_ATTACK on a motorbike. A call taken for one there lasted
    /// until the phone was put away, with the mouse given to the camera. Back is read while browsing,
    /// decline in every call.
    pub fn browsing(self) {
        if !self.phone_up() || !self.read(GAME_MENU_CANCEL, 5) || self.read(PHONE_REJECT, 20) {
            return;
        }
        for id in CALL_SIGNS {
            Self::u32(self.read + 4 * id).store(0, Ordering::Relaxed);
        }
        let frame = Self::u32(self.frame).load(Ordering::Relaxed);
        Self::u32(self.read + 4 * GAME_MENU_ACCEPT).store(frame.max(1), Ordering::Relaxed);
    }
}

/// In h::sys::readable, which truekeys asks for every text the game's UI makes: the jump that is
/// taken without native::on(). It goes to VirtualQuery, whose time grows with the size of the memory
/// area (170 us in one of 64 MiB); the other way reads one byte through the system, under 1 us, and
/// answers the same question. That query was the lag of the phone's messages.
const SLOW_JUMP: [u8; 2] = [0x74, 0x1A];

impl TrueKeys {
    /// Has truekeys check addresses the quick way. In memory only; false: not the code expected.
    pub unsafe fn quick_checks(self) -> bool {
        #[link(name = "kernel32")]
        extern "system" {
            fn VirtualProtect(at: *mut std::ffi::c_void, size: usize, protect: u32, old: *mut u32) -> i32;
        }
        // A truekeys of this repository has the quick way in its source.
        let Some(jump) = self.slow_jump else { return false };
        // Both bytes are written at once, which only holds within one 8-byte word.
        if jump % 8 == 7 || (jump as *const [u8; 2]).read_unaligned() != SLOW_JUMP {
            return false;
        }
        let mut old = 0;
        if VirtualProtect(jump as *mut std::ffi::c_void, 2, 0x40, &mut old) == 0 {
            return false;
        }
        // Both bytes at once (they lie in one 8-byte word): other threads run this.
        (jump as *mut u16).write_unaligned(0x9090);
        VirtualProtect(jump as *mut std::ffi::c_void, 2, old, &mut old);
        true
    }
}

/// Has truekeys ask `ours` for the keys instead of `real`.
pub unsafe fn redirect_keys(base: usize, real: usize, ours: usize) -> bool {
    redirect(base, b"GetAsyncKeyState", real, ours)
}

/// Has truekeys call `ours` instead of user32's function `name` (at `real`). Works with any build:
/// host::os keeps it in a static { "user32.dll", 10, name, its length, address (0 until first used) }.
pub unsafe fn redirect(base: usize, name: &[u8], real: usize, ours: usize) -> bool {
    let u16_at = |at: usize| usize::from((at as *const u16).read_unaligned());
    let u32_at = |at: usize| (at as *const u32).read_unaligned() as usize;
    let pe = base + u32_at(base + 0x3C);
    let image = base..base + u32_at(pe + 0x50) - 32;
    let is = |at: usize, name: &[u8]| {
        let at = (at as *const usize).read();
        image.contains(&at) && std::slice::from_raw_parts(at as *const u8, name.len()) == name
    };
    let sections = pe + 24 + u16_at(pe + 20);
    for s in (0..u16_at(pe + 6)).map(|i| sections + 40 * i) {
        // Writable sections: where a static that changes can be.
        if u32_at(s + 36) & 0x8000_0000 == 0 {
            continue;
        }
        let start = base + u32_at(s + 12);
        for at in (start..start + u32_at(s + 8).saturating_sub(40)).step_by(8) {
            let word = |i: usize| ((at + 8 * i) as *const usize).read();
            if word(1) != 10 || word(3) != name.len() || !is(at + 16, name) || !is(at, b"user32.dll") {
                continue;
            }
            let cell = &*((at + 32) as *const AtomicUsize);
            let now = cell.load(Ordering::Acquire);
            return now == ours || ((now == real || now == 0) && cell.compare_exchange(now, ours, Ordering::AcqRel, Ordering::Relaxed).is_ok());
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_browsed_phone_is_no_call_on_a_motorbike() {
        let read: Vec<AtomicU32> = (0..ACTIONS).map(|_| AtomicU32::new(0)).collect();
        let (frame, tracking, other) = (AtomicU32::new(500), AtomicU32::new(PHONE_READS), AtomicU64::new(0));
        let at = |a: &AtomicU32| a as *const AtomicU32 as usize;
        let t = TrueKeys {
            slow_jump: None,
            read: read.as_ptr() as usize,
            actions: ACTIONS,
            frame: at(&frame),
            tracking: at(&tracking),
            map_seen: &other as *const AtomicU64 as usize,
            drag: [0; 5],
        };
        const VEH_ATTACK: usize = 0xA3;
        let game = |ids: &[usize]| {
            read.iter().for_each(|r| r.store(0, Ordering::Relaxed));
            ids.iter().for_each(|&id| read[id].store(500, Ordering::Relaxed));
        };
        let seen = || (t.read(VEH_ATTACK, 5), t.read(GAME_MENU_ACCEPT, 5));
        // An app with nothing to accept: still browsing.
        game(&[VEH_ATTACK, GAME_MENU_CANCEL]);
        t.browsing();
        assert_eq!(seen(), (false, true));
        // A call; the phone just coming up; no phone.
        for (ids, up) in [(&[VEH_ATTACK, GAME_MENU_CANCEL, PHONE_REJECT][..], true), (&[VEH_ATTACK], true), (&[VEH_ATTACK, GAME_MENU_CANCEL], false)] {
            game(ids);
            tracking.store(if up { PHONE_READS } else { 0 }, Ordering::Relaxed);
            t.browsing();
            assert_eq!(seen(), (true, false), "{ids:?} {up}");
        }
    }
}
