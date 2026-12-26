//! radio-mouse: the mouse for menus truekeys leaves to the wheel or the keys.
//! - Radio menu open (Q): sideways = stations, up / down = its tabs; the camera stays.
//! - Character picker (left Alt): sideways = the next one; the camera stays.
//! - A call coming in: left button answers, right button declines.
//! - Weapon wheel: letting go of Tab takes what the mouse points at.
//! - Phone: the app or message the mouse moves to is picked at once (hover.rs), by key presses
//!   where there is no list; left Ctrl puts it away.
//! - Shops, the wardrobe: a pointer, the left button takes what it is on, the wheel scrolls.
//! - World map: W A S D move it as fast on the screen at any zoom.
//!
//! In the game, two calls and a table entry of its menus lead through hover.rs, as they do through
//! truekeys. Otherwise its code is not touched. In this process, user32's GetRawInputData goes
//! through `hook`; truekeys' key look-ups go through `key_state`, which can show it the Insert and
//! End keys (truekeys.ini gives them their meaning), the Home key (the wheel's, for Tab) and hide a click that answered a call; and a
//! thread watches the keys and truekeys' own variables (truekeys.rs).

/// truekeys' own file: what it hands over.
#[path = "../../crates/controls/src/addon_api.rs"]
pub mod addon_api;
pub mod call;
pub mod find;
pub mod hover;
pub mod keys;
pub mod list;
pub mod map;
pub mod phone;
pub mod pointer;
pub mod camera;
pub mod cursor;
pub mod panel;
pub mod steps;
pub mod truekeys;
pub mod wheel;

use call::{Call, Now, Press};
use keys::{Held, Keys};
use phone::Phone;
use std::ffi::c_void;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, AtomicU8, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use steps::{Counts, Mode, Step, Steps};
use truekeys::{self as tk, TrueKeys};
use wheel::Wheel;

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(name: *const u16) -> usize;
    fn GetProcAddress(module: usize, name: *const u8) -> usize;
    fn VirtualProtect(at: *mut c_void, size: usize, protect: u32, old: *mut u32) -> i32;
    fn GetModuleHandleExW(flags: u32, name: *const c_void, module: *mut usize) -> i32;
    fn GetModuleFileNameW(module: usize, out: *mut u16, size: u32) -> u32;
    fn GetTickCount64() -> u64;
    fn GetCurrentProcessId() -> u32;
}
#[link(name = "user32")]
extern "system" {
    fn GetForegroundWindow() -> usize;
    fn GetWindowThreadProcessId(hwnd: usize, pid: *mut u32) -> u32;
    fn PostMessageW(hwnd: usize, msg: u32, w: usize, l: isize) -> i32;
    fn GetAsyncKeyState(vk: i32) -> i16;
    fn GetRegisteredRawInputDevices(out: *mut RawDevice, count: *mut u32, size: u32) -> u32;
    fn GetClientRect(hwnd: usize, rect: *mut [i32; 4]) -> i32;
}

/// RAWINPUTDEVICE.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct RawDevice {
    page: u16,
    usage: u16,
    flags: u32,
    window: usize,
}

type GetRaw = unsafe extern "system" fn(isize, u32, *mut u8, *mut u32, u32) -> u32;
const RID_INPUT: u32 = 0x1000_0003;
const RID_HEADER: u32 = 0x1000_0005;
const WM_INPUT: u32 = 0x00FF;
const WM_MOUSEWHEEL: u32 = 0x020A;
/// The handle of the mouse packet made here (the second step of a diagonal), and its movement.
const OURS: isize = 0x5AD1_0A0D;
static OURS_X: AtomicI32 = AtomicI32::new(0);
static OURS_Y: AtomicI32 = AtomicI32::new(0);

static ORIGINAL: AtomicUsize = AtomicUsize::new(0);
static SELF: AtomicUsize = AtomicUsize::new(0);
/// What the mouse is for: 0 the game, 1 radio, 2 characters, 3 the phone, 4 nothing for a moment,
/// 5 the pointer in a shop or the wardrobe.
static MODE: AtomicU8 = AtomicU8::new(0);
static WINDOW: AtomicUsize = AtomicUsize::new(0);
/// Until when (ms) truekeys sees the Insert / End / Delete key down. It hands such a key on to the
/// game as well, if [native] has an action on it: only keys whose action no screen here reads.
static INSERT: AtomicU64 = AtomicU64::new(0);
static END: AtomicU64 = AtomicU64::new(0);
static DELETE: AtomicU64 = AtomicU64::new(0);
/// Whether such a screen may be up (hover.rs looks for its items), the pointer, movement for it.
static PANEL: AtomicBool = AtomicBool::new(false);
static POINTER: Mutex<(f32, f32)> = Mutex::new((0.0, 0.0));
static POINTER_MOVE: Mutex<(i32, i32)> = Mutex::new((0, 0));
/// Until when (ms) truekeys sees the middle / back / forward button, the up / down arrow: [shop].
static SHOP: AtomicU64 = AtomicU64::new(0);
static TAB_LEFT: AtomicU64 = AtomicU64::new(0);
static TAB_RIGHT: AtomicU64 = AtomicU64::new(0);
static UP: AtomicU64 = AtomicU64::new(0);
static DOWN: AtomicU64 = AtomicU64::new(0);
/// The wheel's key (Home) and the click on what it points at.
static HOME: AtomicBool = AtomicBool::new(false);
static CLICK: AtomicU64 = AtomicU64::new(0);
/// Mouse movement and wheel notches so far.
static TRAVEL: AtomicU64 = AtomicU64::new(0);
static NOTCHES: AtomicU64 = AtomicU64::new(0);
/// Movement with the phone up, for hover.rs, since when (ms) it waits, and what is for the keys.
static PHONE: Mutex<(i32, i32, u64)> = Mutex::new((0, 0, 0));
static PHONE_KEYS: Mutex<(i32, i32)> = Mutex::new((0, 0));
static PHONE_COUNTS: AtomicI32 = AtomicI32::new(PHONE_DEFAULT);
const PHONE_DEFAULT: i32 = 70;
/// Movement and time for a step in apps of big pictures (the gallery, photos).
static BIG_COUNTS: AtomicI32 = AtomicI32::new(120);
static BIG_GAP: AtomicI32 = AtomicI32::new(200);
static NOTES: AtomicU64 = AtomicU64::new(0);
/// Mouse buttons truekeys must not see: 1 left, 2 right.
static KEEP: AtomicU8 = AtomicU8::new(0);
static LOGGED: [AtomicBool; 2] = [AtomicBool::new(false), AtomicBool::new(false)];

