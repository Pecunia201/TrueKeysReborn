//! A mouse pointer on a shop's camera screens and in the wardrobe, where the mouse only turned the camera: what is under
//! it gets the focus ([`super::hover`]), the left button takes it, the wheel scrolls the list and the right button goes
//! back. With the middle button held the mouse is the camera's as before, its buttons the zoom. The same in a vehicle, at
//! the tuner's and the motorcycle shop's.

use super::{cursor, hover, lock, now_ms};
use crate::native_live;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;

/// Screens opening and closing turn nearly every action on for a moment.
const SETTLE_MS: u64 = 200;
/// How long a key is pressed for a click.
const PRESS_MS: u64 = 80;
/// The arrows, W A S D, Enter, Space, Backspace: they move the list on without the pointer.
const LIST_KEYS: [u32; 11] = [0x25, 0x26, 0x27, 0x28, 0x57, 0x41, 0x53, 0x44, 0x0D, 0x20, 0x08];

#[derive(Default)]
struct Panel {
    since: Option<u64>,
    at: (f32, f32),
}

impl Panel {
    const fn new() -> Self {
        Self { since: None, at: (0.0, 0.0) }
    }

    /// `up`: such a screen has the mouse. Returns whether it has had it for a while.
    fn update(&mut self, up: bool, now: u64) -> bool {
        if up && self.since.is_none() {
            self.at = (0.25, 0.45); // the lists are on the left
        }
        self.since = up.then(|| self.since.unwrap_or(now));
        self.since.is_some_and(|t| now.saturating_sub(t) >= SETTLE_MS)
    }

    /// Mouse counts, as pixels of a picture 1080 high.
    fn shift(&mut self, (dx, dy): (i32, i32), aspect: f32) {
        let to = |at: f32, d: i32, size: f32| (at + d as f32 / size).clamp(0.0, 0.999);
        self.at = (to(self.at.0, dx, 1080.0 * aspect.max(0.1)), to(self.at.1, dy, 1080.0));
    }
}

/// The wheel where a list does not scroll: one row a notch, no two closer than `every` ms. What is turned meanwhile
/// adds up to one more at most.
struct Rows {
    turned: i32,
    next: u64,
}

impl Rows {
    const fn new() -> Self {
        Self { turned: 0, next: 0 }
    }

    /// `by`: 120 a notch, more than 0 = up. Returns the key to press: up?
    fn step(&mut self, by: i32, now: u64, every: u64) -> Option<bool> {
        if by.signum() * self.turned.signum() < 0 {
            self.turned = 0;
        }
        self.turned = self.turned.saturating_add(by).clamp(-120, 120);
        if now < self.next || self.turned.abs() < 120 {
            return None;
        }
        self.next = now + every;
        Some(std::mem::take(&mut self.turned) > 0)
    }
}

/// The smallest box the pointer is in. Boxes: x, y, width, height.
pub fn under(boxes: &[[f32; 4]], (x, y): (f32, f32)) -> Option<usize> {
    let has = |b: &[f32; 4]| x >= b[0] && x < b[0] + b[2] && y >= b[1] && y < b[1] + b[3];
    (0..boxes.len()).filter(|&i| has(&boxes[i])).min_by(|&a, &b| (boxes[a][2] * boxes[a][3]).total_cmp(&(boxes[b][2] * boxes[b][3])))
}

struct State {
    panel: Panel,
    rows: Rows,
    up: bool,
    left: bool,
    right: bool,
    keys: [bool; LIST_KEYS.len()],
}

static STATE: Mutex<State> = Mutex::new(State { panel: Panel::new(), rows: Rows::new(), up: false, left: false, right: false, keys: [false; LIST_KEYS.len()] });
/// The screen is up and the mouse is the pointer's (for the menus' thread), and where the pointer is.
static UP: AtomicBool = AtomicBool::new(false);
static AT: [AtomicU32; 2] = [const { AtomicU32::new(0) }; 2];
/// There is something to point at: the pointer shows.
static OUT: AtomicBool = AtomicBool::new(false);
/// The keys pressed for the mouse: accept, back, up, down; and until when.
static KEYS: [AtomicU32; 4] = [const { AtomicU32::new(0) }; 4];
static UNTIL: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];

/// Such a screen is up, whoever has the mouse.
static MIRROR: AtomicBool = AtomicBool::new(false);

