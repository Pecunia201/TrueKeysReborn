//! What the mouse does while a key is held.
//! - The radio on foot shares the cover key: a tap takes cover (once let go), held it opens the radio's menu. Only while
//!   there is a radio to open (headphones on), not while aiming. Else the key is the cover's as ever. With something to
//!   eat or drink in the hand it is only the radio's: the left button does that ([`crate::sip`]). In the car scanner app
//!   the key is the game's alone, held as long as it is ([`Scanner`]).
//! - The radio's menu, on foot and in a vehicle: the mouse sideways goes through the stations, up / down through the
//!   menu's rows.
//! - The character picker: a flick of the mouse to a side is the next character. The camera stays. A tap of its key is
//!   the minimap instead (a tap of the controller's D-pad down), and opens no picker.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};

use super::steps::{Mode, Step, Steps};
use super::{lock, now_ms};
use crate::native_input::{action_hash, key_state};
use crate::native_live::{Live, Standin};

/// Held for less it is a tap.
const HOLD_MS: u64 = 220;
/// How long a press made here lasts.
const PRESS_MS: u64 = 90;
/// A push of the stick up or down.
const PUSH_MS: u64 = 60;
/// The controller's RB.
const COVER: u32 = 0x300b;
/// On while there is something to eat or drink in the hand (live, 2026-12-30). Its name is not known.
pub const SIP: u32 = 0xb3fa_ec5a;
/// The controller's D-pad down: a tap shows the minimap.
const MINIMAP: u32 = 0x3002;
const NAMES: [&str; 6] = [
    "INPUT_PLAYER_MENU",
    "INPUT_SHOW_SWITCH_CHARACTER",
    "INPUT_HUD_QUICK_SELECT_AUDIO_SELECTION_PREV",
    "INPUT_HUD_QUICK_SELECT_AUDIO_SELECTION_NEXT",
    "INPUT_SWITCH_CHARACTER",
    "INPUT_SCRIPT_RB",
];

fn hashes() -> &'static [u32; 6] {
    static HASHES: OnceLock<[u32; 6]> = OnceLock::new();
    HASHES.get_or_init(|| NAMES.map(action_hash))
}

/// A key that is two: tapped, and held.
#[derive(Clone, Copy)]
struct Shared {
    down: bool,
    since: u64,
    /// This press is ours to tell apart.
    ours: bool,
    /// The tap's own press, until then.
    tap: u64,
}

impl Shared {
    const fn new() -> Self {
        Self { down: false, since: 0, ours: false, tap: 0 }
    }

    /// The game no longer has the keys (another window, a menu, the phone): that is no tap.
    fn away(&mut self, play: bool) {
        if !play {
            *self = Self::new();
        }
    }

    /// `may`: there is something to open. What a press is, it stays until it is let go.
    fn step(&mut self, down: bool, may: bool, now: u64) {
        let was = std::mem::replace(&mut self.down, down);
        if down && !was {
            (self.since, self.ours, self.tap) = (now, may, 0);
        } else if !down && was && std::mem::take(&mut self.ours) && now.saturating_sub(self.since) < HOLD_MS {
            self.tap = now + PRESS_MS;
        }
    }

    fn held(&self, now: u64) -> bool {
        self.down && self.ours && now.saturating_sub(self.since) >= HOLD_MS
    }

    /// Whether the tap's action hears the key; `None`: as ever.
    fn tapped(&self, now: u64) -> Option<bool> {
        if now < self.tap { Some(true) } else { (self.down && self.ours).then_some(false) }
    }
}

/// The car scanner app, which the phone's key held opens and RB held scans in. No action tells it: it is there when the key
/// was pressed (or the phone was out) and the game then no longer opens the phone, with no phone out, until it does again.
struct Scanner {
    /// When the phone's key was last held, or the phone out; `None`: no app can come.
    came: Option<u64>,
    up: bool,
}

/// The app comes within this of the key.
const COMES_MS: u64 = 1500;

impl Scanner {
    const fn new() -> Self {
        Self { came: None, up: false }
    }

    /// `key`: a key of the phone's is held; `opens`: the game would open the phone; `out`: it is out. Whether the app is up.
    fn feed(&mut self, key: bool, opens: bool, out: bool, now: u64) -> bool {
        if out || (key && opens) {
            *self = Self { came: Some(now), up: false };
            return false;
        }
        let Some(came) = self.came else { return false };
        if opens || (!self.up && now.saturating_sub(came) >= COMES_MS) {
            if self.up || now.saturating_sub(came) >= COMES_MS {
                *self = Self::new();
            }
            return false;
        }
        self.up = true;
        true
    }
}