struct State {
    mode: Option<Mode>,
    steps: Steps,
    phone: Phone,
    /// The last packet read (handle, movement, when) and the movement given for it: some are read
    /// twice. Windows uses a handle again for later packets.
    last: ((isize, i32, i32), u64),
    left: (i32, i32),
    counts: Counts,
}
const COUNTS: Counts = Counts { radio: 120, tabs: 150, switch: 85 };
static STATE: Mutex<Option<State>> = Mutex::new(None);

fn beside(name: &str) -> Option<PathBuf> {
    let mut buf = [0u16; 1024];
    // SAFETY: a buffer of the length given.
    let n = unsafe { GetModuleFileNameW(SELF.load(Ordering::Relaxed), buf.as_mut_ptr(), 1024) } as usize;
    (n > 0 && n < 1024).then(|| PathBuf::from(String::from_utf16_lossy(&buf[..n])).with_file_name(name))
}

fn log(line: &str) {
    use std::io::Write;
    if let Some(mut f) = beside("radio-mouse.log").and_then(|p| std::fs::OpenOptions::new().append(true).create(true).open(p).ok()) {
        let _ = writeln!(f, "{line}");
    }
}

/// A line for the log from the UI's thread, not without end.
fn note(line: &str) {
    if NOTES.fetch_add(1, Ordering::Relaxed) < 200 {
        log(line);
    }
}

/// The movement waiting for the phone, taken: (dx, dy), now, counts for one item.
fn phone_motion() -> Option<((i32, i32), u64, i32)> {
    if MODE.load(Ordering::Acquire) != 3 {
        return None;
    }
    let (x, y, _) = std::mem::take(&mut *PHONE.lock().ok()?);
    // SAFETY: a plain query.
    let now = unsafe { GetTickCount64() };
    ((x, y) != (0, 0) || hover::due(now)).then(|| ((x, y), now, PHONE_COUNTS.load(Ordering::Relaxed)))
}

/// The pointer in a shop or the wardrobe, while one is up, and now.
fn panel_pointer() -> Option<((f32, f32), u64)> {
    if !PANEL.load(Ordering::Acquire) {
        return None;
    }
    // SAFETY: a plain query.
    Some((*POINTER.lock().ok()?, unsafe { GetTickCount64() }))
}

/// Movement for the phone's own keys, one step at a time (phone.rs).
fn phone_keys(x: i32, y: i32) {
    if let Ok(mut p) = PHONE_KEYS.lock() {
        *p = (p.0.saturating_add(x), p.1.saturating_add(y));
    }
}

fn settings() -> String {
    beside("radio-mouse.ini").and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default()
}

/// `name = number` from radio-mouse.ini, read each time a menu opens.
fn setting(text: &str, name: &str, default: i32) -> i32 {
    text.lines()
        .filter_map(|l| l.split('#').next()?.split_once('='))
        .find(|(k, _)| k.trim() == name)
        .and_then(|(_, v)| v.trim().parse().ok())
        .filter(|v| (10..=5000).contains(v))
        .unwrap_or(default)
}

/// GetAsyncKeyState as truekeys sees it.
unsafe extern "system" fn key_state(vk: i32) -> i16 {
    let real = GetAsyncKeyState(vk);
    let shown = |until: &AtomicU64| if GetTickCount64() < until.load(Ordering::Relaxed) { i16::MIN } else { real };
    match vk {
        1 | 2 if KEEP.load(Ordering::Relaxed) & vk as u8 != 0 => 0,
        1 => shown(&CLICK),
        4 => shown(&SHOP),
        5 => shown(&TAB_LEFT),
        6 => shown(&TAB_RIGHT),
        0x26 => shown(&UP),
        0x28 => shown(&DOWN),
        0x24 if HOME.load(Ordering::Relaxed) => i16::MIN,
        0x2D => shown(&INSERT),
        0x23 => shown(&END),
        0x2E => shown(&DELETE),
        _ => real,
    }
}

const PRESS_MS: u64 = 100;
/// One press of a key in a shop.
const KEY_MS: u64 = 70;
/// At most: it is let go as soon as the game has answered.
const TAB_KEY_MS: u64 = 100;
fn press(key: &AtomicU64) {
    press_for(key, PRESS_MS);
}
fn press_for(key: &AtomicU64, ms: u64) {
    // SAFETY: a plain query.
    key.store(unsafe { GetTickCount64() } + ms, Ordering::Relaxed);
}

/// The game's image, when truekeys handed it over (0: this process' own exe).
static GAME: AtomicUsize = AtomicUsize::new(0);
static ATTACHED: Mutex<Option<TrueKeys>> = Mutex::new(None);
/// Whether user32's GetRawInputData leads through `hook`.
static HOOKED: AtomicBool = AtomicBool::new(false);

/// Called by a truekeys built from this repository, right after it loaded this DLL
/// (crates/runtime/src/addon.rs). 0: another version of it, nothing is used.
///
/// # Safety
/// `api` points at truekeys' structure.
#[no_mangle]
pub unsafe extern "system" fn radio_mouse_attach(api: *const addon_api::AddonApi) -> i32 {
    let Some(t) = TrueKeys::attached(api) else {
        log("truekeys is of another version than this add-on: build both from the same source");
        return 0;
    };
    // GetAsyncKeyState as truekeys sees it goes through here: without it Tab opens no weapon wheel.
    (*(*api).key_state).store(key_state as *const () as usize, Ordering::Release);
    // Where user32 can't be hooked (Wine's functions start otherwise): truekeys' own way there.
    if !HOOKED.load(Ordering::Acquire) {
        let raw = &*(*api).raw_input;
        let real = raw.load(Ordering::Acquire);
        if real != 0 {
            ORIGINAL.store(real, Ordering::Release);
            raw.store(hook as *const () as usize, Ordering::Release);
            log("the mouse: through truekeys");
        }
    }
    let mut module = 0;
    // By an address in it, without holding on to it.
    if GetModuleHandleExW(6, (*api).frame.cast(), &mut module) != 0 {
        take_cursor(module);
    }
    GAME.store((*api).game, Ordering::Release);
    if let Ok(mut a) = ATTACHED.lock() {
        *a = Some(t);
    }
    log("truekeys handed its places over");
    1
}

