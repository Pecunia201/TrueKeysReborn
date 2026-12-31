//! Enter selects beside the select key (`A`, Space): in the title's menus, a shop or the wardrobe, the weapon wheel, the
//! vehicle menu, and at a scene's question. In play it is no key of ours: there Space jumps.
//!
//! A left click selects at a scene's question too (a fridge's or a shelf's list, a phone on a table), and the mouse wheel
//! goes up and down through it, as the D-pad: where the title has its attack off, shows the select button and not the
//! right trigger, which is the left mouse button's. So does a bed's alarm, which has the camera on beside its list.
//! The select button's prompt shows the left button there ([`shows`]).
//!
//! The phone has its own ([`crate::native_input`]), and so has a keypad ([`crate::keypad`]).

use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock, PoisonError};

use crate::native_input::action_hash;
use crate::native_live::{self, Live};

const ENTER: u32 = 0x0D;
const A: u32 = 0x3006;

const LEFT_MOUSE: u32 = 0x01;
const RT: u32 = 0x300c;
/// A prompt from this long (ms) before the question was seen is its own.
const EARLY_MS: (u64, u64) = (1500, 400);
/// One step of the mouse wheel: pressed, let go. The most that wait.
const NOTCH_MS: (u64, u64) = (70, 60);
const NOTCHES: i32 = 4;

/// Since when a scene asks with the attack off (0: it does not), and when a prompt of A and of the left button was last drawn.
static SINCE: AtomicU64 = AtomicU64::new(0);
static DRAWN: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
/// Nothing else has the left button now.
static FREE: AtomicBool = AtomicBool::new(false);
/// The mappings of the actions that tell ([`TELLS`]), from the scan: read as a prompt is drawn, which may be before the next.
static MAPPINGS: Mutex<Vec<(u32, u64)>> = Mutex::new(Vec::new());
/// The left button's press is ours, until it is let go.
static CLICK: AtomicBool = AtomicBool::new(false);
/// The key the click presses now, and else 0.
static CLICKS: AtomicU32 = AtomicU32::new(0);
/// The question is a menu's list (a fridge's): from the mapping scan.
static MENU_LIST: AtomicBool = AtomicBool::new(false);
/// The list is a bed's alarm: from the mapping scan.
static ALARM: AtomicBool = AtomicBool::new(false);
static PUSH: AtomicI32 = AtomicI32::new(0);
static NOTCH: Mutex<Notch> = Mutex::new(Notch { left: 0, way: 0, at: 0 });

/// A prompt is drawn, with these sources; `left`: it shows the left mouse button.
pub fn drawn(sources: &[u32], left: bool) {
    let now = crate::reborn::now_ms();
    for (at, is) in DRAWN.iter().zip([sources.contains(&A), left || sources.contains(&RT)]) {
        if is {
            at.store(now, Relaxed);
        }
    }
}

/// Whether a prompt of the left button's own was drawn lately.
pub fn left_asked() -> bool {
    let at = DRAWN[1].load(Relaxed);
    at != 0 && crate::reborn::now_ms().saturating_sub(at) < 3000
}

/// Whether the left button selects: the question is up `since`, its prompt was drawn, and none of the button's own.
fn clickable(since: u64, [a, left]: [u64; 2]) -> bool {
    since != 0 && a != 0 && a + EARLY_MS.0 >= since && (left == 0 || left + EARLY_MS.1 < since)
}

/// The mouse wheel's notches as presses, one after another (1 up, -1 down).
struct Notch {
    left: i32,
    way: i32,
    at: u64,
}

impl Notch {
    fn add(&mut self, notches: i32) {
        // Turned back: what was still to come the other way is not.
        self.left = if self.left.signum() * notches.signum() < 0 { notches } else { self.left + notches }.clamp(-NOTCHES, NOTCHES);
    }