static SCANNER: Mutex<Scanner> = Mutex::new(Scanner::new());

/// Whether the car scanner app is up, each frame. `front`: the game has the keys.
fn scanner(live: &Live, front: bool, opens: bool, out: bool, now: u64) -> bool {
    static UP: AtomicBool = AtomicBool::new(false);
    let named = ["INPUT_PHONE", "INPUT_PHONE_CAMERA"].into_iter().filter_map(|name| live.actions.get(&action_hash(name)));
    let key = front && named.flat_map(|action| &action.keys).chain(&live.phone_mouse).any(|&vk| key_state(vk));
    let up = lock(&SCANNER).feed(key, opens, out, now);
    if UP.swap(up, Relaxed) != up {
        tracing::info!(up, "native input: the car scanner app (the radio's key is the game's)");
    }
    up
}

static KEY: Mutex<Shared> = Mutex::new(Shared::new());
/// The character picker's key.
static PICKER_KEY: Mutex<Shared> = Mutex::new(Shared::new());
/// The radio can be opened on foot; the radio's menu has stations to go through. From the title's active actions.
static MAY_OPEN: AtomicBool = AtomicBool::new(false);
static STATIONS: AtomicBool = AtomicBool::new(false);
/// Presses under way, until then: the previous station, the next, the next character.
static PRESSES: [AtomicU64; 3] = [const { AtomicU64::new(0) }; 3];
static SWITCHING: AtomicBool = AtomicBool::new(false);

pub fn note_active(on: impl Fn(u32) -> bool) {
    let [open, _, previous, next, ..] = *hashes();
    MAY_OPEN.store(on(open), Relaxed);
    STATIONS.store(on(previous) || on(next), Relaxed);
}

/// The key the radio on foot shares with the cover, if it does.
fn shared_key(live: &Live) -> Option<u32> {
    let cover = live.buttons.get(&COVER)?;
    live.actions.get(&hashes()[0])?.keys.iter().copied().find(|vk| cover.contains(vk))
}

/// Each frame, before any key is fed. `foot`: on foot with nothing else that has the keys (aiming, a menu, the
/// phone, the weapon wheel); `play`: the game has the mouse and the phone is away. `front`, `opens`, `out`: [`scanner`].
pub fn step(live: &Live, foot: bool, play: bool, [front, opens, out]: [bool; 3]) {
    let now = now_ms();
    let scans = scanner(live, front, opens, out, now);
    // Not the click that presses it for a drink.
    let down = play && shared_key(live).is_some_and(|vk| !crate::sip::holds(vk) && key_state(vk));
    {
        let mut key = lock(&KEY);
        key.away(play);
        key.step(down, foot && !scans && MAY_OPEN.load(Relaxed), now);
    }

    static PICKER: Mutex<Steps> = Mutex::new(Steps::new());
    let held = play && live.actions.get(&hashes()[1]).is_some_and(|a| a.keys.iter().any(|&vk| key_state(vk)));
    let switching = {
        let mut key = lock(&PICKER_KEY);
        key.away(play);
        key.step(held, true, now);
        key.held(now)
    };
    if SWITCHING.swap(switching, Relaxed) != switching {
        *lock(&PICKER) = Steps::new();
    }
    if switching {
        let (dx, dy) = larp_hle::native::mouse_delta();
        if let Some(step) = lock(&PICKER).add(Mode::Switch, dx, dy, now) {
            tracing::info!(?step, "native input: the mouse switches the character");
            PRESSES[2].store(now + PRESS_MS, Relaxed);
        }
    }
}

/// The character picker has the mouse.
pub fn switching() -> bool {
    SWITCHING.load(Relaxed)
}

/// Whether `standin` hears the shared key `vk` now; `None`: as ever.
pub fn key(live: &Live, standin: Standin, vk: u32) -> Option<bool> {
    if let Some(on) = picker_key(live, standin, vk, *lock(&PICKER_KEY), now_ms()) {
        return Some(on);
    }
    let radio = standin.own && standin.action == hashes()[0];
    if !radio && let Some(clicks) = drink_key(live, standin, vk, crate::sip::drinks()) {
        return Some(clicks);
    }
    if (!radio && standin.button != COVER) || shared_key(live) != Some(vk) {
        return None;
    }
    let key = *lock(&KEY);
    if radio { Some(key.held(now_ms())) } else { key.tapped(now_ms()) }
}

/// Whether `standin` hears a key of RB while there is a drink in the hand (`drinks`: [`crate::sip::drinks`]).
fn drink_key(live: &Live, standin: Standin, vk: u32, drinks: Option<bool>) -> Option<bool> {
    drinks.filter(|_| standin.button == COVER && live.buttons.get(&COVER).is_some_and(|keys| keys.contains(&vk)))
}