/// Looks for truekeys in this process: one that handed its places over, Darner's, or one built into
/// another host.
#[derive(Default)]
struct Finder {
    started: Option<u64>,
    looked_at: u64,
    seen: Vec<usize>,
}

/// A truekeys that hands its places over does so right after loading this DLL; only then others.
const OTHERS_AFTER_MS: u64 = 3000;
const OTHERS_UNTIL_MS: u64 = 120_000;

impl Finder {
    /// None: not there yet. Some(None): there, but not one this add-on can read.
    fn step(&mut self, now: u64) -> Option<Option<TrueKeys>> {
        if let Some(t) = ATTACHED.lock().ok().and_then(|a| *a) {
            return Some(Some(t));
        }
        let since = now.saturating_sub(*self.started.get_or_insert(now));
        let darner: Vec<u16> = "darner_native.dll\0".encode_utf16().collect();
        // SAFETY: a null-terminated name.
        let base = unsafe { GetModuleHandleW(darner.as_ptr()) };
        if base != 0 {
            // First of all: without it Tab opens no weapon wheel (truekeys.ini has the wheel on Home).
            // SAFETY: a loaded module.
            if !unsafe { take_keys(base) } {
                log("truekeys' key look-up not found: Tab opens no weapon wheel (Home does), no calls or tabs by mouse");
            }
            // SAFETY: as above.
            unsafe { take_cursor(base) };
            let t = TrueKeys::within(base);
            log(if t.is_some() {
                "truekeys found in darner_native.dll"
            } else {
                "the truekeys in this Darner is one this add-on can't read: the radio goes by how long Q is held; calls, the Tab pick, the phone's mouse and the map's keys are off"
            });
            quick_checks(t);
            return Some(t);
        }
        if since < OTHERS_AFTER_MS || since > OTHERS_UNTIL_MS || now.saturating_sub(self.looked_at) < 1000 {
            return None;
        }
        self.looked_at = now;
        for m in find::modules() {
            if self.seen.contains(&m) {
                continue;
            }
            self.seen.push(m);
            if in_windows(m) {
                continue;
            }
            if let Some(t) = TrueKeys::within(m) {
                // SAFETY: a loaded module.
                if !unsafe { take_keys(m) } {
                    log("truekeys' key look-up not found: Tab opens no weapon wheel (Home does)");
                }
                // SAFETY: as above.
                unsafe { take_cursor(m) };
                log("truekeys found, built into this host");
                quick_checks(Some(t));
                return Some(Some(t));
            }
        }
        None
    }
}

/// Has the truekeys in the module ask `key_state` for the keys.
unsafe fn take_keys(module: usize) -> bool {
    let user32: Vec<u16> = "user32.dll\0".encode_utf16().collect();
    let real = GetProcAddress(GetModuleHandleW(user32.as_ptr()), c"GetAsyncKeyState".as_ptr().cast());
    tk::redirect_keys(module, real, key_state as *const () as usize)
}

/// Has the truekeys in the module show the cursor from here in menus.
unsafe fn take_cursor(module: usize) {
    if off("cursor") {
        cursor::OFF.store(true, Ordering::Relaxed);
        return;
    }
    let user32: Vec<u16> = "user32.dll\0".encode_utf16().collect();
    let real = GetProcAddress(GetModuleHandleW(user32.as_ptr()), c"LoadCursorW".as_ptr().cast());
    if !tk::redirect(module, b"LoadCursorW", real, cursor::load as *const () as usize) {
        log("menus keep the Windows cursor: truekeys' look-up of it was not found");
    }
}

/// Whether radio-mouse.ini says `name = off`.
fn off(name: &str) -> bool {
    settings().lines().filter_map(|l| l.split('#').next()?.split_once('=')).any(|(k, v)| k.trim() == name && v.trim() == "off")
}

/// Whether the module is one of Windows' own (no use looking in there).
fn in_windows(module: usize) -> bool {
    let mut buf = [0u16; 1024];
    // SAFETY: a buffer of the length given.
    let n = unsafe { GetModuleFileNameW(module, buf.as_mut_ptr(), 1024) } as usize;
    let windows = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into()).to_lowercase();
    String::from_utf16_lossy(&buf[..n.min(1024)]).to_lowercase().starts_with(&windows)
}

fn quick_checks(t: Option<TrueKeys>) {
    let Some(t) = t else { return };
    if settings().lines().any(|l| l.split('#').next().is_some_and(|l| l.replace(' ', "") == "quick_checks=off")) {
        log("messages: truekeys' slow address check is left as it is (radio-mouse.ini)");
    // SAFETY: a jump of truekeys' that was recognised by the code around it.
    } else if unsafe { t.quick_checks() } {
        log("messages: truekeys checks addresses the quick way");
    } else {
        log("messages: truekeys' address check is not the code expected, left as it is");
    }
}