pub fn mirror() -> bool {
    MIRROR.load(Relaxed)
}

/// When this screen came (0: none is up), and whether it has had something to point at.
static CAME: AtomicU64 = AtomicU64::new(0);
static LISTED: AtomicBool = AtomicBool::new(false);
/// Its prompts are drawn once, as it comes: before the pointer is out, which takes this long (ms) at most.
const COMES_MS: u64 = 1500;

/// Whether the mouse is a pointer on the screen that is up, or is about to be: the left button takes, the right one goes
/// back. Not on one without a list, where its buttons zoom.
pub fn points() -> bool {
    mirror() && will_point(LISTED.load(Relaxed), now_ms().saturating_sub(CAME.load(Relaxed)))
}

fn will_point(listed: bool, up_for: u64) -> bool {
    listed || up_for < COMES_MS
}

fn down(vk: u32) -> bool {
    // SAFETY: a plain query.
    unsafe { GetAsyncKeyState(vk as i32) < 0 }
}

/// The first of `keys` that is a plain key of the keyboard.
pub fn plain(keys: Option<&Vec<u32>>) -> u32 {
    keys.and_then(|keys| keys.iter().copied().find(|&vk| matches!(vk, 0x08 | 0x09 | 0x0C..=0xFF))).unwrap_or(0)
}

/// Each frame, before the mouse is given to anything: `mirror`, a shop's camera screen or the wardrobe is up. Whether
/// the pointer has the mouse.
pub fn step(mirror: bool) -> bool {
    let now = now_ms();
    let window = if mirror && super::super::native_input::our_window_in_front() { crate::window::in_front() } else { None };
    let mut s = lock(&STATE);
    if MIRROR.swap(mirror, Relaxed) != mirror {
        CAME.store(now, Relaxed);
        LISTED.store(false, Relaxed);
    }
    let up = s.panel.update(window.is_some(), now);
    if up && !s.up {
        hover::PANEL_ITEMS.store(0, Relaxed);
        for flag in [&hover::PANEL_CLICK, &hover::PANEL_TAKE] {
            flag.store(false, Relaxed);
        }
        for turns in [&hover::PANEL_TURN, &hover::PANEL_STEP] {
            turns.store(0, Relaxed);
        }
        s.rows = Rows::new();
        // Held as the screen came: no click there.
        (s.left, s.right) = (true, true);
        native_live::read(|live| {
            let button = |name: &str| crate::native_input::pad_source(name).and_then(|source| live.buttons.get(&source));
            for (key, keys) in KEYS.iter().zip([button("A"), button("B"), Some(&live.shop_list[0]), Some(&live.shop_list[1])]) {
                key.store(plain(keys), Relaxed);
            }
        });
    }
    s.up = up;
    let ours = up && !down(0x04);
    UP.store(ours, Relaxed);
    let out = ours && hover::PANEL_ITEMS.load(Relaxed) > 0;
    if OUT.swap(out, Relaxed) != out {
        tracing::info!(on = out, "shop / wardrobe: the mouse is a pointer (middle button held: the camera's)");
    }
    LISTED.fetch_or(out, Relaxed);
    larp_hle::native::set_shop_pointer(out);
    let (left, right) = (down(0x01), down(0x02));
    let (left_was, right_was) = (std::mem::replace(&mut s.left, left), std::mem::replace(&mut s.right, right));
    let keys = LIST_KEYS.map(down);
    let used = keys.iter().zip(std::mem::replace(&mut s.keys, keys)).any(|(&k, was)| k && !was);
    let Some((hwnd, (wide, high))) = window.filter(|_| out) else {
        cursor::show(0);
        UNTIL.iter().for_each(|until| until.store(0, Relaxed));
        return false;
    };
    s.panel.shift(larp_hle::native::mouse_delta(), if high > 0 { wide as f32 / high as f32 } else { 16.0 / 9.0 });
    let at = s.panel.at;
    AT[0].store(at.0.to_bits(), Relaxed);
    AT[1].store(at.1.to_bits(), Relaxed);
    cursor::move_to(at);
    cursor::show(hwnd as usize);
    if left && !left_was {
        hover::PANEL_CLICK.store(true, Relaxed);
    }
    if hover::PANEL_TAKE.swap(false, Relaxed) {
        UNTIL[0].store(now + PRESS_MS, Relaxed);
    }
    // Back for as long as it is held: leaving the wardrobe wants it held.
    if right && (!right_was || now < UNTIL[1].load(Relaxed)) {
        UNTIL[1].store(now + PRESS_MS, Relaxed);
    }
    if let Some(up) = s.rows.step(hover::PANEL_STEP.swap(0, Relaxed), now, 260) {
        UNTIL[if up { 2 } else { 3 }].store(now + PRESS_MS, Relaxed);
    }
    if used && !left {
        hover::panel_keys(now);
    }
    true
}

