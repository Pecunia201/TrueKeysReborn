//! The add-on's own mouse pointer: a picture drawn here, shown as the Windows cursor in menus
//! (truekeys asks `load` for the arrow) and in a small window of its own over the game where the
//! host keeps the Windows cursor hidden (shops, the wardrobe).

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Duration;

/// The arrow, its tip first; 1 = the picture's side.
const SHAPE: [(f32, f32); 7] = [(0.10, 0.03), (0.10, 0.80), (0.26, 0.65), (0.38, 0.95), (0.49, 0.90), (0.37, 0.61), (0.58, 0.59)];
const EDGE: f32 = 0.022; // the light line inside its outline
const SHADE: f32 = 0.04; // the soft dark one around it
const FROM: [f32; 3] = [92.0, 36.0, 130.0]; // dark purple at the tip ...
const TO: [f32; 3] = [52.0, 18.0, 92.0]; // ... to darker

/// How far a point is from the outline: below 0 inside.
fn distance(x: f32, y: f32) -> f32 {
    let (mut best, mut inside) = (f32::INFINITY, false);
    for (i, &(ax, ay)) in SHAPE.iter().enumerate() {
        let (bx, by) = SHAPE[(i + 1) % SHAPE.len()];
        let (ex, ey, px, py) = (bx - ax, by - ay, x - ax, y - ay);
        let t = ((px * ex + py * ey) / (ex * ex + ey * ey)).clamp(0.0, 1.0);
        best = best.min((px - ex * t).hypot(py - ey * t));
        if (ay > y) != (by > y) && x < ex * (y - ay) / ey + ax {
            inside = !inside;
        }
    }
    if inside { -best } else { best }
}

/// The picture, `side` pixels wide and high, top row first: blue, green, red, alpha. `premultiplied`
/// as a layered window wants it; a cursor wants it plain.
pub fn picture(side: usize, premultiplied: bool) -> Vec<u8> {
    const N: usize = 4;
    let mut out = Vec::with_capacity(side * side * 4);
    for py in 0..side {
        for px in 0..side {
            let mut sum = [0.0f32; 4]; // colours times alpha, alpha
            for s in 0..N * N {
                let at = |p: usize, k: usize| (p as f32 + (k as f32 + 0.5) / N as f32) / side as f32;
                let (x, y) = (at(px, s % N), at(py, s / N));
                let d = distance(x, y);
                let (rgb, a) = if d < -EDGE {
                    let t = ((x + y) / 1.1).clamp(0.0, 1.0);
                    (std::array::from_fn(|i| FROM[i] + (TO[i] - FROM[i]) * t), 1.0)
                } else if d <= 0.0 {
                    ([226.0, 214.0, 240.0], 1.0)
                } else {
                    ([12.0; 3], 0.4 * (1.0 - d / SHADE).max(0.0))
                };
                for i in 0..3 {
                    sum[i] += rgb[i] * a;
                }
                sum[3] += a;
            }
            let alpha = sum[3] / (N * N) as f32;
            let colour = |i: usize| {
                let c = if sum[3] > 0.0 { sum[i] / sum[3] } else { 0.0 };
                (if premultiplied { c * alpha } else { c }).round() as u8
            };
            out.extend([colour(2), colour(1), colour(0), (alpha * 255.0).round() as u8]);
        }
    }
    out
}

/// The light on a tab that is pointed at: a pale patch leaning as the tabs do, as `picture`.
pub fn patch(w: usize, h: usize) -> Vec<u8> {
    let lean = h as f32 * 0.17;
    let mut out = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        let left = lean * (1.0 - (y as f32 + 0.5) / h as f32);
        for x in 0..w {
            let at = x as f32 + 0.5;
            let inside = (at - left + 0.5).min(left + w as f32 - lean - at + 0.5).clamp(0.0, 1.0);
            out.extend([(56.0 * inside) as u8; 4]); // white, a good fifth of it
        }
    }
    out
}

/// Its side for a game picture this high.
fn side(height: i32) -> usize {
    (height.max(0) as usize * 38 / 1080).clamp(24, 96)
}
fn tip(side: usize) -> i32 {
    (SHAPE[0].0 * side as f32) as i32
}