/// Watches the keys, only while a window of this process is in front.
fn watch() {
    let mut keys = Keys::default();
    let mut call = Call::default();
    let mut camera = camera::Camera::default();
    let mut phone_at = 0;
    let mut truekeys = None;
    let mut finder = Finder::default();
    let mut map = MapKeys::default();
    let mut wheel = Wheel::default();
    let mut back_was = false;
    let mut list = list::List::default();
    let mut panel = panel::Panel::default();
    let (mut panel_was, mut panel_speed) = (false, None);
    let (mut rows, mut tabs, mut left_was) = (panel::Rows::default(), panel::Tabs::default(), false);
    let mut phone_was = false;
    let mut notches_was = 0;
    let mut keys_were = [false; 13];
    let mut hover = Hover::Waiting;
    loop {
        std::thread::sleep(Duration::from_millis(8));
        if truekeys.is_none() {
            // SAFETY: a plain query.
            truekeys = finder.step(unsafe { GetTickCount64() });
        }
        let t = truekeys.flatten();
        let mut pid = 0;
        // SAFETY: plain queries.
        let (hwnd, now) = unsafe {
            let front = GetForegroundWindow();
            let ours = front != 0 && GetWindowThreadProcessId(front, &mut pid) != 0 && pid == GetCurrentProcessId();
            (if ours { front } else { 0 }, GetTickCount64())
        };
        // SAFETY: a plain query.
        let down = |vk: i32| hwnd != 0 && unsafe { GetAsyncKeyState(vk) } < 0;
        WINDOW.store(hwnd, Ordering::Relaxed);
        let held = Held { q: down(0x51), alt: down(0xA4), tab: down(0x09), right_button: down(0x02) };
        // The radio menu reads these two together all the time, the weapon wheel only the second.
        let radio = t.map(|t| t.read(tk::STICK_UP, 5) && t.read(tk::SELECTION_NEXT, 5));
        let mode = keys.update(held, radio, now);
        let picking = wheel.update(
            wheel::Now {
                tab: held.tab,
                open: t.is_some_and(|t| t.read(tk::QUICK_USE, 5)),
                // The buttons, Ctrl, R and F do something with the item or leave it.
                click: [1, 2, 0xA2, 0x52, 0x46].into_iter().any(down),
                cycle: down(0x51) || down(0x45),
                travel: TRAVEL.load(Ordering::Relaxed),
                notches: NOTCHES.load(Ordering::Relaxed),
            },
            now,
        );
        HOME.store(picking.key, Ordering::Relaxed);
        if picking.click {
            press_for(&CLICK, wheel::CLICK_MS);
            log("wheel: took the item pointed at");
        }
        let phone_up = hwnd != 0 && t.is_some_and(TrueKeys::phone_up);
        let calling = t.is_some_and(|t| t.read(tk::PHONE_REJECT, 5) && tk::PLAY.iter().any(|&id| t.read(id, 5)));
        let phone = phone_up && !calling;
        // A shop, the wardrobe: the game reads a list's keys and nothing of play.
        let shop = t.is_some_and(|t| {
            [tk::GAME_MENU_ACCEPT, tk::GAME_MENU_CANCEL, tk::GAME_MENU_UP, tk::GAME_MENU_DOWN].iter().all(|&id| t.read(id, 5))
                && !tk::PLAY.iter().any(|&id| t.read(id, 5))
        });
        let shop = panel.update(hwnd != 0 && !phone_up && shop, now);
        if shop && !panel_was {
            hover::PANEL_ITEMS.store(0, Ordering::Relaxed);
            for f in [&hover::PANEL_CLICK, &hover::PANEL_TAKE] {
                f.store(false, Ordering::Relaxed);
            }
            hover::PANEL_TAB.store(0, Ordering::Relaxed);
            hover::PANEL_FAST.store(false, Ordering::Relaxed);
            hover::PANEL_TURN.store(0, Ordering::Relaxed);
            hover::PANEL_STEP.store(0, Ordering::Relaxed);
            (rows, tabs) = Default::default();
            hover::PANEL_WHEEL.store(setting(&settings(), "shop_wheel", 100), Ordering::Relaxed);
            panel_speed = (!off("shop_pointer")).then(|| setting(&settings(), "pointer_speed", 100) as f32 / 100.0);
            let _ = POINTER_MOVE.lock().map(|mut m| *m = (0, 0));
        }
        panel_was = shop;
        PANEL.store(shop && panel_speed.is_some(), Ordering::Release);
        // Only over something to point at.
        let pointing = shop && panel_speed.is_some() && hover::PANEL_ITEMS.load(Ordering::Relaxed) > 0;
        MODE.store(
            match mode {
                _ if picking.rest => 4,
                Some(Mode::Radio) => 1,
                Some(Mode::Switch) => 2,
                None if phone => 3,
                None if pointing => 5,
                None => 0,
            },
            Ordering::Release,
        );
        if let Some(speed) = panel_speed.filter(|_| pointing) {
            let by = POINTER_MOVE.lock().map(|mut m| std::mem::take(&mut *m)).unwrap_or_default();
            let mut r = [0; 4];
            // SAFETY: room for a RECT.
            let aspect = if unsafe { GetClientRect(hwnd, &mut r) } != 0 && r[3] > 0 { r[2] as f32 / r[3] as f32 } else { 16.0 / 9.0 };
            panel.shift(by, speed, aspect);
        }
        if let Ok(mut p) = POINTER.lock() {
            *p = panel.at;
        }
        cursor::move_to(panel.at);
        cursor::show(if pointing && !cursor::OFF.load(Ordering::Relaxed) { hwnd } else { 0 });
        // Enter accepts there and on the phone; with the pointer the left button and the wheel are the
        // list's ([panel] in truekeys.ini).
        if phone || shop {
            press(&END);
        }
        let left = down(1);
        let clicked = !std::mem::replace(&mut left_was, left) && left;
        if shop && panel_speed.is_some() {
            // The left button and the wheel are the pointer's: truekeys gets keys for them ([shop]).
            press(&SHOP);
        }
        if pointing {
            if clicked {
                hover::PANEL_CLICK.store(true, Ordering::Relaxed);
            }
            if hover::PANEL_TAKE.swap(false, Ordering::Relaxed) {
                press_for(&DELETE, KEY_MS);
            }
            let tab = |n: &AtomicUsize| n.load(Ordering::Relaxed).checked_sub(1);
            let to = tab(&hover::PANEL_TAB);
            if to.is_some() {
                hover::PANEL_TAB.store(0, Ordering::Relaxed);
                log(&format!("shop / wardrobe: tab {to:?} clicked, {:?} is on", tab(&hover::PANEL_TAB_ON)));
            }
            let (list, picture) = (hover::PANEL_LIST.load(Ordering::Relaxed), hover::PICTURES.load(Ordering::Acquire));
            match tabs.step(to, tab(&hover::PANEL_TAB_ON), list, picture, now) {
                Some(panel::TabKey::Press(right)) => press_for(if right { &TAB_RIGHT } else { &TAB_LEFT }, TAB_KEY_MS),
                Some(panel::TabKey::Release) => [&TAB_LEFT, &TAB_RIGHT].iter().for_each(|k| k.store(0, Ordering::Relaxed)),
                Some(panel::TabKey::There(keys, waited, ms)) => {
                    log(&format!("shop / wardrobe: there after {keys} keys, {ms} ms ({waited} without a new list)"));
                }
                None => {}
            }
            hover::PANEL_FAST.store(tabs.busy(), Ordering::Relaxed);
            if let Some(up) = rows.step(hover::PANEL_STEP.swap(0, Ordering::Relaxed), now, 260) {
                press_for(if up { &UP } else { &DOWN }, KEY_MS);
            }
        }
        // Backspace is back on the phone only; everywhere else that is Ctrl.
        let back = down(0x08);
        if !std::mem::replace(&mut back_was, back) && back && phone {
            press(&END);
            press(&DELETE);
        }
        if t.is_some() {
            hover.step(now);
        }
        if phone && !phone_was {
            let text = settings();
            PHONE_COUNTS.store(setting(&text, "phone_counts", PHONE_DEFAULT), Ordering::Relaxed);
            hover::LIST_COUNTS.store(setting(&text, "message_counts", 60), Ordering::Relaxed);
            hover::LIST_GAP.store(setting(&text, "message_gap_ms", 90), Ordering::Relaxed);
            BIG_COUNTS.store(setting(&text, "picture_counts", 120), Ordering::Relaxed);
            BIG_GAP.store(setting(&text, "picture_gap_ms", 200), Ordering::Relaxed);
        }
        // The arrows, W A S D, Enter, Space, Backspace, the buttons, the wheel.
        let notches = NOTCHES.load(Ordering::Relaxed);
        let wheel = std::mem::replace(&mut notches_was, notches) != notches;
        // Just pressed: one held (walking) is no news.
        let keys_now = [0x25, 0x26, 0x27, 0x28, 0x57, 0x41, 0x53, 0x44, 0x0D, 0x20, 0x08, 1, 2].map(down);
        let used = wheel || keys_now.iter().zip(std::mem::replace(&mut keys_were, keys_now)).any(|(&k, was)| k && !was);
        if phone {
            // Held, too: looked at once let go.
            let (up, dn) = (down(0x26) || down(0x57), down(0x28) || down(0x53));
            if up != dn {
                hover::went(if up { -1 } else { 1 }, now);
            }
        }
        if pointing && !wheel && used && !down(1) {
            hover::panel_keys(now);
        }
        if phone != phone_was || phone && used {
            hover::other_input(now);
        }
        if phone != phone_was {
            // Gone for a moment only (an app opening): still the same one.
            if phone && now.saturating_sub(phone_at) > 1500 {
                hover::other_phone();
            }
            for p in [&PHONE_KEYS] {
                let _ = p.lock().map(|mut p| *p = (0, 0));
            }
            let _ = PHONE.lock().map(|mut p| *p = (0, 0, 0));
        }
        phone_was = phone;
        if phone {
            phone_at = now;
        }
        if phone {
            phone_steps(hwnd, now);
        }
        let Some(t) = t else { continue };
        let menu = t.read(tk::GAME_MENU_ACCEPT, 5);
        let playing = tk::PLAY.iter().any(|&id| t.read(id, 5));
        let (pressed, keep) = call.update(
            Now {
                call: t.read(tk::PHONE_REJECT, 5) && playing && !menu,
                browsing: menu && !playing,
                playing: playing && !menu,
                left: down(1),
                right: down(2),
                key: [0x4E, 0x26, 0x08].into_iter().any(down),
            },
            now,
        );
        let listed = [tk::FRONTEND_NAV_UP, tk::FRONTEND_NAV_DOWN, tk::FRONTEND_ACCEPT].iter().all(|&id| t.read(id, 5));
        if list.update(hwnd != 0 && !phone_up && listed && !playing && !menu, now) {
            // Held for as long as the list is open.
            press(&INSERT);
        }
        // With the camera up the game waits for a picture or back, and nothing to accept.
        let (back, kept) = camera.update(!phone && t.read(tk::VIEWFINDER_TAKE_PHOTO, 5) && t.read(tk::GAME_MENU_CANCEL, 5) && !menu && !t.read(tk::VIEWFINDER_ENTER, 5), down(2) || back, now);
        // What a click there takes is the pointer's business.
        let beside = shop;
        KEEP.store(u8::from(keep[0] || beside) | u8::from(keep[1] || kept) << 1, Ordering::Relaxed);
        if back {
            // Both, as above: [panel]'s Delete goes back.
            press(&END);
            press(&DELETE);
            log("camera: back");
        }
        if let Some(p) = pressed {
            // Both with Insert down: truekeys.ini's [addon].
            press(&INSERT);
            press(if p == Press::Answer { &END } else { &DELETE });
            log(&format!("call: {p:?}"));
        }
        map.step(t, hwnd, [0x57, 0x53, 0x41, 0x44].map(down), down(1), now);
    }
}

