//! Enter selects beside the select key (`A`, Space): in the title's menus, a shop or the wardrobe, the weapon wheel, the
//! vehicle menu, and at a scene's question. In play it is no key of ours: there Space jumps.
//!
//! A left click selects at a scene's question too (a fridge's or a shelf's list, a phone on a table), and the mouse wheel
//! goes up and down through it, as the D-pad: where the title has its attack off, shows the select button and not the
//! right trigger, which is the left mouse button's. So does a bed's alarm, which has the camera on beside its list.
//! The select button's prompt shows the left button there ([`shows`]). The right button goes back at a question, as Ctrl,
//! and its prompt shows it ([`shows_back`]).
//!
//! A cash machine is made of the phone's parts, and the mouse picks its buttons as on the phone (`larp_hle`'s `phone`): the
//! left button selects, and what it was for there, the zoom, is the middle one's. The wheel changes an amount, and kept
//! turning it is a key held ([`Roll`]): the title goes faster and faster then.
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
const RIGHT_MOUSE: u32 = 0x02;
const B: u32 = 0x3005;
const LT: u32 = 0x3009;
const DPAD_UP: u32 = 0x3000;
/// A prompt from this long (ms) before the question was seen is its own.
const EARLY_MS: (u64, u64) = (1500, 400);
/// One step of the mouse wheel: pressed, let go. The most that wait.
const NOTCH_MS: (u64, u64) = (70, 60);
const NOTCHES: i32 = 4;

/// Since when a scene asks with the attack off (0: it does not), and when a prompt of A, of the left button, of B and of LT (the right
/// button's) was last drawn.
static SINCE: AtomicU64 = AtomicU64::new(0);
static DRAWN: [AtomicU64; 4] = [const { AtomicU64::new(0) }; 4];
/// The right button's press is ours, until it is let go; and the key it presses now, else 0.
static BACK: AtomicBool = AtomicBool::new(false);
static BACKS: AtomicU32 = AtomicU32::new(0);
/// The arrow key the wheel presses at a bed's alarm now, else 0.
static ARROW: AtomicU32 = AtomicU32::new(0);
/// When a prompt of RT for a thing beside the player (a trash can) was drawn, and not clicked since.
static THING: AtomicU64 = AtomicU64::new(0);
/// It is drawn as it comes up and not again while it stays (live, 2026-12-31): asked for this long (ms).
const THING_MS: u64 = 12_000;
/// The last prompts drawn, for the log.
static LATELY: Mutex<Vec<(Vec<u32>, u64)>> = Mutex::new(Vec::new());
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
/// The list is a cash machine's: from the mapping scan; and it has the mouse now.
static MACHINE: AtomicBool = AtomicBool::new(false);
static AT_MACHINE: AtomicBool = AtomicBool::new(false);
/// The key of the zoom there while the middle button is held, if that is the left button, and else 0.
static ZOOM: AtomicU32 = AtomicU32::new(0);
static NOTCH: Mutex<Notch> = Mutex::new(Notch { left: 0, way: 0, at: 0 });

/// A prompt is drawn, with these sources; `left`: it shows the left mouse button.
pub fn drawn(sources: &[u32], left: bool) {
    let now = crate::reborn::now_ms();
    if is_thing(sources) {
        THING.store(now, Relaxed);
    }
    if !sources.is_empty() {
        let mut lately = LATELY.lock().unwrap_or_else(PoisonError::into_inner);
        lately.retain(|(of, _)| of != sources);
        lately.push((sources.to_vec(), now));
        if lately.len() > 6 {
            lately.remove(0);
        }
    }
    for (at, is) in DRAWN.iter().zip([sources.contains(&A), left || sources.contains(&RT), sources.contains(&B), sources.contains(&LT)]) {
        if is {
            at.store(now, Relaxed);
        }
    }
}

/// A prompt of RT for a thing beside the player has a second source, the mouse's own; the attack's has none.
fn is_thing(sources: &[u32]) -> bool {
    sources.first() == Some(&RT) && sources.get(2).is_some_and(|&of| of != crate::native_input::NO_SOURCE)
}

/// Whether the title asks for the left button for a thing beside the player: no sip.
pub fn thing_asked() -> bool {
    let at = THING.load(Relaxed);
    at != 0 && crate::reborn::now_ms().saturating_sub(at) < THING_MS
}

