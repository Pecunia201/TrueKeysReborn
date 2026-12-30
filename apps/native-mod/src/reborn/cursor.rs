//! The mouse pointer in shops and the wardrobe: a picture drawn here, in a small window of its own over the game,
//! where the Windows cursor is hidden. On the title's menus the same picture is the Windows cursor itself.

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

/// The arrow, its tip first; 1 = the picture's side.
const SHAPE: [(f32, f32); 4] = [(0.10, 0.06), (0.153, 0.944), (0.384, 0.623), (0.778, 0.583)];
const SHADE: f32 = 0.06; // the soft dark one around it
const GREY: f32 = 212.0;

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
                let (rgb, a) = if d <= 0.0 {
                    ([GREY; 3], 1.0)
                } else {
                    ([12.0; 3], 0.6 * (1.0 - d / SHADE).max(0.0))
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


/// Its side for a game picture this high.
fn side(height: i32) -> usize {
    (height.max(0) as usize * 26 / 1080).clamp(18, 80)
}
fn tip(side: usize) -> i32 {
    (SHAPE[0].0 * side as f32) as i32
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
#[repr(C)]
struct IconInfo {
    icon: i32,
    tip: [u32; 2],
    mask: usize,
    colour: usize,
}
#[link(name = "user32")]
unsafe extern "system" {
    fn GetClientRect(hwnd: usize, rect: *mut [i32; 4]) -> i32;
    fn ClientToScreen(hwnd: usize, point: *mut [i32; 2]) -> i32;
    fn SetThreadDpiAwarenessContext(context: isize) -> isize;
    fn CreateWindowExW(ex: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, w: i32, h: i32, parent: usize, menu: usize, inst: usize, p: usize) -> usize;
    fn ShowWindow(hwnd: usize, how: i32) -> i32;
    fn SetWindowPos(hwnd: usize, after: isize, x: i32, y: i32, w: i32, h: i32, flags: u32) -> i32;
    fn UpdateLayeredWindow(hwnd: usize, to: usize, at: *const [i32; 2], size: *const [i32; 2], from: usize, src: *const [i32; 2], key: u32, blend: *const [u8; 4], flags: u32) -> i32;
    fn PeekMessageW(msg: *mut [usize; 6], hwnd: usize, from: u32, to: u32, remove: u32) -> i32;
    fn CreateIconIndirect(info: *const IconInfo) -> usize;
    fn DispatchMessageW(msg: *const [usize; 6]) -> isize;
}
#[link(name = "gdi32")]
unsafe extern "system" {
    fn CreateCompatibleDC(dc: usize) -> usize;
    fn CreateDIBSection(dc: usize, info: *const BitmapInfo, usage: u32, bits: *mut *mut u8, section: usize, offset: u32) -> usize;
    fn SelectObject(dc: usize, object: usize) -> usize;
    fn CreateBitmap(w: i32, h: i32, planes: u32, bits: u32, data: *const u8) -> usize;
    fn DeleteObject(object: usize) -> i32;
    fn DeleteDC(dc: usize) -> i32;
}
#[link(name = "dwmapi")]
unsafe extern "system" {
    fn DwmFlush() -> i32;
}

/// The game's window while the pointer is to show over it (0: it isn't), and where (0..1, f32 bits).
static OVER: AtomicUsize = AtomicUsize::new(0);
static AT: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];
static STARTED: AtomicBool = AtomicBool::new(false);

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

/// The same arrow as a Windows cursor, for a window this high; 0 if it cannot be made. One per size, kept: the
/// window may still show it.
pub fn for_menus(high: i32) -> usize {
    static MADE: Mutex<Vec<(usize, usize)>> = Mutex::new(Vec::new());
    let side = side(high);
    let mut made = MADE.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(&(_, cursor)) = made.iter().find(|m| m.0 == side) {
        return cursor;
    }
    // SAFETY: the picture is `side` by `side`.
    let cursor = unsafe { windows_cursor(side) };
    if cursor == 0 {
        tracing::warn!(side, "menu mouse: our arrow could not be made, Windows' own shows");
    }
    made.push((side, cursor));
    cursor
}

unsafe fn windows_cursor(side: usize) -> usize {
    let (n, p) = (side as i32, picture(side, false));
    // The picture's alpha shapes it; the mask has to be there, and is all clear.
    let clear = vec![0xffu8; side.div_ceil(16) * 2 * side];
    let mask = CreateBitmap(n, n, 1, 1, clear.as_ptr());
    let colour = CreateBitmap(n, n, 1, 32, p.as_ptr());
    let mut cursor = 0;
    if mask != 0 && colour != 0 {
        cursor = CreateIconIndirect(&IconInfo { icon: 0, tip: [tip(side) as u32; 2], mask, colour });
    }
    for bitmap in [mask, colour] {
        if bitmap != 0 {
            DeleteObject(bitmap);
        }
    }
    cursor
}

/// The window's thread: a picture that lets every click through and never takes the focus.
unsafe fn run() {
    SetThreadDpiAwarenessContext(-4); // real pixels
    let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
    // Topmost, no taskbar button, layered, click-through, never active; a popup.
    let make = || CreateWindowExW(0x0808_00A8, class.as_ptr(), std::ptr::null(), 0x8000_0000, 0, 0, 1, 1, 0, 0, 0, 0);
    let w = make();
    if w == 0 {
        return;
    }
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
    fn the_arrow_is_grey_and_clear_around() {
        let p = picture(64, false);
        let at = |x: f32, y: f32| { let i = ((y * 64.0) as usize * 64 + (x * 64.0) as usize) * 4; [p[i + 2], p[i + 1], p[i], p[i + 3]] };
        assert_eq!(at(0.30, 0.45), [212, 212, 212, 255]);
        assert_eq!(at(0.95, 0.95)[3], 0);
        assert_eq!(at(0.02, 0.9)[3], 0);
        // Premultiplied: no colour above its alpha.
        assert!(picture(34, true).chunks(4).all(|c| c[..3].iter().all(|&v| v <= c[3])));
    }

    #[test]
    fn the_menus_arrow_is_a_windows_cursor_made_once_for_each_size() {
        let (small, big) = (for_menus(1080), for_menus(2160));
        assert!(small != 0 && big != 0 && small != big, "{}", std::io::Error::last_os_error());
        assert_eq!((for_menus(1080), for_menus(2160)), (small, big));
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