/// Whether the phone's items can be picked directly.
enum Hover {
    Waiting,
    /// In; since when (ms) it has been used, with the mark file there until it has gone well.
    On(Option<u64>),
    Off,
}

/// There while the first picks of a session are made: still there at the next start means the game
/// stopped right then, and the picking stays off.
const MARK: &str = "radio-mouse-phone-trial.txt";

impl Hover {
    fn step(&mut self, now: u64) {
        match self {
            Self::Waiting => {
                if settings().lines().any(|l| l.split('#').next().is_some_and(|l| l.replace(' ', "") == "phone_direct=off")) {
                    *self = Self::Off;
                    log("phone: direct picking is off in radio-mouse.ini");
                    return;
                }
                if beside(MARK).is_some_and(|p| p.exists()) {
                    *self = Self::Off;
                    log("phone: the game stopped while items were picked directly last time, so it is off; delete radio-mouse-phone-trial.txt to try again");
                    return;
                }
                // SAFETY: the program's own image, checked before anything is changed.
                let done = unsafe {
                    let game = match GAME.load(Ordering::Acquire) {
                        0 => GetModuleHandleW(std::ptr::null()),
                        game => game,
                    };
                    if hover::game_matches(game) { hover::install(game) } else { Some(Err("another game version")) }
                };
                match done {
                    None => {}
                    Some(Ok(())) => {
                        *self = Self::On(None);
                        log("phone: direct picking is in");
                    }
                    Some(Err(e)) => {
                        *self = Self::Off;
                        log(&format!("phone: no direct picking ({e}): one step at a time"));
                    }
                }
            }
            Self::On(since) => {
                let picks = hover::PICKS.load(Ordering::Relaxed);
                match since {
                    None if picks > 0 => {
                        *since = Some(now);
                        let _ = beside(MARK).map(|p| std::fs::write(p, "Direct picking on the phone is being tried.\r\n"));
                    }
                    Some(at) if *at != u64::MAX && now.saturating_sub(*at) > 8000 && picks >= 3 => {
                        *at = u64::MAX;
                        let _ = beside(MARK).map(std::fs::remove_file);
                        log("phone: direct picking works");
                    }
                    _ => {}
                }
            }
            Self::Off => {}
        }
    }
}

