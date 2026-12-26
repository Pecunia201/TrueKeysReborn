//! What truekeys hands to an add-on DLL (radio-mouse, in `addon/`): where the variables it reads are.
//! The add-on includes this very file, so the two can't differ in one build; `VERSION` and `size` tell
//! when they come from different ones. Only core, no other module: both sides compile it.

use core::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize};

/// Raised with every change to [`AddonApi`].
pub const VERSION: u32 = 1;

/// Handed to the add-on's export `radio_mouse_attach`. Everything it points at lives as long as the
/// process.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct AddonApi {
    pub size: u32,
    pub version: u32,
    /// Where the game's image is (hosts may map it themselves: then it isn't the process' own exe).
    pub game: usize,
    /// The frame each action was last read in; `actions` of them.
    pub read: *const AtomicU32,
    pub actions: usize,
    pub frame: *const AtomicU32,
    pub tracking: *const AtomicU32,
    /// Changes while the world map is up.
    pub map_seen: *const AtomicU64,
    /// A queued drag of the map: on, from x, from y, to x, to y (screen 0..1, f32 bits).
    pub drag: [*const AtomicU32; 5],
    /// The address truekeys calls for `GetAsyncKeyState`.
    pub key_state: *const AtomicUsize,
    /// The address it calls for `GetRawInputData` (0: it gets the mouse another way).
    pub raw_input: *const AtomicUsize,
}