/// The click was for it.
pub fn thing_done() {
    THING.store(0, Relaxed);
}

/// The prompts drawn last and how long ago (ms), for the log.
pub fn lately() -> String {
    let now = crate::reborn::now_ms();
    LATELY.lock().unwrap_or_else(PoisonError::into_inner).iter().map(|(of, at)| format!("{of:x?} {}", now.saturating_sub(*at))).collect::<Vec<_>>().join(", ")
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

/// The wheel kept turning one way at a cash machine's amount: from [`ROLL`] on the push is held, as an arrow key is, and the
/// title goes faster by itself. It ends with the turning.
#[derive(Default)]
struct Roll {
    way: i32,
    since: u64,
    last: u64,
    notches: i32,
}

/// Turned for this long (ms) and this many notches, it is held.
const ROLL: (u64, i32) = (450, 5);
/// No notch for this long (ms): it has stopped. Long enough to put the finger back on the wheel.
const ROLL_REST: u64 = 280;

impl Roll {
    const fn new() -> Self {
        Self { way: 0, since: 0, last: 0, notches: 0 }
    }

    /// Each frame, with the notches since the last. The push held now (1 up, -1 down), or 0.
    fn step(&mut self, notches: i32, now: u64) -> i32 {
        if now.saturating_sub(self.last) > ROLL_REST {
            *self = Self::new();
        }
        if notches != 0 {
            if notches.signum() != self.way {
                *self = Self { way: notches.signum(), since: now, ..Self::new() };
            }
            self.last = now;
            self.notches = self.notches.saturating_add(notches.abs());
        }
        if self.way != 0 && self.notches >= ROLL.1 && self.last - self.since >= ROLL.0 { self.way } else { 0 }
    }
}

/// The mouse wheel turned. Whether that was a cash machine's or a bed's alarm's alone: there the menus' left and right,
/// which have the wheel too, change the time as well, and a notch was two steps.
pub fn wheel(notches: i32) -> bool {
    if AT_MACHINE.load(Relaxed) {
        return notches != 0 && larp_hle::mouselook::phone::machine_moved((0, 0), notches);
    }
    if LIST.load(Relaxed) && notches != 0 {
        NOTCH.lock().unwrap_or_else(PoisonError::into_inner).add(notches);
        return ALARM.load(Relaxed);
    }
    false
}

/// A cash machine has the mouse.
pub fn machine() -> bool {
    AT_MACHINE.load(Relaxed)
}

/// A list a click selects in is up.
static LIST: AtomicBool = AtomicBool::new(false);

/// Each frame, after [`step`]. `held`: the left button is, in front; `free`: nothing else has it or the mouse.
pub fn click(held: bool, free: bool) {
    static PRESS: Mutex<Press> = Mutex::new(Press { was: false, ours: None });
    static ROLLS: Mutex<Roll> = Mutex::new(Roll::new());
    let since = SINCE.load(Relaxed);
    let bed = ALARM.load(Relaxed);
    // The machine's prompt of the left button is the zoom's.
    let machine = free && since != 0 && MACHINE.load(Relaxed);
    if AT_MACHINE.swap(machine, Relaxed) != machine {
        tracing::info!(on = machine, "native input: a cash machine: the mouse picks its buttons");
    }
    larp_hle::mouselook::phone::set_machine(machine);
    // SAFETY: a plain query.
    let zoom = machine && crate::native_input::our_window_in_front() && unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(0x04) } < 0;
    ZOOM.store(if zoom && zoom_is_left() { LEFT_MOUSE } else { 0 }, Relaxed);
    let list = machine || free && clickable(since, [0, 1].map(|n| DRAWN[n].load(Relaxed)));
    FREE.store(free, Relaxed);
    go_back(free && !MENU_LIST.load(Relaxed) && clickable(since, [2, 3].map(|n| DRAWN[n].load(Relaxed))));
    if LIST.swap(list, Relaxed) != list && list {
        tracing::info!("native input: a list or a question of the title's: the left button selects, the mouse wheel goes through it");
    }
    let now = PRESS.lock().unwrap_or_else(PoisonError::into_inner).step(list.then_some(if MENU_LIST.load(Relaxed) { Place::Menu } else { Place::Question }), held);
    // Ours to its end: what comes after the choice does not hear it (a shot).
    CLICK.store(held && (now.is_some() || CLICK.load(Relaxed)), Relaxed);
    CLICKS.store(now.map_or(0, |place| native_live::read(|live| key_of(live, place))), Relaxed);
    let way = {
        let mut notch = NOTCH.lock().unwrap_or_else(PoisonError::into_inner);
        if !list {
            *notch = Notch { left: 0, way: 0, at: 0 };
        }
        let now = crate::reborn::now_ms();
        let mut roll = ROLLS.lock().unwrap_or_else(PoisonError::into_inner);
        let mut rolls = 0;
        if machine {
            let notches = larp_hle::mouselook::phone::machine_adjusts();
            notch.add(notches);
            rolls = roll.step(notches, now);
        }
        if !machine || held || !larp_hle::mouselook::phone::machine_has_amount() || !crate::native_input::our_window_in_front() {
            (*roll, rolls) = (Roll::new(), 0);
        }
        larp_hle::mouselook::phone::set_machine_rolling(rolls != 0);
        if rolls != 0 {
            // What was still to come is in it.
            *notch = Notch { left: 0, way: 0, at: 0 };
            rolls
        } else {
            notch.step(now)
        }
    };
    // A menu's list goes by the stick, as with W and S (the player, 2026-12-30); a scene's by the D-pad; the alarm by the
    // arrow keys themselves.
    ARROW.store(if bed { arrow(way) } else { 0 }, Relaxed);
    let menu = MENU_LIST.load(Relaxed) && !bed;
    larp_hle::native::set_list_pad(if menu || bed { 0 } else { way });
    PUSH.store(if menu { way } else { 0 }, Relaxed);
}