/// The phone's steps by key: truekeys is given the movement for each as a mouse packet of its own.
fn phone_steps(hwnd: usize, now: u64) {
    // Not taken by the UI's thread: no direct picking.
    let waiting = PHONE.lock().ok().and_then(|mut p| (p.2 != 0 && now.saturating_sub(p.2) >= if hover::installed() { 100 } else { 0 }).then(|| std::mem::take(&mut *p)));
    if let Some((x, y, _)) = waiting {
        phone_keys(x, y);
    }
    let d = PHONE_KEYS.lock().map(|mut p| std::mem::take(&mut *p)).unwrap_or_default();
    let Some((x, y)) = STATE.lock().ok().and_then(|mut s| {
        let phone = &mut s.as_mut()?.phone;
        // truekeys.ini's phone_navigation_sensitivity = 0.45 takes 80 for a step: 100 is one for sure.
        let (counts, gap) = match hover::PACE.load(Ordering::Relaxed) {
            hover::CALM => (BIG_COUNTS.load(Ordering::Relaxed), BIG_GAP.load(Ordering::Relaxed) as u64),
            hover::QUICK => (hover::LIST_COUNTS.load(Ordering::Relaxed), phone::GAP_MS),
            _ => (80, phone::GAP_MS),
        };
        phone.second(now).or_else(|| if d == (0, 0) { None } else { phone.add(d, now, counts, 100, gap) })
    }) else { return };
    hover::went(y, now);
    OURS_X.store(x, Ordering::Relaxed);
    OURS_Y.store(y, Ordering::Release);
    // SAFETY: a list of the length given; posting a message.
    unsafe {
        PostMessageW(mouse_window().unwrap_or(hwnd), WM_INPUT, 0, OURS);
    }
}

/// The window this process has the raw mouse sent to, if a certain one.
unsafe fn mouse_window() -> Option<usize> {
    let mut all = [RawDevice::default(); 16];
    let mut count = all.len() as u32;
    let n = GetRegisteredRawInputDevices(all.as_mut_ptr(), &mut count, size_of::<RawDevice>() as u32);
    let n = if n == u32::MAX { 0 } else { n as usize };
    all.iter().take(n).find(|d| (d.page, d.usage) == (1, 2) && d.window != 0).map(|d| d.window)
}

/// The answer for the packet made here.
unsafe fn ours(command: u32, data: *mut u8, size: *mut u32) -> u32 {
    let len = match command {
        RID_INPUT => 48,
        RID_HEADER => 24,
        _ => return u32::MAX,
    };
    if size.is_null() {
        return u32::MAX;
    }
    if data.is_null() {
        *size = len;
        return 0;
    }
    if *size < len {
        *size = len;
        return u32::MAX;
    }
    let mut p = [0u8; 48]; // type 0: a mouse, relative
    p[4..8].copy_from_slice(&48u32.to_le_bytes());
    p[40..44].copy_from_slice(&OURS_Y.load(Ordering::Acquire).to_le_bytes());
    p[36..40].copy_from_slice(&OURS_X.load(Ordering::Relaxed).to_le_bytes());
    std::ptr::copy_nonoverlapping(p.as_ptr(), data, len as usize);
    len
}

/// W A S D on the world map.
#[derive(Default)]
struct MapKeys {
    seen: u64,
    seen_at: Option<u64>,
    since: Option<u64>,
    last: u64,
    speed: f32,
}

impl MapKeys {
    fn step(&mut self, t: TrueKeys, hwnd: usize, held: [bool; 4], dragging: bool, now: u64) {
        let seen = t.map_seen();
        if seen != self.seen {
            (self.seen, self.seen_at) = (seen, Some(now));
        }
        let up = self.seen_at.is_some_and(|at| now.saturating_sub(at) < 200);
        let dt = now.saturating_sub(std::mem::replace(&mut self.last, now));
        if !up || dragging || held == [false; 4] {
            self.since = None;
            return;
        }
        if self.since.is_none() {
            self.speed = setting(&settings(), "map_speed", 90) as f32 / 100.0;
        }
        let since = *self.since.get_or_insert(now);
        let mut r = [0; 4];
        // SAFETY: room for a RECT.
        let aspect = if unsafe { GetClientRect(hwnd, &mut r) } != 0 && r[3] > 0 { r[2] as f32 / r[3] as f32 } else { 16.0 / 9.0 };
        let (dx, dy) = map::shift(held, now - since, dt, self.speed, aspect);
        if (dx, dy) != (0.0, 0.0) {
            t.drag(dx, dy);
        }
    }
}

