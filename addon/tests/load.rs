//! Loads the built DLL as Darner does and checks GetRawInputData still answers through it.
use std::ffi::c_void;
#[link(name = "kernel32")]
extern "system" { fn LoadLibraryW(p: *const u16) -> *mut c_void; }
#[link(name = "user32")]
extern "system" { fn GetRawInputData(h: isize, c: u32, d: *mut u8, s: *mut u32, hs: u32) -> u32; }

#[test]
fn loads_and_passes_calls_on() {
    let mut buf = [0u8; 64];
    let mut size = 64;
    let before = unsafe { GetRawInputData(0x1234, 0x1000_0003, buf.as_mut_ptr(), &mut size, 24) };
    let dll = std::env::var("RADIO_MOUSE_DLL").expect("RADIO_MOUSE_DLL");
    let wide: Vec<u16> = dll.encode_utf16().chain([0]).collect();
    assert!(!unsafe { LoadLibraryW(wide.as_ptr()) }.is_null(), "{}", std::io::Error::last_os_error());
    size = 64;
    let after = unsafe { GetRawInputData(0x1234, 0x1000_0003, buf.as_mut_ptr(), &mut size, 24) };
    assert_eq!((before, after), (u32::MAX, u32::MAX));
    let log = std::fs::read_to_string(std::path::Path::new(&dll).with_file_name("radio-mouse.log")).unwrap();
    assert!(log.contains("loaded"), "{log}");
}