/// The picker's key held is the picker; tapped it is one of the minimap's.
fn picker_key(live: &Live, standin: Standin, vk: u32, key: Shared, now: u64) -> Option<bool> {
    let picker = standin.own && standin.action == hashes()[1] && live.actions.get(&standin.action).is_some_and(|a| a.keys.contains(&vk));
    if picker {
        return key.ours.then(|| key.held(now));
    }
    (standin.button == MINIMAP && now < key.tap && live.buttons.get(&MINIMAP).is_some_and(|keys| keys.contains(&vk))).then_some(true)
}

/// Whether the mouse presses `standin` now.
pub fn presses(standin: Standin) -> bool {
    if !standin.own {
        return false;
    }
    // Its line took it off RB, which the click presses.
    if standin.action == SIP {
        return crate::sip::clicks();
    }
    let [_, _, previous, next, switch, bumper] = *hashes();
    let which = match standin.action {
        a if a == previous => 0,
        a if a == next => 1,
        a if a == switch || a == bumper => 2,
        _ => return false,
    };
    now_ms() < PRESSES[which].load(Relaxed)
}

/// The radio's menu is up: the mouse's movement as the stick it reads (right, down), and presses for the stations.
pub fn radio(motion: Option<(i32, i32)>) -> [f32; 2] {
    static STEPS: Mutex<Steps> = Mutex::new(Steps::new());
    static PUSH: Mutex<([f32; 2], u64)> = Mutex::new(([0.0; 2], 0));
    let (now, mut push) = (now_ms(), lock(&PUSH));
    let Some((dx, dy)) = motion else {
        *lock(&STEPS) = Steps::new();
        *push = ([0.0; 2], 0);
        return [0.0; 2];
    };
    match lock(&STEPS).add(Mode::Radio, dx, dy, now) {
        Some(Step::Up) => *push = ([0.0, -1.0], now + PUSH_MS),
        Some(Step::Down) => *push = ([0.0, 1.0], now + PUSH_MS),
        Some(side) => {
            let left = side == Step::Left;
            if STATIONS.load(Relaxed) {
                PRESSES[usize::from(!left)].store(now + PRESS_MS, Relaxed);
            } else {
                // Another of the menu's pages: its choice.
                *push = ([if left { -1.0 } else { 1.0 }, 0.0], now + PUSH_MS);
            }
        }
        None => {}
    }
    if now < push.1 { push.0 } else { [0.0; 2] }
}

#[cfg(test)]
mod tests {
    use super::{COMES_MS, COVER, HOLD_MS, MINIMAP, NAMES, PRESS_MS, Scanner, Shared, drink_key, picker_key, shared_key};
    use crate::native_input::{DEFAULT_BINDINGS, action_hash, pad_source};
    use crate::native_live::{Standin, parse};

    #[test]
    fn a_tap_is_cover_and_a_hold_the_radio() {
        let mut key = Shared::new();
        key.step(true, true, 1000);
        assert_eq!((key.held(1000), key.tapped(1000)), (false, Some(false)), "not known yet");
        key.step(false, true, 1100);
        assert_eq!((key.held(1100), key.tapped(1100)), (false, Some(true)), "a tap");
        assert_eq!(key.tapped(1100 + PRESS_MS), None);
        key.step(true, true, 2000);
        key.step(true, true, 2000 + HOLD_MS);
        assert_eq!((key.held(2000 + HOLD_MS), key.tapped(2000 + HOLD_MS)), (true, Some(false)));
        // Its menu up, the title may say there is none to open: still held.
        key.step(true, false, 3000);
        assert!(key.held(3000));
        key.step(false, false, 3100);
        assert_eq!((key.held(3100), key.tapped(3100)), (false, None), "no cover after the radio");
    }

    #[test]
    fn in_the_car_scanner_the_key_is_the_games_as_long_as_it_is_held() {
        // The phone's key held, as recorded: the game stops opening the phone once the app is up, the key let go or not.
        let mut app = Scanner::new();
        assert!(!app.feed(false, true, false, 1000) && !app.feed(true, true, false, 1100) && !app.feed(true, true, false, 1400));
        assert!(app.feed(true, false, false, 1700) && app.feed(false, false, false, 2100));
        let mut key = Shared::new();
        for now in [60_000, 60_000 + HOLD_MS, 62_000] {
            let up = app.feed(false, false, false, now);
            key.step(true, !up, now);
            assert_eq!((up, key.held(now), key.tapped(now)), (true, false, None), "no radio, and the press as it is");
        }
        // Closed: the radio's again, also with the key that closed it still down.
        assert!(!app.feed(false, true, false, 63_000) && !app.feed(false, false, false, 63_100), "aiming is no scanner");
    }