unsafe extern "system" fn hook(handle: isize, command: u32, data: *mut u8, size: *mut u32, header: u32) -> u32 {
    if handle == OURS {
        return ours(command, data, size);
    }
    let original: GetRaw = std::mem::transmute(ORIGINAL.load(Ordering::Acquire));
    let got = original(handle, command, data, size, header);
    if got == u32::MAX || got < 48 || data.is_null() || command != RID_INPUT || header != 24 {
        return got;
    }
    let mouse = MODE.load(Ordering::Acquire);
    let right_button = mouse == 1 && GetAsyncKeyState(2) < 0;
    let Some(step) = packet(&mut *(data as *mut [u8; 48]), handle, mouse, right_button, GetTickCount64()) else { return got };
    let mode = if mouse == 1 { Mode::Radio } else { Mode::Switch };
    match step {
        Step::Up => press(&INSERT),
        Step::Down => press(&END),
        Step::Left | Step::Right => station(step == Step::Left),
    }
    if !LOGGED[mode as usize].swap(true, Ordering::Relaxed) {
        log(&format!("first step: {mode:?} {step:?}"));
    }
    got
}

/// The next or previous station, by the wheel.
fn station(previous: bool) {
    let hwnd = WINDOW.load(Ordering::Relaxed);
    if hwnd != 0 {
        // Wheel up (+120) is the previous one: left.
        let delta: i16 = if previous { 120 } else { -120 };
        // SAFETY: posting a message.
        unsafe { PostMessageW(hwnd, WM_MOUSEWHEEL, usize::from(delta as u16) << 16, 0) };
    }
}

/// One RAWINPUT: what `mouse` (MODE) leaves of a mouse packet's movement, and the step it makes.
fn packet(data: &mut [u8; 48], handle: isize, mouse: u8, right_button: bool, now: u64) -> Option<Step> {
    let int = |at: usize| i32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]]);
    // A mouse (type 0) with relative movement.
    if int(0) != 0 || data[24] & 1 != 0 {
        return None;
    }
    let (dx, dy) = (int(36), int(40));
    let notch = data[29] & 4 != 0; // RI_MOUSE_WHEEL
    let Ok(mut guard) = STATE.lock() else { return None };
    let s = guard.get_or_insert_with(|| State { mode: None, steps: Steps::default(), phone: Phone::default(), last: ((0, 0, 0), 0), left: (0, 0), counts: COUNTS });
    let mode = match mouse {
        1 => Some(Mode::Radio),
        2 => Some(Mode::Switch),
        _ => None,
    };
    if s.mode != mode {
        s.mode = mode;
        s.steps = Steps::default();
        if mode.is_some() {
            let text = settings();
            s.counts = Counts {
                radio: setting(&text, "radio_counts", COUNTS.radio),
                tabs: setting(&text, "tab_counts", COUNTS.tabs),
                switch: setting(&text, "switch_counts", COUNTS.switch),
            };
        }
    }
    if mouse != 3 {
        s.phone = Phone::default();
    }
    let this = (handle, dx, dy);
    if this == s.last.0 && now.saturating_sub(s.last.1) <= 16 {
        if mouse != 0 {
            set_move(data, s.left);
        }
        return None;
    }
    TRAVEL.fetch_add(u64::from(dx.unsigned_abs()) + u64::from(dy.unsigned_abs()), Ordering::Relaxed);
    NOTCHES.fetch_add(u64::from(notch), Ordering::Relaxed);
    if notch && mouse == 5 {
        hover::PANEL_TURN.fetch_add(i32::from(i16::from_le_bytes([data[30], data[31]])), Ordering::Relaxed);
    }
    if notch && mouse == 3 {
        // The wheel's own number: more than 0 = away from the user, up.
        hover::went(-i32::from(i16::from_le_bytes([data[30], data[31]])), now);
    }
    let left = match mouse {
        0 => (dx, dy),
        3 => {
            if let Ok(mut p) = PHONE.lock() {
                *p = (p.0.saturating_add(dx), p.1.saturating_add(dy), if p.2 == 0 { now } else { p.2 });
            }
            (0, 0)
        }
        5 => {
            if let Ok(mut p) = POINTER_MOVE.lock() {
                *p = (p.0.saturating_add(dx), p.1.saturating_add(dy));
            }
            (0, 0)
        }
        _ => (0, 0), // the camera stays
    };
    (s.last, s.left) = ((this, now), left);
    if mouse != 0 {
        set_move(data, left);
    }
    // The right button in the radio menu: the wheel is on the left rail there, so no stations.
    s.steps.add(mode?, if right_button { 0 } else { dx }, dy, now, s.counts)
}

fn set_move(data: &mut [u8; 48], (x, y): (i32, i32)) {
    data[36..40].copy_from_slice(&x.to_le_bytes());
    data[40..44].copy_from_slice(&y.to_le_bytes());
}

/// user32's GetRawInputData is `jmp [slot]`; the slot is pointed at `hook`.
unsafe fn install() -> Result<(), &'static str> {
    let user32: Vec<u16> = "user32.dll\0".encode_utf16().collect();
    let f = GetProcAddress(GetModuleHandleW(user32.as_ptr()), c"GetRawInputData".as_ptr().cast());
    if f == 0 {
        return Err("GetRawInputData not found");
    }
    let code = (f as *const [u8; 7]).read_unaligned();
    let at = usize::from(code[0] == 0x48); // an optional REX.W
    if code[at..at + 2] != [0xFF, 0x25] {
        return Err("GetRawInputData does not start with the expected jump (hooked by another program?)");
    }
    let rel = ((f + at + 2) as *const i32).read_unaligned() as isize;
    let slot = (f + at + 6).wrapping_add_signed(rel);
    let mut old = 0;
    if VirtualProtect(slot as *mut c_void, 8, 4, &mut old) == 0 {
        return Err("the import slot could not be made writable");
    }
    let slot_ref = &*(slot as *const AtomicUsize);
    ORIGINAL.store(slot_ref.load(Ordering::Acquire), Ordering::Release);
    slot_ref.store(hook as *const () as usize, Ordering::Release);
    VirtualProtect(slot as *mut c_void, 8, old, &mut old);
    Ok(())
}