    fn step(&mut self, now: u64) -> i32 {
        if now >= self.at + NOTCH_MS.0 + NOTCH_MS.1 && self.left != 0 {
            (self.way, self.at) = (self.left.signum(), now);
            self.left -= self.way;
        }
        if now < self.at + NOTCH_MS.0 { self.way } else { 0 }
    }
}

/// The mouse wheel turned.
pub fn wheel(notches: i32) {
    if LIST.load(Relaxed) && notches != 0 {
        NOTCH.lock().unwrap_or_else(PoisonError::into_inner).add(notches);
    }
}

/// A list a click selects in is up.
static LIST: AtomicBool = AtomicBool::new(false);

/// Each frame, after [`step`]. `held`: the left button is, in front; `free`: nothing else has it or the mouse.
pub fn click(held: bool, free: bool) {
    static PRESS: Mutex<Press> = Mutex::new(Press { was: false, ours: None });
    let since = SINCE.load(Relaxed);
    let bed = ALARM.load(Relaxed);
    let list = free && clickable(since, [0, 1].map(|n| DRAWN[n].load(Relaxed)));
    FREE.store(free, Relaxed);
    if LIST.swap(list, Relaxed) != list && list {
        tracing::info!("native input: a list or a question of the title's: the left button selects, the mouse wheel goes through it");
    }
    let now = PRESS.lock().unwrap_or_else(PoisonError::into_inner).step(list.then_some(if MENU_LIST.load(Relaxed) { Place::Menu } else { Place::Question }), held);
    // Ours to its end: what comes after the choice does not hear it (a punch).
    CLICK.store(held && (now.is_some() || CLICK.load(Relaxed)), Relaxed);
    CLICKS.store(now.map_or(0, |place| native_live::read(|live| key_of(live, place))), Relaxed);
    let way = {
        let mut notch = NOTCH.lock().unwrap_or_else(PoisonError::into_inner);
        if !list {
            *notch = Notch { left: 0, way: 0, at: 0 };
        }
        notch.step(crate::reborn::now_ms())
    };
    // A menu's list goes by the stick, as with W and S (the player, 2026-12-30); a scene's and the alarm by the D-pad.
    let menu = MENU_LIST.load(Relaxed) && !bed;
    larp_hle::native::set_list_pad(if menu { 0 } else { way });
    PUSH.store(if menu { way } else { 0 }, Relaxed);
}

/// The mouse wheel's push of the left stick in a menu's list (down is +), if there is one now.
pub fn stick() -> Option<f32> {
    Some(PUSH.load(Relaxed)).filter(|&way| way != 0).map(|way| -way as f32)
}

/// Whether the press of `vk` is the list's: nothing else hears it.
pub fn took(vk: u32) -> bool {
    vk & 0xff == LEFT_MOUSE && CLICK.load(Relaxed)
}

/// A scene asks for its A press (from the mapping scan).
static ASKS: AtomicBool = AtomicBool::new(false);
/// The key Enter presses now, else 0.
static KEY: AtomicU32 = AtomicU32::new(0);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Place {
    VehicleMenu,
    /// A menu, a shop, the wardrobe, the weapon wheel.
    Menu,
    Question,
}

#[derive(Default)]
struct Press {
    was: bool,
    ours: Option<Place>,
}

impl Press {
    /// Where Enter selects now. A press begun elsewhere is not one; it ends with the place, so what comes after does not
    /// hear it (Space would jump as a menu closes).
    fn step(&mut self, place: Option<Place>, held: bool) -> Option<Place> {
        self.ours = if held && (self.ours.is_some() || !self.was) { place } else { None };
        self.was = held;
        self.ours
    }
}

fn question() -> u32 {
    static H: OnceLock<u32> = OnceLock::new();
    *H.get_or_init(|| action_hash("INPUT_SCRIPT_RDOWN"))
}