#[repr(C)]
struct IconInfo {
    icon: i32,
    x: u32,
    y: u32,
    mask: usize,
    colour: usize,
}
#[repr(C)]
struct BitmapInfo {
    size: u32,
    w: i32,
    h: i32,
    planes: u16,
    bits: u16,
    rest: [u32; 7],
}
#[link(name = "user32")]
extern "system" {
    fn CreateIconIndirect(info: *const IconInfo) -> usize;
    fn LoadCursorW(module: usize, name: usize) -> usize;
    fn GetSystemMetrics(what: i32) -> i32;
    fn GetClientRect(hwnd: usize, rect: *mut [i32; 4]) -> i32;
    fn ClientToScreen(hwnd: usize, point: *mut [i32; 2]) -> i32;
    fn SetThreadDpiAwarenessContext(context: isize) -> isize;
    fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: usize, menu: usize, inst: usize, p: usize) -> usize;
    fn ShowWindow(hwnd: usize, how: i32) -> i32;
    fn SetWindowPos(hwnd: usize, after: isize, x: i32, y: i32, w: i32, h: i32, flags: u32) -> i32;
    fn UpdateLayeredWindow(hwnd: usize, to: usize, at: *const [i32; 2], size: *const [i32; 2], from: usize, src: *const [i32; 2], key: u32, blend: *const [u8; 4], flags: u32) -> i32;
    fn PeekMessageW(msg: *mut [usize; 6], hwnd: usize, from: u32, to: u32, remove: u32) -> i32;
    fn DispatchMessageW(msg: *const [usize; 6]) -> isize;
}
#[link(name = "gdi32")]
extern "system" {
    fn CreateBitmap(w: i32, h: i32, planes: u32, bits: u32, data: *const u8) -> usize;
    fn CreateCompatibleDC(dc: usize) -> usize;
    fn CreateDIBSection(dc: usize, info: *const BitmapInfo, usage: u32, bits: *mut *mut u8, section: usize, offset: u32) -> usize;
    fn SelectObject(dc: usize, object: usize) -> usize;
    fn DeleteObject(object: usize) -> i32;
    fn DeleteDC(dc: usize) -> i32;
}
#[link(name = "dwmapi")]
extern "system" {
    fn DwmFlush() -> i32;
}

/// `cursor = off` in radio-mouse.ini.
pub static OFF: AtomicBool = AtomicBool::new(false);
static CURSOR: AtomicUsize = AtomicUsize::new(0);
const ARROW: usize = 32512;

/// LoadCursorW as truekeys sees it: the arrow is the picture from here.
pub unsafe extern "system" fn load(module: usize, name: usize) -> usize {
    if module == 0 && name == ARROW && !OFF.load(Ordering::Relaxed) {
        let mut have = CURSOR.load(Ordering::Acquire);
        if have == 0 {
            have = create(side(GetSystemMetrics(1)));
            // Made twice at the same moment: the first one stays.
            have = CURSOR.compare_exchange(0, have, Ordering::AcqRel, Ordering::Acquire).map_or_else(|first| first, |_| have);
        }
        if have != 0 {
            return have;
        }
    }
    LoadCursorW(module, name)
}

unsafe fn create(side: usize) -> usize {
    let s = side as i32;
    let colour = CreateBitmap(s, s, 1, 32, picture(side, false).as_ptr());
    let mask = CreateBitmap(s, s, 1, 1, vec![0u8; side.div_ceil(16) * 2 * side].as_ptr());
    let t = tip(side) as u32;
    let made = CreateIconIndirect(&IconInfo { icon: 0, x: t, y: t, mask, colour });
    DeleteObject(colour);
    DeleteObject(mask);
    made
}

/// The game's window while the pointer is to show over it (0: it isn't), and where (0..1, f32 bits).
static OVER: AtomicUsize = AtomicUsize::new(0);
static AT: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];
static STARTED: AtomicBool = AtomicBool::new(false);

/// The tab to light: x, y, width, height in shares of the picture.
static LIGHT: Mutex<Option<[f32; 4]>> = Mutex::new(None);
pub fn light(at: Option<[f32; 4]>) {
    if let Ok(mut l) = LIGHT.lock() {
        *l = at;
    }
}

pub fn move_to((x, y): (f32, f32)) {
    AT[0].store(x.to_bits(), Ordering::Relaxed);
    AT[1].store(y.to_bits(), Ordering::Relaxed);
}
pub fn show(hwnd: usize) {
    OVER.store(hwnd, Ordering::Release);
    if hwnd != 0 && !STARTED.swap(true, Ordering::AcqRel) {
        std::thread::spawn(|| unsafe { run() });
    }
}