/// Each frame: the right button goes back at a question of the title's (`here`), where it has no prompt of its own.
fn go_back(here: bool) {
    static PRESS: Mutex<Press> = Mutex::new(Press { was: false, ours: None });
    // SAFETY: a plain query.
    let held = crate::native_input::our_window_in_front() && unsafe { windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(RIGHT_MOUSE as i32) } < 0;
    let now = PRESS.lock().unwrap_or_else(PoisonError::into_inner).step(here.then_some(Place::Question), held);
    // Ours to its end: what comes after does not aim.
    BACK.store(held && (now.is_some() || BACK.load(Relaxed)), Relaxed);
    BACKS.store(now.map_or(0, |_| native_live::read(|live| crate::reborn::shop::plain(live.buttons.get(&B)))), Relaxed);
}

/// The key of the menus' up (1) or down (-1): its line's first, or else the button's (up has no line of its own).
fn arrow(way: i32) -> u32 {
    let (name, button, arrow) = match way {
        1 => ("INPUT_GAME_MENU_UP", Some(DPAD_UP), 0x26),
        -1 => ("INPUT_GAME_MENU_DOWN", None, 0x28),
        _ => return 0,
    };
    let plain = crate::reborn::shop::plain;
    native_live::read(|live| {
        let own = plain(live.actions.get(&action_hash(name)).map(|a| &a.keys));
        [own, button.map_or(0, |button| plain(live.buttons.get(&button))), arrow].into_iter().find(|&vk| vk != 0).unwrap_or(0)
    })
}

/// The mouse wheel's push of the left stick, if there is one now: in a menu's list up and down (down is +), at a cash
/// machine an amount up (right) and down (left), as W A S D do there.
pub fn stick() -> Option<[f32; 2]> {
    let way = PUSH.load(Relaxed) as f32;
    (way != 0.0).then_some(if machine() { [way, 0.0] } else { [0.0, -way] })
}

/// The right trigger is the left mouse button in the file.
fn zoom_is_left() -> bool {
    native_live::read(|live| live.buttons.get(&RT).is_some_and(|keys| keys.contains(&LEFT_MOUSE)))
}