fn key_of(live: &Live, place: Place) -> u32 {
    let action = |hash: u32| crate::reborn::shop::plain(live.actions.get(&hash).map(|a| &a.keys));
    match place {
        Place::VehicleMenu => crate::reborn::shop::plain(Some(&crate::vehicle_menu::select_keys(live))),
        Place::Question => action(question()),
        Place::Menu => crate::reborn::shop::plain(live.buttons.get(&A)),
    }
}

/// The actions that tell a question or a list; the last three are the attacks.
const TELLS: [&str; 10] = [
    "INPUT_SCRIPT_RDOWN", "INPUT_GAME_MENU_ACCEPT", "INPUT_GAME_MENU_UP", "INPUT_CELLPHONE_ZOOM", "INPUT_LOOK_LR", "INPUT_AMBIENT_INFO_INSPECT",
    "INPUT_GAME_MENU_STICK_UP", "INPUT_ATTACK", "INPUT_MELEE_ATTACK", "INPUT_VEH_ATTACK",
];

fn tells() -> &'static [u32; 10] {
    static H: OnceLock<[u32; 10]> = OnceLock::new();
    H.get_or_init(|| TELLS.map(action_hash))
}

/// Whether the scan is to keep the mappings of `action` for [`note_mappings`].
pub fn watches(action: u32) -> bool {
    tells().contains(&action)
}

pub fn note_mappings(mappings: Vec<(u32, u64)>) {
    *MAPPINGS.lock().unwrap_or_else(PoisonError::into_inner) = mappings;
}

#[derive(Clone, Copy, Default, PartialEq, Debug)]
struct Asked {
    menu: bool,
    bed: bool,
    asks: bool,
}

fn asked(on: impl Fn(u32) -> bool) -> Asked {
    let [question, accept, up, phone, look, inspect, stick, ..] = *tells();
    // A fridge's list (live, 2026-12-30): a menu's actions and next to nothing else. The phone's are those too.
    let list = on(accept) && on(up) && !on(phone);
    // A bed's alarm (live, 2026-12-31): 18 actions, with the camera's and without the menu's stick.
    let bed = list && on(look) && on(inspect) && !on(stick);
    let menu = list && !on(look) || bed;
    Asked { menu, bed, asks: on(question) || menu }
}

fn attacks(on: impl Fn(u32) -> bool) -> bool {
    tells()[7..].iter().any(|&a| on(a))
}

/// From the mapping scan: `on`, whether an action is.
pub fn note(on: impl Fn(u32) -> bool) {
    let now = asked(&on);
    ALARM.store(now.bed, Relaxed);
    MENU_LIST.store(now.menu, Relaxed);
    ASKS.store(now.asks, Relaxed);
    if !now.asks || attacks(&on) {
        SINCE.store(0, Relaxed);
    } else if SINCE.load(Relaxed) == 0 {
        SINCE.store(crate::reborn::now_ms().max(1), Relaxed);
    }
}

/// Whether the select button's prompt, drawn now, is one a left click answers too. `is_on`: whether a mapping is.
pub fn shows(is_on: impl Fn(u64) -> bool) -> bool {
    let mappings = MAPPINGS.lock().unwrap_or_else(PoisonError::into_inner);
    let on = |action: u32| mappings.iter().any(|&(of, at)| of == action && is_on(at));
    let left = DRAWN[1].load(Relaxed);
    FREE.load(Relaxed) && (left == 0 || left + EARLY_MS.1 < crate::reborn::now_ms()) && asked(on).asks && !attacks(on)
}

/// Each frame, before any key is fed. `held`: Enter is, in front; `menu`: a menu of the title's, a script's or a shop's.
pub fn step(held: bool, phone: bool, menu: bool, wheel: bool) {
    static PRESS: Mutex<Press> = Mutex::new(Press { was: false, ours: None });
    let place = if phone || crate::keypad::up() {
        None
    } else if crate::vehicle_menu::up() {
        Some(Place::VehicleMenu)
    } else if menu || wheel {
        Some(Place::Menu)
    } else {
        ASKS.load(Relaxed).then_some(if MENU_LIST.load(Relaxed) { Place::Menu } else { Place::Question })
    };
    let now = PRESS.lock().unwrap_or_else(PoisonError::into_inner).step(place, held);
    KEY.store(now.map_or(0, |place| native_live::read(|live| key_of(live, place))), Relaxed);
}