#[no_mangle]
extern "system" fn DllMain(module: usize, reason: u32, _: *mut c_void) -> i32 {
    if reason == 0 {
        // A normal end of the game: no crash to remember.
        let _ = beside(MARK).map(std::fs::remove_file);
    }
    if reason == 1 {
        SELF.store(module, Ordering::Relaxed);
        if let Some(p) = beside("radio-mouse.log") {
            let _ = std::fs::remove_file(p);
        }
        // SAFETY: user32 is loaded (this DLL imports it).
        match unsafe { install() } {
            Ok(()) => {
                HOOKED.store(true, Ordering::Release);
                log(concat!("radio-mouse ", env!("CARGO_PKG_VERSION"), " loaded"));
            }
            Err(e) => log(&format!(concat!("radio-mouse ", env!("CARGO_PKG_VERSION"), " loaded, without the mouse so far: {}"), e)),
        }
        // In any case: Tab needs it.
        std::thread::spawn(watch);
    }
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mouse(dx: i32, dy: i32) -> [u8; 48] {
        let mut b = [0u8; 48];
        b[36..40].copy_from_slice(&dx.to_le_bytes());
        b[40..44].copy_from_slice(&dy.to_le_bytes());
        b
    }

    #[test]
    fn packets_pass_untouched_with_no_menu_and_step_without_camera_in_one() {
        let mut b = mouse(200, 9);
        assert_eq!((packet(&mut b, 1, 0, false, 1000), b), (None, mouse(200, 9)));
        let mut b = mouse(200, 9);
        assert_eq!((packet(&mut b, 2, 1, false, 1010), b), (Some(Step::Right), mouse(0, 0)));
        let mut b = mouse(200, 9); // the same packet, read by another thread
        assert_eq!((packet(&mut b, 2, 1, false, 1012), b), (None, mouse(0, 0)));
        let mut b = mouse(-200, 9);
        assert_eq!((packet(&mut b, 3, 1, true, 2000), b), (None, mouse(0, 0)));
        let mut b = mouse(-200, 9);
        assert_eq!((packet(&mut b, 4, 2, false, 2500), b), (Some(Step::Left), mouse(0, 0)));
    }

    #[link(name = "user32")]
    extern "system" {
        fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: usize, menu: usize, inst: usize, p: usize) -> usize;
        fn RegisterRawInputDevices(d: *const RawDevice, n: u32, size: u32) -> i32;
        fn PeekMessageW(msg: *mut [usize; 6], hwnd: usize, from: u32, to: u32, remove: u32) -> i32;
    }

    /// The whole way of a diagonal by keys: one packet in, two steps out, each in a packet of its
    /// own sent where the raw mouse goes.
    #[test]
    fn a_diagonal_on_the_phone_reaches_the_raw_mouse_window_as_two_moves() {
        hover::PACE.store(hover::NORMAL, Ordering::Relaxed);
        let mut b = mouse(90, -80);
        assert_eq!((packet(&mut b, 21, 3, false, 50_000), b), (None, mouse(0, 0)));
        let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
        unsafe {
            let w = CreateWindowExW(0, class.as_ptr(), std::ptr::null(), 0, 0, 0, 0, 0, -3isize as usize, 0, 0, 0);
            assert_ne!(w, 0);
            let d = RawDevice { page: 1, usage: 2, flags: 0x100, window: w };
            assert_ne!(RegisterRawInputDevices(&d, 1, size_of::<RawDevice>() as u32), 0);
            assert_eq!(mouse_window(), Some(w));
            phone_steps(0, 50_100);
            phone_steps(0, 50_130);
            assert_eq!((OURS_X.load(Ordering::Relaxed), OURS_Y.load(Ordering::Relaxed)), (100, 0));
            phone_steps(0, 50_160);
            let mut msg = [0usize; 6];
            let mut found = 0;
            while PeekMessageW(&mut msg, w, WM_INPUT, WM_INPUT, 1) != 0 {
                found += u32::from(msg[3] as isize == OURS);
            }
            assert_eq!(found, 2);
            let (mut b, mut size) = ([1u8; 48], 0);
            assert_eq!((hook(OURS, RID_INPUT, std::ptr::null_mut(), &mut size, 24), size), (0, 48));
            assert_eq!(hook(OURS, RID_INPUT, b.as_mut_ptr(), &mut size, 24), 48);
            let mut want = mouse(0, -100);
            want[4] = 48;
            assert_eq!(b, want);
        }
    }

    #[test]
    fn keyboard_and_absolute_packets_are_left_alone() {
        let mut key = mouse(200, 9);
        key[0] = 1;
        let mut tablet = mouse(200, 9);
        tablet[24] = 1;
        for b in [key, tablet] {
            let mut c = b;
            assert_eq!((packet(&mut c, 9, 1, false, 1000), c), (None, b));
        }
    }

    #[test]
    fn truekeys_sees_the_shown_keys_and_not_the_kept_clicks() {
        let state = |vk| unsafe { key_state(vk) };
        press(&INSERT);
        assert!(state(0x2D) < 0 && state(0x23) >= 0);
        std::thread::sleep(Duration::from_millis(PRESS_MS + 40));
        assert!(state(0x2D) >= 0);
        KEEP.store(3, Ordering::Relaxed);
        assert_eq!((state(1), state(2)), (0, 0));
        KEEP.store(0, Ordering::Relaxed);
        press_for(&CLICK, 50);
        HOME.store(true, Ordering::Relaxed);
        assert!(state(1) < 0 && state(0x24) < 0);
        HOME.store(false, Ordering::Relaxed);
        assert!(state(0x24) >= 0);
    }

    #[test]
    fn settings_are_read_and_bad_ones_ignored() {
        let t = "# x\nradio_counts = 200 # slower\nswitch_counts = nope\n";
        assert_eq!(setting(t, "radio_counts", 150), 200);
        assert_eq!(setting(t, "switch_counts", 120), 120);
        assert_eq!(setting("", "radio_counts", 150), 150);
    }
}