/// A cash machine's prompt, drawn now with these sources: the picture it is to show. `is_on`: whether a mapping is.
pub fn machine_picture(sources: &[u32], is_on: impl Fn(u64) -> bool) -> Option<MachinePicture> {
    /// The right stick up and down.
    const SCROLLS: u32 = 0x2005;
    let picture = match sources.first() {
        Some(&RT) => MachinePicture::Zoom,
        Some(&SCROLLS) => MachinePicture::Scroll,
        _ => return None,
    };
    let mappings = MAPPINGS.lock().unwrap_or_else(PoisonError::into_inner);
    let machine = asked(|action| mappings.iter().any(|&(of, at)| of == action && is_on(at))).machine;
    (machine && FREE.load(Relaxed) && (picture == MachinePicture::Scroll || zoom_is_left())).then_some(picture)
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum MachinePicture {
    Zoom,
    Scroll,
}

/// Whether the press of `vk` is the list's: nothing else hears it.
pub fn took(vk: u32) -> bool {
    vk & 0xff == LEFT_MOUSE && CLICK.load(Relaxed) || vk & 0xff == RIGHT_MOUSE && BACK.load(Relaxed) || vk & 0xff == 0x04 && machine()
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
const TELLS: [&str; 13] = [
    "INPUT_SCRIPT_RDOWN", "INPUT_GAME_MENU_ACCEPT", "INPUT_GAME_MENU_UP", "INPUT_CELLPHONE_ZOOM", "INPUT_LOOK_LR", "INPUT_AMBIENT_INFO_INSPECT",
    "INPUT_GAME_MENU_STICK_UP", "INPUT_INSPECT_ZOOM", "INPUT_GAME_MENU_EXTRA_OPTION", "INPUT_PHONE", "INPUT_ATTACK", "INPUT_MELEE_ATTACK", "INPUT_VEH_ATTACK",
];

fn tells() -> &'static [u32; 13] {
    static H: OnceLock<[u32; 13]> = OnceLock::new();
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
    machine: bool,
    asks: bool,
}

fn asked(on: impl Fn(u32) -> bool) -> Asked {
    let [question, accept, up, phone, look, inspect, stick, zoom, extra, ..] = *tells();
    // A fridge's list (live, 2026-12-30): a menu's actions and next to nothing else. The phone's are those too.
    let list = on(accept) && on(up) && !on(phone);
    // A bed's alarm (live, 2026-12-31): 18 actions, with the camera's and without the menu's stick.
    let bed = list && on(look) && on(inspect) && !on(stick);
    // A cash machine (live, 2026-12-31): 27 actions, its zoom among them.
    let machine = list && on(look) && !on(inspect) && on(stick) && on(zoom) && on(extra);
    let menu = list && !on(look) || bed || machine;
    Asked { menu, bed, machine, asks: on(question) || menu }
}

fn attacks(on: impl Fn(u32) -> bool) -> bool {
    tells()[10..].iter().any(|&a| on(a))
}

/// From the mapping scan: `on`, whether an action is.
pub fn note(on: impl Fn(u32) -> bool) {
    let now = asked(&on);
    ALARM.store(now.bed, Relaxed);
    MACHINE.store(now.machine, Relaxed);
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
    let now = asked(on);
    let (free, ago) = (FREE.load(Relaxed), crate::reborn::now_ms().saturating_sub(left));
    let shows = free && (now.machine || left == 0 || ago > EARLY_MS.1) && now.asks && !attacks(on);
    static SAID: AtomicU32 = AtomicU32::new(0);
    if !shows && SAID.fetch_add(1, Relaxed) < 60 {
        tracing::info!(free, asks = now.asks, attacks = attacks(on), left, ago, "native input: a prompt of the select button keeps its key");
    }
    shows
}

/// Whether the back button's prompt, drawn now, is one the right button answers too ([`go_back`]).
pub fn shows_back(is_on: impl Fn(u64) -> bool) -> bool {
    let mappings = MAPPINGS.lock().unwrap_or_else(PoisonError::into_inner);
    let on = |action: u32| mappings.iter().any(|&(of, at)| of == action && is_on(at));
    let right = DRAWN[3].load(Relaxed);
    let now = asked(on);
    FREE.load(Relaxed) && now.asks && !now.menu && !attacks(on) && (right == 0 || right + EARLY_MS.1 < crate::reborn::now_ms())
}

/// Whether the prompt with these sources is the one that brings the phone up, in the hand but not looked at (in bed): the
/// menus' up by itself, where the camera turns and there is no "open phone". The middle button does it there too.
pub fn brings_phone_up(sources: &[u32], is_on: impl Fn(u64) -> bool) -> bool {
    let &[DPAD_UP, 0x2200..=0x22ff] = sources else { return false };
    let mappings = MAPPINGS.lock().unwrap_or_else(PoisonError::into_inner);
    phone_waits(|action| mappings.iter().any(|&(of, at)| of == action && is_on(at)))
}

fn phone_waits(on: impl Fn(u32) -> bool) -> bool {
    let [_, _, up, zoom, look, _, stick, _, _, phone, ..] = *tells();
    on(up) && on(look) && !on(phone) && !on(zoom) && !on(stick)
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
    vk != 0 && [&KEY, &CLICKS, &ZOOM, &BACKS, &ARROW].iter().any(|key| vk == key.load(Relaxed))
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
    fn a_wheel_kept_turning_is_a_key_held() {
        // A notch each 60 ms, seen each 20 ms.
        let turn = |roll: &mut Roll, from: u64, to: u64, by: i32| (from..to).step_by(20).map(|t| roll.step(if t % 60 == 0 { by } else { 0 }, t)).collect::<Vec<_>>();
        let mut roll = Roll::new();
        let first = turn(&mut roll, 6000, 6420, 1);
        assert!(first.iter().all(|&way| way == 0), "a few notches are one each");
        let on = turn(&mut roll, 6420, 9000, 1);
        assert!(on[5..].iter().all(|&way| way == 1), "then it is held without a gap");
        assert_eq!(roll.step(0, 9100), 1, "the finger goes back");
        assert_eq!(roll.step(0, 8940 + ROLL_REST + 1), 0, "stopped");
        turn(&mut roll, 12_000, 13_020, 1);
        assert_eq!((roll.step(-1, 13_020), roll.step(0, 13_040)), (0, 0), "turned back: one step");
        let mut slow = Roll::new();
        assert!((0..20).all(|n| slow.step(1, 20_000 + n * 400) == 0), "one by one it stays one by one");
        assert_eq!(Roll::new().step(9, 30_000), 0, "one flick is not kept turning");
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
    fn a_notch_at_the_alarm_is_an_arrow_key() {
        if native_live::read(|live| live.buttons.is_empty()) {
            native_live::set_for_test(native_live::parse(crate::native_input::DEFAULT_BINDINGS, crate::native_input::pad_source));
        }
        assert_eq!([1, -1, 0].map(arrow), [0x26, 0x28, 0]);
    }

    #[test]
    fn the_phone_in_the_hand_is_told_by_the_actions_on() {
        let waits = |names: &[&str]| {
            let on: Vec<u32> = names.iter().map(|n| action_hash(n)).collect();
            phone_waits(|h| on.contains(&h))
        };
        let bed = ["INPUT_GAME_MENU_ACCEPT", "INPUT_GAME_MENU_UP", "INPUT_LOOK_LR", "INPUT_AMBIENT_INFO_INSPECT"];
        assert!(waits(&bed));
        assert!(!waits(&bed[..2]), "a fridge's list");
        for other in ["INPUT_PHONE", "INPUT_CELLPHONE_ZOOM", "INPUT_GAME_MENU_STICK_UP"] {
            assert!(!waits(&[&bed[..], &[other]].concat()), "{other}");
        }
        for sources in [&[0x3000, 0xf000][..], &[0x3002, 0x2204], &[0x3003, 0x2202, 0x3001, 0x2207], &[]] {
            assert!(!brings_phone_up(sources, |_| true));
        }
    }

    #[test]
    fn what_asks_is_told_by_the_actions_on() {
        let asks = |names: &[&str]| {
            let on: Vec<u32> = names.iter().map(|n| action_hash(n)).collect();
            asked(|h| on.contains(&h))
        };
        let list = ["INPUT_GAME_MENU_ACCEPT", "INPUT_GAME_MENU_UP"];
        assert_eq!(asks(&list), Asked { menu: true, asks: true, ..Asked::default() });
        let machine = [&list[..], &["INPUT_LOOK_LR", "INPUT_GAME_MENU_STICK_UP", "INPUT_INSPECT_ZOOM", "INPUT_GAME_MENU_EXTRA_OPTION"]].concat();
        assert_eq!(asks(&machine), Asked { menu: true, machine: true, asks: true, ..Asked::default() });
        assert_eq!(asks(&[&machine[..], &["INPUT_AMBIENT_INFO_INSPECT"]].concat()), Asked::default(), "as it opens");
        assert_eq!(asks(&[&list[..], &["INPUT_LOOK_LR", "INPUT_AMBIENT_INFO_INSPECT"]].concat()), Asked { menu: true, bed: true, asks: true, ..Asked::default() });
        assert_eq!(asks(&["INPUT_SCRIPT_RDOWN"]), Asked { asks: true, ..Asked::default() });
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