/// Whether the mouse presses the key `vk` now.
pub fn presses(vk: u32) -> bool {
    OUT.load(Relaxed) && vk != 0 && (0..4).any(|n| KEYS[n].load(Relaxed) == vk && now_ms() < UNTIL[n].load(Relaxed))
}

/// The wheel's notches (up positive), if they are the pointer's.
pub fn wheel(notches: i32) -> bool {
    let ours = OUT.load(Relaxed);
    if ours {
        hover::PANEL_TURN.fetch_add(notches * 120, Relaxed);
    }
    ours
}

pub fn up() -> bool {
    UP.load(Relaxed)
}

/// On the menus' thread, before their input job.
pub fn before() {
    if up() {
        let at = |n: usize| f32::from_bits(AT[n].load(Relaxed));
        let now = now_ms();
        hover::panel((at(0), at(1)), now, &mut |line| tracing::info!("{line}"));
        hover::keep(now);
    }
}

/// And after it: the list stays where the mouse has it.
pub fn after() {
    if up() {
        hover::keep(now_ms());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_counts_once_it_stays_and_the_pointer_keeps_to_the_picture() {
        let mut p = Panel::default();
        assert!(!p.update(true, 1000) && !p.update(false, 1100) && !p.update(true, 1200));
        assert!(p.update(true, 1400));
        p.shift((192, -108), 16.0 / 9.0);
        assert!((p.at.0 - 0.35).abs() < 1e-4 && (p.at.1 - 0.35).abs() < 1e-4, "{:?}", p.at);
        assert!(p.update(true, 1500) && p.at.0 > 0.3, "stays where it is");
        p.shift((-9000, 9000), 1.0);
        assert_eq!(p.at, (0.0, 0.999));
        assert!(!p.update(false, 1600));
    }

    #[test]
    fn its_prompts_show_the_mouse_as_it_comes_and_while_it_has_a_list() {
        assert!(will_point(false, 250), "drawn before the pointer is out");
        assert!(will_point(true, 60_000));
        assert!(!will_point(false, COMES_MS), "no list: the buttons zoom");
    }

    #[test]
    fn the_wheel_goes_a_row_at_a_time() {
        let mut r = Rows::new();
        assert_eq!((r.step(120, 1000, 250), r.step(0, 1008, 250)), (Some(true), None));
        // A fast spin: one more, not all of them.
        assert!((0..10).all(|i| r.step(120, 1010 + i, 250).is_none()));
        assert_eq!((r.step(0, 1250, 250), r.step(0, 1600, 250)), (Some(true), None));
        // The other way counts at once; small steps add up to a notch.
        assert_eq!((r.step(60, 1700, 250), r.step(-60, 1710, 250), r.step(-60, 1720, 250)), (None, None, Some(false)));
    }

    #[test]
    fn the_smallest_box_under_the_pointer_counts() {
        let b = [[0.0, 0.0, 100.0, 100.0], [10.0, 10.0, 20.0, 20.0], [50.0, 50.0, 5.0, 5.0]];
        assert_eq!((under(&b, (15.0, 15.0)), under(&b, (40.0, 15.0)), under(&b, (100.0, 5.0))), (Some(1), Some(0), None));
    }

    #[test]
    fn the_shipped_keys_can_be_pressed_for_the_mouse() {
        let live = native_live::parse(crate::native_input::DEFAULT_BINDINGS, crate::native_input::pad_source);
        let key = |name: &str| plain(live.buttons.get(&crate::native_input::pad_source(name).unwrap()));
        assert_eq!((key("A"), plain(Some(&live.shop_list[0])), plain(Some(&live.shop_list[1]))), (0x20, 0x57, 0x53));
        assert!(matches!(key("B"), 0x11 | 0xA2));
        assert_eq!(plain(Some(&vec![0x02, 0x0A])), 0, "no mouse button, no wheel");
    }
}
