//! A left click with empty hands is the melee attack, beside its own key (R): a tap light, held heavy, as that key.
//!
//! Only on foot in play, with no weapon out, nothing carried and not aiming: a weapon's click is its shot, a bottle's its
//! throw. A press begun as one is that until it is let go, so a gun taken out meanwhile does not fire. Not where the
//! title shows a prompt of the right trigger, which is the left button's: something beside the player that is used with it
//! (a trash can) has the click, also with a drink in the hand.
//!
//! With something to eat or drink in the hand, and no weapon, the click is the key that does it (RB's, Q), held as long,
//! and RB's prompt shows the left button ([`shows`]): the click is the whole key, whatever the prompt's action is. The key
//! itself is only the radio's then ([`drinks`]).

use std::sync::{Mutex, OnceLock, PoisonError};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};

use crate::native_input::action_hash;
use crate::reborn::held::SIP;

const LEFT_MOUSE: u32 = 0x01;
const ATTACKS: [&str; 9] = [
    "INPUT_MELEE_ATTACK_LIGHT",
    "INPUT_MELEE_ATTACK",
    "INPUT_MELEE_ATTACK_COMBO",
    "INPUT_MELEE_GRAPPLE_ATTACK_LIGHT",
    "INPUT_MELEE_GRAPPLE_ATTACK",
    "INPUT_MELEE_ATTACK_HEAVY",
    "INPUT_MELEE_ATTACK_HOLD_ON",
    "INPUT_MELEE_GRAPPLE_ATTACK_HEAVY",
    "INPUT_MELEE_GRAPPLE_ATTACK_HOLD_ON",
];

/// From the mapping scan: the attack on foot is on, and nothing is carried in a hand.
static MAY: AtomicBool = AtomicBool::new(false);
/// There is something to eat or drink in the hand (from the mapping scan), and the key the click presses for it, else 0.
static SIPS: AtomicBool = AtomicBool::new(false);
static KEY: AtomicU32 = AtomicU32::new(0);
/// The mappings of the sip, from the scan: read as its prompt is drawn, which may be before the next scan.
static SIP_MAPPINGS: Mutex<Vec<u64>> = Mutex::new(Vec::new());
/// A click would be a sip now, were there a drink in the hand.
static FREE: AtomicBool = AtomicBool::new(false);
const RB: u32 = 0x300b;
const RT: u32 = 0x300c;
static WAS: AtomicBool = AtomicBool::new(false);
static PRESS: AtomicBool = AtomicBool::new(false);
/// The press is a sip, not a punch.
static SIPPING: AtomicBool = AtomicBool::new(false);

fn hashes() -> &'static [u32; 9] {
    static H: OnceLock<[u32; 9]> = OnceLock::new();
    H.get_or_init(|| ATTACKS.map(action_hash))
}

/// `INPUT_ITEM_HAND_SWAP` is on while something is carried (a drink; live, 2026-12-30).
fn may(on: impl Fn(u32) -> bool) -> bool {
    on(action_hash("INPUT_ATTACK")) && on(hashes()[1]) && !on(action_hash("INPUT_ITEM_HAND_SWAP"))
}

pub fn note(on: impl Fn(u32) -> bool) {
    SIPS.store(on(SIP), Relaxed);
    MAY.store(may(on), Relaxed);
}

pub fn note_mappings(sip: Vec<u64>) {
    *SIP_MAPPINGS.lock().unwrap_or_else(PoisonError::into_inner) = sip;
}

