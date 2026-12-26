//! The code search (find.rs) and truekeys.rs against a real darner_native.dll, mapped without
//! running it (DARNER_NATIVE = its path; skipped without).
use radio_mouse::find::{self, Places};
use radio_mouse::truekeys::{self as tk, TrueKeys};
#[link(name = "kernel32")]
extern "system" { fn LoadLibraryExW(p: *const u16, f: usize, flags: u32) -> usize; }

/// Darner v2026.12.25.01, by its TimeDateStamp: the places as read in the disassembly.
const KNOWN: (u32, Places) = (
    0x6B2E_F002,
    Places {
        read: 0x20B_AC28,
        frame: 0x187_5BDC,
        tracking: 0x20A_4FFC,
        map_seen: 0x20B_40B0,
        drag: [0x20B_40A4, 0x20B_407C, 0x20B_4080, 0x20B_40C8, 0x20B_40CC],
        readable_jump: Some(0xD6_9C0D),
    },
);

#[test]
fn the_places_are_found() {
    let Ok(path) = std::env::var("DARNER_NATIVE") else { return };
    let wide: Vec<u16> = path.encode_utf16().chain([0]).collect();
    unsafe {
        let base = LoadLibraryExW(wide.as_ptr(), 0, 1); // DONT_RESOLVE_DLL_REFERENCES
        assert_ne!(base, 0, "{}", std::io::Error::last_os_error());
        let at = find::in_module(base).expect("a truekeys the add-on can read");
        println!("{at:X?}");
        let pe = base + (base as *const u32).add(0xF).read_unaligned() as usize;
        if ((pe + 8) as *const u32).read_unaligned() == KNOWN.0 {
            assert_eq!(at, KNOWN.1);
        }
        let t = TrueKeys::within(base).unwrap();
        let word = |at: usize| ((base + at) as *mut u32).as_mut().unwrap();
        // Its own first values: FRAME 1, nothing dragged.
        assert_eq!((*word(at.frame), *word(at.drag[0])), (1, 0));
        assert!(!t.read(tk::STICK_UP, 5));
        *word(at.frame) = 100;
        *word(at.read + 4 * tk::STICK_UP) = 96;
        assert!(t.read(tk::STICK_UP, 5) && !t.read(tk::STICK_UP, 3) && !t.read(tk::SELECTION_NEXT, 5));
        t.drag(0.01, -0.02);
        t.drag(0.01, -0.02);
        let f = |i: usize| f32::from_bits(*word(at.drag[i]));
        assert_eq!((*word(at.drag[0]), f(1), f(2)), (1, 0.5, 0.5));
        assert!((f(3) - 0.52).abs() < 1e-6 && (f(4) - 0.46).abs() < 1e-6);
        *word(at.tracking) = 1;
        assert!(!t.phone_up());
        *word(at.tracking) = 65;
        assert!(t.phone_up());
        // The address check goes the quick way, once.
        let jump = (base + at.readable_jump.unwrap()) as *const [u8; 2];
        assert!(t.quick_checks());
        assert_eq!(jump.read_unaligned(), [0x90, 0x90]);
        assert!(!t.quick_checks());
        // The key look-up, found by its name.
        assert!(tk::redirect_keys(base, 0x1111, 0x2222) && tk::redirect_keys(base, 0x1111, 0x2222) && !tk::redirect_keys(base, 0x1111, 0x3333));
        // And the one for the arrow cursor.
        assert!(tk::redirect(base, b"LoadCursorW", 0x1111, 0x2222) && !tk::redirect(base, b"LoadCursorX", 0x1111, 0x2222));
    }
}