    #[test]
    fn the_phone_or_nothing_is_no_scanner() {
        let mut app = Scanner::new();
        assert!(!app.feed(false, false, false, 1000) && !app.feed(true, false, false, 1100), "the game opens no phone: aiming");
        // A click: the phone is out, then away.
        assert!(!app.feed(true, true, false, 2000) && !app.feed(false, false, true, 2300) && !app.feed(false, true, false, 5000));
        assert!(!app.feed(false, true, false, 5000 + COMES_MS) && !app.feed(false, false, false, 9000));
        // The app opened on the phone itself.
        assert!(!app.feed(false, false, true, 10_000) && app.feed(false, false, false, 10_100));
        // The key let go too early, and nothing came.
        let mut app = Scanner::new();
        assert!(!app.feed(true, true, false, 1000) && !app.feed(false, true, false, 1100));
        assert!(!app.feed(false, false, false, 1000 + COMES_MS));
    }

    #[test]
    fn with_a_drink_in_the_hand_only_the_click_drinks() {
        let live = parse(DEFAULT_BINDINGS, pad_source);
        let q = u32::from(b'Q');
        let sip = Standin { button: COVER, action: super::SIP, own: false };
        let hears = |drinks| drink_key(&live, sip, q, drinks);
        assert_eq!([Some(true), Some(false), None].map(hears), [Some(true), Some(false), None], "the click, Q, no drink");
        let other = Standin { button: MINIMAP, action: 0, own: false };
        assert_eq!((drink_key(&live, other, q, Some(false)), drink_key(&live, sip, 0x20, Some(false))), (None, None));
    }

    #[test]
    fn a_tap_of_the_pickers_key_is_the_minimap() {
        let live = parse(DEFAULT_BINDINGS, pad_source);
        let (alt, z) = (live.actions[&action_hash(NAMES[1])].keys[0], live.buttons[&MINIMAP][0]);
        let picker = Standin { button: 0, action: action_hash(NAMES[1]), own: true };
        let minimap = Standin { button: MINIMAP, action: 0, own: false };
        let mut key = Shared::new();
        let hears = |key: Shared, standin: Standin, now: u64| standin.held(&live, true, false, |vk| picker_key(&live, standin, vk, key, now).unwrap_or(vk == alt && key.down));
        key.step(true, true, 1000);
        assert!(!hears(key, picker, 1100) && !hears(key, minimap, 1100), "not known yet");
        key.step(false, true, 1120);
        assert!(hears(key, minimap, 1130) && !hears(key, picker, 1130), "a tap");
        assert!(!hears(key, minimap, 1120 + PRESS_MS));
        key.step(true, true, 2000);
        assert!(hears(key, picker, 2000 + HOLD_MS) && !hears(key, minimap, 2000 + HOLD_MS), "held");
        key.step(false, true, 2500);
        assert!(!hears(key, minimap, 2510), "no minimap after it");
        // Alt+Tab: away before it is let go.
        key.step(true, true, 3000);
        key.away(false);
        key.step(false, true, 3050);
        assert!(!hears(key, minimap, 3060));
        assert_eq!(picker_key(&live, minimap, z, key, 3060), None, "Z is as ever");
    }

    #[test]
    fn with_no_radio_the_key_is_the_covers_at_once() {
        let mut key = Shared::new();
        key.step(true, false, 1000);
        assert_eq!((key.held(1500), key.tapped(1000)), (false, None));
        key.step(true, true, 1500);
        assert!(!key.held(2000), "nor halfway through a press");
        key.step(false, true, 2100);
        assert_eq!(key.tapped(2100), None);
    }

    #[test]
    fn the_shipped_file_has_the_radio_on_the_cover_key() {
        let live = parse(DEFAULT_BINDINGS, pad_source);
        assert_eq!(shared_key(&live), Some(u32::from(b'Q')));
        assert_eq!(live.buttons[&COVER], [u32::from(b'Q')]);
        // What the mouse presses has a line of its own, or there is nothing to press.
        for name in NAMES {
            assert!(live.actions.contains_key(&action_hash(name)), "{name}");
        }
        let quieter = &live.actions[&action_hash("INPUT_HUD_QUICK_SELECT_AUDIO_VOLUME_DECREASE")];
        assert!(!quieter.keys.contains(&u32::from(b'Q')), "held for the menu, it would turn the radio down");
        let moved = parse("RB = Q\nINPUT_PLAYER_MENU = none, Y\n", pad_source);
        assert_eq!(shared_key(&moved), None, "on a key of its own nothing is told apart");
    }
}