/// Whether a prompt with these sources shows the left button: RB alone (first of a set, with no second), the click a sip.
pub fn shows(sources: &[u32], none: u32, on: impl Fn(u64) -> bool) -> bool {
    if sources.first() != Some(&RB) || sources.get(1) != Some(&none) {
        return false;
    }
    let sips = SIPS.load(Relaxed) || SIP_MAPPINGS.lock().unwrap_or_else(PoisonError::into_inner).iter().any(|&m| on(m));
    let (free, scanned) = (FREE.load(Relaxed), SIPS.load(Relaxed));
    static LAST: AtomicU32 = AtomicU32::new(u32::MAX);
    let now = u32::from(free) | u32::from(scanned) << 1 | u32::from(sips) << 2;
    if LAST.swap(now, Relaxed) != now {
        tracing::info!(free, scanned, sips, "native input: a prompt of the drink's key is drawn");
    }
    free && sips
}

/// Who works RB (a key of it) while there is something to eat or drink in the hand: the click by itself, `Some(whether it
/// does now)`, or `None`: the key, as ever (nothing in the hand, or a weapon in the other one, whose shot the click is).
pub fn drinks() -> Option<bool> {
    let clicks = KEY.load(Relaxed) != 0;
    (clicks || SIPS.load(Relaxed) && FREE.load(Relaxed)).then_some(clicks)
}

/// Whether the left button is RT's, and the key of RB.
fn keys(live: &crate::native_live::Live) -> (bool, u32) {
    (live.buttons.get(&RT).is_some_and(|keys| keys.contains(&LEFT_MOUSE)), crate::reborn::shop::plain(live.buttons.get(&RB)))
}

/// Whether the press is a punch, from the button `held`, the one that `was`, and whether it is `ours` already.
fn next(held: bool, was: bool, ours: bool, may: bool) -> bool {
    held && (ours || !was && may)
}

/// Each frame, before any key is fed. `held`: the left button, in front; `free`: on foot with no weapon, and nothing else
/// has the button; `empty`: nor is there anything in the hand or asked of the button.
pub fn step(held: bool, free: bool, empty: bool) {
    let was = WAS.swap(held, Relaxed);
    // The click is the title's fire (RT's) here; on something else of the player's own it stays that. Nor is it a sip
    // where that has no key to press.
    let (fires, sip_key) = crate::native_live::read(|live| keys(live));
    let sips = SIPS.load(Relaxed) && sip_key != 0;
    // A thing beside the player asks for the button (a trash can): the click is the title's own, whatever is in the hand.
    static THING: AtomicBool = AtomicBool::new(false);
    if held && !was {
        THING.store(free && crate::enter::thing_asked(), Relaxed);
        said(free, sips, empty);
    } else if !held && THING.swap(false, Relaxed) {
        crate::enter::thing_done();
    }
    let free = free && !THING.load(Relaxed);
    FREE.store(free && fires && sip_key != 0, Relaxed);
    if held && !was {
        SIPPING.store(sips, Relaxed);
    }
    let ours = next(held, was, PRESS.load(Relaxed), free && fires && (sips || !SIPS.load(Relaxed) && empty && MAY.load(Relaxed)));
    // Finished: the key is not held on, it would be cover's.
    let key = if ours && sips && SIPPING.load(Relaxed) { sip_key } else { 0 };
    KEY.store(key, Relaxed);
    if PRESS.swap(ours, Relaxed) != ours && ours {
        static SAID: std::sync::Once = std::sync::Once::new();
        SAID.call_once(|| tracing::info!("native input: a left click with no weapon in the hand is a punch, or a sip"));
    }
}

/// The first clicks on foot with no weapon, in the log: what they were, and the prompts there were.
fn said(free: bool, sips: bool, empty: bool) {
    static SAID: AtomicU32 = AtomicU32::new(0);
    if free && SAID.fetch_add(1, Relaxed) < 120 {
        let (thing, may) = (crate::enter::thing_asked(), MAY.load(Relaxed));
        tracing::info!(thing, sips, empty, may, prompts = %crate::enter::lately(), "native input: a left click on foot");
    }
}

/// Whether the press of `vk` is a punch: nothing else hears it.
pub fn took(vk: u32) -> bool {
    vk & 0xff == LEFT_MOUSE && PRESS.load(Relaxed)
}

