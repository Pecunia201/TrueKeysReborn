//! Loads the add-on (`addon/`: the mouse for the phone, the radio and the character switch) when its
//! DLL is in the game's folder, and hands it what it reads (truekeys-controls' addon_api.rs). Without
//! the file nothing happens. Hosts that have truekeys built in (Darner) load the add-on themselves.

use truekeys_host::{fs, log, native, win};

const FILE: &str = "radio-mouse.dll";
const ATTACH: &str = "radio_mouse_attach";

static LOAD_LIBRARY_W: win::Lazy = win::Lazy::new("kernel32.dll", "LoadLibraryW");

/// Once, on a game thread, after the controls started.
pub fn load() {
    // A Windows DLL with imports of its own: nothing for a host without Windows.
    if native::on() || fs::stamp(FILE) == 0 {
        return;
    }
    let f = LOAD_LIBRARY_W.get();
    if f == 0 {
        return;
    }
    let path = fs::path(FILE);
    // SAFETY: LoadLibraryW's documented signature, with a null-terminated path.
    let module = unsafe { core::mem::transmute::<usize, extern "system" fn(*const u16) -> usize>(f)(path.as_ptr()) };
    if module == 0 {
        log::line(format_args!("add-on: {FILE} could not be loaded"));
        return;
    }
    // SAFETY: a loaded module's export table.
    let attach = unsafe { win::exported(module, ATTACH) };
    if attach == 0 {
        log::line(format_args!("add-on: {FILE} has no {ATTACH} (an older version?)"));
        return;
    }
    let api = truekeys_controls::runtime::addon_api();
    // SAFETY: the export's signature (addon/src/lib.rs); it copies the structure.
    let took = unsafe { core::mem::transmute::<usize, extern "system" fn(*const truekeys_controls::addon_api::AddonApi) -> i32>(attach)(&api) };
    log::line(format_args!("add-on: {FILE} loaded{}", if took == 0 { ", but it is for another truekeys version" } else { "" }));
}