/// The window's thread: a picture that lets every click through and never takes the focus.
unsafe fn run() {
    SetThreadDpiAwarenessContext(-4); // real pixels
    let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
    // Topmost, no taskbar button, layered, click-through, never active; a popup.
    let make = || CreateWindowExW(0x0808_00A8, class.as_ptr(), std::ptr::null(), 0x8000_0000, 0, 0, 1, 1, 0, 0, 0, 0);
    let (w, light) = (make(), make());
    if w == 0 {
        return;
    }
    let mut lit: Option<[i32; 4]> = None;
    let (mut shown, mut drawn, mut last) = (false, 0, [i32::MIN; 2]);
    loop {
        let mut msg = [0usize; 6];
        while PeekMessageW(&mut msg, 0, 0, 0, 1) != 0 {
            DispatchMessageW(&msg);
        }
        let game = OVER.load(Ordering::Acquire);
        let (mut r, mut o) = ([0i32; 4], [0i32; 2]);
        if game == 0 || GetClientRect(game, &mut r) == 0 || ClientToScreen(game, &mut o) == 0 {
            if std::mem::replace(&mut shown, false) {
                ShowWindow(w, 0);
                ShowWindow(light, 0);
                lit = None;
            }
            std::thread::sleep(Duration::from_millis(15));
            continue;
        }
        let side = side(r[3]);
        if drawn != side && draw(w, side, side, &picture(side, true)) {
            drawn = side;
        }
        let share = |i: usize| f32::from_bits(AT[i].load(Ordering::Relaxed));
        let at = [o[0] + (share(0) * r[2] as f32) as i32 - tip(side), o[1] + (share(1) * r[3] as f32) as i32 - tip(side)];
        if !shown || at != last {
            // Topmost; size kept, not activated, shown.
            SetWindowPos(w, -1, at[0], at[1], 0, 0, 0x0001 | 0x0010 | 0x0040);
            (shown, last) = (true, at);
        }
        let tab = LIGHT.lock().ok().and_then(|l| *l).map(|t| {
            let px = |share: f32, i: usize| (share * r[2 + i % 2] as f32).round() as i32;
            [o[0] + px(t[0], 0), o[1] + px(t[1], 1), px(t[2], 0), px(t[3], 1)]
        });
        let tab = tab.filter(|t| light != 0 && (4..4000).contains(&t[2]) && (4..1000).contains(&t[3]));
        if tab != lit {
            match tab {
                Some([x, y, wide, high]) => {
                    if lit.is_none_or(|l| l[2..] != [wide, high]) {
                        draw(light, wide as usize, high as usize, &patch(wide as usize, high as usize));
                    }
                    // Right under the cursor's window.
                    SetWindowPos(light, w as isize, x, y, 0, 0, 0x0001 | 0x0010 | 0x0040);
                }
                None => drop(ShowWindow(light, 0)),
            }
            lit = tab;
        }
        // Once per picture on the screen.
        if DwmFlush() != 0 {
            std::thread::sleep(Duration::from_millis(8));
        }
    }
}

/// `p`: the window's picture, premultiplied.
unsafe fn draw(w: usize, wide: usize, high: usize, p: &[u8]) -> bool {
    let (wide, high) = (wide as i32, high as i32);
    let dc = CreateCompatibleDC(0);
    let info = BitmapInfo { size: 40, w: wide, h: -high, planes: 1, bits: 32, rest: [0; 7] };
    let mut bits = std::ptr::null_mut();
    let bitmap = CreateDIBSection(dc, &info, 0, &mut bits, 0, 0);
    let mut done = false;
    if bitmap != 0 && !bits.is_null() {
        std::ptr::copy_nonoverlapping(p.as_ptr(), bits, p.len());
        let old = SelectObject(dc, bitmap);
        // By each pixel's alpha.
        done = UpdateLayeredWindow(w, 0, std::ptr::null(), &[wide, high], dc, &[0, 0], 0, &[0, 0, 255, 1], 2) != 0;
        SelectObject(dc, old);
    }
    if bitmap != 0 {
        DeleteObject(bitmap);
    }
    DeleteDC(dc);
    done
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_arrow_is_coloured_inside_white_at_its_line_and_clear_around() {
        let p = picture(64, false);
        let at = |x: f32, y: f32| { let i = ((y * 64.0) as usize * 64 + (x * 64.0) as usize) * 4; [p[i + 2], p[i + 1], p[i], p[i + 3]] };
        let [r, g, b, a] = at(0.22, 0.45);
        assert!(b > r && r > g && a == 255, "{r} {g} {b} {a}");
        assert_eq!(at(0.95, 0.95)[3], 0);
        assert_eq!(at(0.02, 0.9)[3], 0);
        assert!(at(0.112, 0.4)[..3].iter().all(|&v| v > 150), "its line {:?}", at(0.112, 0.4));
        // Premultiplied: no colour above its alpha.
        assert!(picture(34, true).chunks(4).all(|c| c[..3].iter().all(|&v| v <= c[3])));
    }

    #[test]
    fn the_patch_leans_and_is_see_through() {
        let p = patch(100, 40);
        let at = |x: usize, y: usize| p[(y * 100 + x) * 4 + 3];
        assert_eq!((at(0, 0), at(99, 39), at(50, 20)), (0, 0, 56));
        assert!(at(99, 0) > 40 && at(0, 39) > 40);
    }

    #[test]
    fn truekeys_gets_this_cursor_for_the_arrow_only() {
        unsafe {
            let ours = load(0, ARROW);
            assert!(ours != 0 && ours != LoadCursorW(0, ARROW) && ours == load(0, ARROW));
            assert_eq!(load(0, 32513), LoadCursorW(0, 32513));
        }
    }

    #[test]
    fn the_window_over_the_game_can_be_drawn() {
        unsafe {
            let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
            let w = CreateWindowExW(0x0808_00A8, class.as_ptr(), std::ptr::null(), 0x8000_0000, 0, 0, 1, 1, 0, 0, 0, 0);
            assert!(w != 0 && draw(w, 34, 34, &picture(34, true)), "{}", std::io::Error::last_os_error());
        }
    }
}