/// Whether the click presses the key `vk` now.
pub fn holds(vk: u32) -> bool {
    vk != 0 && vk == KEY.load(Relaxed)
}

/// Whether it works `action` now.
pub fn presses(action: u32) -> bool {
    PRESS.load(Relaxed) && !SIPPING.load(Relaxed) && hashes().contains(&action)
}

#[cfg(test)]
mod tests {
    use super::{action_hash, hashes, may, next};

    #[test]
    fn a_click_is_a_punch_to_its_end_and_only_if_it_began_as_one() {
        assert!(next(true, false, false, true));
        assert!(next(true, true, true, false), "a gun came to the hand: it does not fire");
        assert!(!next(true, true, false, true), "still held after a shot");
        assert!(!next(true, false, false, false) && !next(false, true, true, true));
    }

    #[test]
    fn a_click_with_a_drink_is_its_key_until_it_is_finished() {
        use super::*;
        let shipped = |text: &str| keys(&crate::native_live::parse(text, crate::native_input::pad_source));
        assert_eq!(shipped(crate::native_input::DEFAULT_BINDINGS), (true, 0x51));
        assert_eq!(shipped("RT = K\nRB = Mouse4\n"), (false, 0), "keys of the player's own");
        if !crate::native_live::read(|live| keys(live)).0 {
            crate::native_live::set_for_test(crate::native_live::parse(crate::native_input::DEFAULT_BINDINGS, crate::native_input::pad_source));
        }
        note(|h| h == SIP);
        step(true, true, false);
        let q = 0x51;
        assert_eq!((KEY.load(Relaxed), drinks()), (q, Some(true)));
        let prompt = [RB, 0xf000, 0x102c, 0xf000];
        assert!(shows(&prompt, 0xf000, |_| false));
        assert!(took(LEFT_MOUSE) && !presses(hashes()[1]), "no punch");
        note(|_| false);
        step(true, true, true);
        assert!(!holds(q) && took(LEFT_MOUSE), "finished, the button still held: neither cover nor a punch");
        step(false, true, true);
        assert_eq!(drinks(), None, "nothing in the hand: the key is cover's");
        note(|h| h == SIP);
        step(false, true, true);
        assert_eq!(drinks(), Some(false), "the key itself is no sip");
        step(false, false, false);
        step(true, false, false);
        assert_eq!(drinks(), None, "with a weapon it is the key's");
        assert!(!took(LEFT_MOUSE), "a weapon in the other hand: its shot");
        assert!(!shows(&prompt, 0xf000, |_| false), "so the prompt is the key's");
        step(false, false, false);
    }

    #[test]
    fn only_the_drinks_key_by_itself_shows_the_button() {
        use super::*;
        let none = 0xf000;
        for sources in [&[0x3006, none, 0x102c, none][..], &[RB, 0x2205], &[0x3007, none, RB, none], &[]] {
            assert!(!shows(sources, none, |_| true));
        }
    }

    #[test]
    fn it_needs_play_and_nothing_carried() {
        let on = |names: &'static [&'static str]| move |h: u32| names.iter().any(|n| action_hash(n) == h);
        assert!(may(on(&["INPUT_ATTACK", "INPUT_MELEE_ATTACK"])));
        assert!(!may(on(&["INPUT_ATTACK", "INPUT_MELEE_ATTACK", "INPUT_ITEM_HAND_SWAP"])), "a drink, a bottle");
        assert!(!may(on(&["INPUT_MELEE_ATTACK"])) && !may(on(&["INPUT_ATTACK"])));
    }

    #[test]
    fn every_attack_has_a_line_to_be_pressed_by() {
        let live = crate::native_live::parse(crate::native_input::DEFAULT_BINDINGS, crate::native_input::pad_source);
        assert!(hashes().iter().all(|h| live.actions.get(h).is_some_and(|a| a.keys == [0x52])));
    }
}