pub fn held() -> bool {
    // SAFETY: a plain query.
    unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(ENTER as i32) < 0 }
}

/// Whether Enter or a click presses the key `vk` now.
pub fn presses(vk: u32) -> bool {
    vk != 0 && [&KEY, &CLICKS].iter().any(|key| vk == key.load(Relaxed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enter_selects_only_where_the_press_began() {
        let mut p = Press::default();
        let menu = Some(Place::Menu);
        assert_eq!((p.step(None, true), p.step(menu, true)), (None, None), "held as the menu came");
        assert_eq!((p.step(menu, false), p.step(menu, true), p.step(menu, true)), (None, menu, menu));
        assert_eq!((p.step(None, true), p.step(menu, true)), (None, None), "the menu closed: nothing hears it");
        assert_eq!((p.step(None, false), p.step(None, true)), (None, None), "in play");
    }

    #[test]
    fn a_click_selects_where_only_the_select_button_is_asked_for() {
        assert!(clickable(5000, [5100, 0]) && clickable(5000, [4000, 0]), "drawn just before the actions are seen");
        assert!(!clickable(0, [5100, 0]), "in play");
        assert!(!clickable(5000, [0, 0]) && !clickable(5000, [3000, 0]), "a scene that asks for nothing");
        assert!(!clickable(5000, [5100, 5100]), "the left button has a prompt of its own");
        assert!(clickable(5000, [5100, 4000]), "one of the play before");
    }

    #[test]
    fn what_asks_is_told_by_the_actions_on() {
        let asks = |names: &[&str]| {
            let on: Vec<u32> = names.iter().map(|n| action_hash(n)).collect();
            asked(|h| on.contains(&h))
        };
        let list = ["INPUT_GAME_MENU_ACCEPT", "INPUT_GAME_MENU_UP"];
        assert_eq!(asks(&list), Asked { menu: true, bed: false, asks: true });
        assert_eq!(asks(&[&list[..], &["INPUT_LOOK_LR", "INPUT_AMBIENT_INFO_INSPECT"]].concat()), Asked { menu: true, bed: true, asks: true });
        assert_eq!(asks(&["INPUT_SCRIPT_RDOWN"]), Asked { menu: false, bed: false, asks: true });
        for extra in ["INPUT_LOOK_LR", "INPUT_CELLPHONE_ZOOM"] {
            assert_eq!(asks(&[&list[..], &[extra]].concat()), Asked::default(), "{extra}");
        }
        assert!(TELLS.iter().all(|n| action_hash(n) != 0));
    }

    #[test]
    fn the_mouse_wheel_goes_a_row_a_notch() {
        let mut n = Notch { left: 0, way: 0, at: 0 };
        n.add(2);
        let step = NOTCH_MS.0 + NOTCH_MS.1;
        assert_eq!([0, NOTCH_MS.0, step, step + NOTCH_MS.0, 2 * step].map(|t| n.step(1000 + t)), [1, 0, 1, 0, 0]);
        n.add(3);
        n.add(-1);
        assert_eq!((n.step(2000), n.left), (-1, 0), "turned back");
        n.add(50);
        assert_eq!(n.left, NOTCHES);
    }

    #[test]
    fn the_shipped_file_has_a_key_everywhere() {
        let live = native_live::parse(crate::native_input::DEFAULT_BINDINGS, crate::native_input::pad_source);
        for (place, key) in [(Place::Menu, 0x20), (Place::VehicleMenu, 0x20), (Place::Question, 0x20)] {
            assert_eq!(key_of(&live, place), key, "{place:?}");
        }
    }
}
