//! What truekeys hands over (crates/runtime/src/addon.rs) is taken, and only from the same version.
use radio_mouse::addon_api::{AddonApi, VERSION};
use radio_mouse::radio_mouse_attach;
use radio_mouse::truekeys::{self as tk, TrueKeys};
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed};

static READ: [AtomicU32; 0x400] = [const { AtomicU32::new(0) }; 0x400];
static FRAME: AtomicU32 = AtomicU32::new(100);
static TRACKING: AtomicU32 = AtomicU32::new(1);
static SEEN: AtomicU64 = AtomicU64::new(7);
static DRAG: [AtomicU32; 5] = [const { AtomicU32::new(0) }; 5];
static KEY: AtomicUsize = AtomicUsize::new(0x1111);
static RAW: AtomicUsize = AtomicUsize::new(0x2222);

#[test]
fn the_places_handed_over_are_used() {
    let api = AddonApi {
        size: size_of::<AddonApi>() as u32,
        version: VERSION,
        game: 0x1_4000_0000,
        read: READ.as_ptr(),
        actions: READ.len(),
        frame: &FRAME,
        tracking: &TRACKING,
        map_seen: &SEEN,
        drag: [&DRAG[0], &DRAG[1], &DRAG[2], &DRAG[3], &DRAG[4]],
        key_state: &KEY,
        raw_input: &RAW,
    };
    unsafe {
        for other in [AddonApi { version: VERSION + 1, ..api }, AddonApi { size: 8, ..api }] {
            assert_eq!(radio_mouse_attach(&other), 0);
        }
        assert_eq!((radio_mouse_attach(std::ptr::null()), KEY.load(Relaxed)), (0, 0x1111), "left alone");
        assert_eq!(radio_mouse_attach(&api), 1);
        assert_ne!(KEY.load(Relaxed), 0x1111, "the keys go through the add-on");
        assert_ne!(RAW.load(Relaxed), 0x2222, "user32 isn't hooked here: the mouse too");
        let t = TrueKeys::attached(&api).unwrap();
        READ[tk::STICK_UP].store(96, Relaxed);
        assert!(t.read(tk::STICK_UP, 5) && !t.read(tk::STICK_UP, 3) && !t.read(0x400, 5));
        assert!(!t.phone_up() && t.map_seen() == 7);
        TRACKING.store(65, Relaxed);
        assert!(t.phone_up() && !t.quick_checks());
        t.drag(0.01, -0.02);
        t.drag(0.01, -0.02);
        let f = |i: usize| f32::from_bits(DRAG[i].load(Relaxed));
        assert_eq!((DRAG[0].load(Relaxed), f(1), f(2)), (1, 0.5, 0.5));
        assert!((f(3) - 0.52).abs() < 1e-6 && (f(4) - 0.46).abs() < 1e-6);
    }
}
