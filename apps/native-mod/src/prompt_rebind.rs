//! Prompts of actions rebound by name (`INPUT_DIVE = none, Ctrl`): they show
//! the action's own key.
//!
//! The title keeps actions in its prompts, not buttons. To draw one it walks
//! the sources of the action's first mapping (`0x1b4e4a0`, build 1.0.2.1) and
//! gets an icon for each pad source; keys have none. So an action moved off
//! its button still shows the button's icon, which the key caps draw as the
//! button's key. After that walk, for a mapping native input gave an action's
//! own key, the icon is swapped for one whose cap shows that key (every key
//! has an icon added to the movie, `larp_game::prompts::icon_for_key`). Other actions of the same button keep theirs.

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{LazyLock, Mutex, PoisonError};

/// The walk of a mapping's sources: `rcx` = source set `{cap, count, ptr}` of
/// 12-byte entries, `rdx` = icon list, `r8b` = flag; returns the list's count.
const WALK: usize = 0x01b4_e4a0;
/// `push r15; push r14; push r13`.
const WALK_ENTRY: [u8; 6] = [0x41, 0x57, 0x41, 0x56, 0x41, 0x55];
/// The icon list: up to 6 `i32` icon numbers, their count at `+0x18`.
const LIST_ROOM: i32 = 6;
const LIST_COUNT: usize = 0x18;
const MOST_ENTRIES: usize = 32;
/// The most source sets remembered; the game makes new ones as contexts load.
const MOST_SETS: usize = 4096;

type Walk = unsafe extern "win64" fn(usize, usize, usize) -> usize;
static ORIGINAL: AtomicUsize = AtomicUsize::new(0);

/// A rebound action's mapping.
#[derive(Clone)]
struct Rebound {
    /// The source its own keys are fed as.
    own: u32,
    /// The action's name hash.
    hash: u32,
    action: String,
    /// The controller button whose line's keys work the action, when the game's preset put it on another
    /// ([`crate::presets`]); 0: none.
    button: u32,
}

/// By the address of the mapping's source set.
static SETS: LazyLock<Mutex<HashMap<u64, Rebound>>> = LazyLock::new(Mutex::default);

/// Native input gave the mapping whose source set is at `set` the keys of the
/// action `hash`, fed as source `own`.
pub fn note(set: u64, own: u32, hash: u32, action: &str) {
    note_button(set, own, hash, action, 0);
}

/// [`note`], for an action the game's preset moved off `button`, whose line's keys it takes, fed as source `own`.
pub fn note_button(set: u64, own: u32, hash: u32, action: &str, button: u32) {
    let mut sets = SETS.lock().unwrap_or_else(PoisonError::into_inner);
    if sets.len() >= MOST_SETS {
        sets.clear();
    }
    sets.insert(
        set,
        Rebound {
            own,
            hash,
            action: action.to_owned(),
            button,
        },
    );
}

/// The actions on in the prying minigame at the story's start (live, 2026-12-17): a set
/// of plain minigame actions (`INPUT_MINIGAME_MOVE_LR` / `_UD`, `_ROTATE_LEFT_STICK_X` / `_Y` among them), none of
/// them a gym's. Its "PULL" needs
/// both triggers held, so its line keeps both pictures, unlike the gym's ([`gym_prompt`]).
pub const PRYING: [u32; 10] = [
    0xb671_62ed, 0x5909_b64b, 0x1788_c283, 0x226e_b1ef, 0x597c_337f, 0x5b52_aeaf, 0xa590_4329, 0xb291_5fe0, 0xf431_d57a, 0xf978_1997,
];

/// The source sets of [`PRYING`]'s right trigger, as the last mapping scan saw them.
static PRYING_SETS: LazyLock<Mutex<HashSet<u64>>> = LazyLock::new(Mutex::default);

pub fn note_prying(sets: HashSet<u64>) {
    *PRYING_SETS.lock().unwrap_or_else(PoisonError::into_inner) = sets;
}

/// Whether the source set at `set` is the prying minigame's.
fn prying(set: usize) -> bool {
    static SAID: std::sync::Once = std::sync::Once::new();
    let is = PRYING_SETS.lock().unwrap_or_else(PoisonError::into_inner).contains(&(set as u64));
    if is {
        SAID.call_once(|| tracing::info!("native input: pull prompt shows both buttons"));
    }
    is
}

/// The key the action's prompts show now, if its own.
fn own_key(rebound: &Rebound) -> Option<u8> {
    crate::native_live::read(|live| {
        if let Some(key) = crate::native_input::table_camera_key(live, rebound.hash) {
            return u8::try_from(key).ok();
        }
        if let Some(key) = crate::vehicle_menu::prompt_key(live, rebound.hash) {
            return u8::try_from(key).ok();
        }
        // In a shop's mirror the right mouse zooms: back shows its button's key.
        if crate::native_input::is_menu_back(rebound.hash) && crate::native_input::shop_mirror() {
            return None;
        }
        // Moved by the preset, with no line of its own: its Default button's key.
        if rebound.button != 0 && !live.actions.contains_key(&rebound.hash) {
            return live.buttons.get(&rebound.button).and_then(|keys| keys.first()).and_then(|&k| u8::try_from(k).ok());
        }
        let action = live.actions.get(&rebound.hash)?;
        let key = *action.keys.first()?;
        shows_own_key(&rebound.action, action.blocked).then_some(key as u8)
    })
}

/// Whether the prompts of the action named `action` show its own key:
/// when its line took the button's keys away (`blocked`), and, for the
/// others, outside the menus, whose prompts keep the button's key.
fn shows_own_key(action: &str, blocked: bool) -> bool {
    blocked || !(action.starts_with("INPUT_FRONTEND_") || action.starts_with("INPUT_CURSOR_"))
}

/// Places the walk's detour. Before the title runs.
pub fn install(base: usize) {
    let sticks: Pair = pair;
    // SAFETY: as below, with `pair`.
    if let Err(e) = unsafe { larp_loader::detour(base + PAIR, &PAIR_ENTRY, &[], sticks as usize, &PAIR_ORIGINAL) } {
        tracing::warn!(error = %e, "native input: prompts of whole sticks stay blank");
    }
    let one_picture: Together = together;
    // SAFETY: as below, with `together`; its fifth instruction is the stack's, with no relative operand.
    if let Err(e) = unsafe { larp_loader::detour(base + TOGETHER, &TOGETHER_ENTRY, &[], one_picture as usize, &TOGETHER_ORIGINAL) } {
        tracing::warn!(error = %e, "native input: the scope zoom's prompt keeps the arrows");
    }
    let hook: Walk = walk;
    // SAFETY: this build (native input checks its hash), no title thread runs
    // yet, three whole pushes, and `walk` has the function's signature.
    match unsafe { larp_loader::detour(base + WALK, &WALK_ENTRY, &[], hook as usize, &ORIGINAL) } {
        Ok(()) => tracing::info!("native input: prompts of rebound actions show their own key"),
        Err(e) => {
            tracing::warn!(error = %e, "native input: prompts of rebound actions keep the button's key")
        }
    }
}

/// The one picture of two actions' sources (each action's first and second): a whole stick for its two axes.
/// It knows only the pad's own stick sources, so the line of two stick actions and meditation's marks were blank.
const PAIR: usize = 0x022d_70d0;
/// `push rsi; push rdi; push rbx; sub rsp, 20h`.
const PAIR_ENTRY: [u8; 7] = [0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x20];
type Pair = unsafe extern "win64" fn(u32, u32, u32, u32) -> i32;
static PAIR_ORIGINAL: AtomicUsize = AtomicUsize::new(0);

unsafe extern "win64" fn pair(first: u32, first_second: u32, other: u32, other_second: u32) -> i32 {
    // SAFETY: the detour stored the original before it could be reached.
    let original: Pair = unsafe { std::mem::transmute(PAIR_ORIGINAL.load(Ordering::Acquire)) };
    let pad = crate::native_input::pictured_stick;
    if crate::native_input::dial_axis(first).is_some() && crate::native_input::dial_axis(other).is_some() {
        // SAFETY: as below, the left stick's own two sources.
        return unsafe { original(0x3010, first_second, 0x3011, other_second) };
    }
    // SAFETY: four numbers, as the title passes.
    unsafe { original(pad(first), first_second, pad(other), other_second) }
}

/// The one picture of a line's two or four actions, -1 for none: then the title walks each action ([`WALK`]).
/// `rcx` = the actions' mappings, `{cap, count, ptr}` of 16-byte references (the mapping at `+8`).
const TOGETHER: usize = 0x022d_9b00;
/// `push r14; push rsi; push rdi; push rbx; sub rsp, 78h`.
const TOGETHER_ENTRY: [u8; 9] = [0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xec, 0x78];
type Together = unsafe extern "win64" fn(usize) -> i32;
static TOGETHER_ORIGINAL: AtomicUsize = AtomicUsize::new(0);

/// Scope and binocular zoom's two actions are on the D-pad's up and down, which make one picture of both arrows; their
/// keys are their own, so each is drawn by itself, by [`walk`].
unsafe extern "win64" fn together(mappings: usize) -> i32 {
    static SAID: std::sync::Once = std::sync::Once::new();
    // SAFETY: the title's own argument.
    let sets = unsafe { mapping_sets(mappings) };
    if larp_game::prompts::hook::showing_key_caps() && sets.len() == 2 && sets.into_iter().all(zooms_on_its_own_key) {
        SAID.call_once(|| tracing::info!("native input: the scope zoom's prompt shows its own two keys"));
        return -1;
    }
    // SAFETY: the detour stored the original before it could be reached; the title's own argument.
    unsafe {
        let original: Together = std::mem::transmute(TOGETHER_ORIGINAL.load(Ordering::Acquire));
        original(mappings)
    }
}

/// The source sets of the mappings in the title's list at `list` ([`TOGETHER`]); 0 for one that is gone.
///
/// # Safety
/// `list` is such a list.
unsafe fn mapping_sets(list: usize) -> Vec<usize> {
    // SAFETY: by contract; the title reads the same fields.
    unsafe {
        let count = ((list + 4) as *const u32).read_unaligned() as usize;
        let references = ((list + 8) as *const usize).read_unaligned();
        if count > 4 || references == 0 {
            return Vec::new();
        }
        (0..count)
            .map(|n| ((references + n * 16 + 8) as *const usize).read_unaligned())
            .map(|mapping| if mapping == 0 { 0 } else { ((mapping + 0x10) as *const usize).read_unaligned() })
            .collect()
    }
}

/// Whether the source set at `set` is a scope zoom action's, on a key with a picture.
fn zooms_on_its_own_key(set: usize) -> bool {
    let rebound = SETS.lock().unwrap_or_else(PoisonError::into_inner).get(&(set as u64)).cloned();
    set != 0
        && rebound
            .filter(|r| crate::native_input::blocks_scope_zoom_pad_keys(r.hash) && holds(set, r.own))
            .and_then(|r| own_key(&r))
            .is_some_and(|key| larp_game::prompts::icon_for_key(key).is_some())
}

/// The log names each prompt's action the first time it is drawn: which line a key is missing from.
fn log_once(set: usize, rebound: Option<&Rebound>) {
    static SEEN: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Mutex::default);
    let of = match rebound {
        Some(rebound) => rebound.action.clone(),
        None => format!("{:x?} set={set:#x}", set_sources(set)),
    };
    let mut seen = SEEN.lock().unwrap_or_else(PoisonError::into_inner);
    if seen.len() < 400 && seen.insert(of.clone()) {
        tracing::info!(menu = larp_hle::native::game_menu(), "prompt drawn: {of}");
    }
}

unsafe extern "win64" fn walk(sources: usize, list: usize, flag: usize) -> usize {
    // SAFETY: the detour stored the original before it could be reached.
    let original: Walk = unsafe { std::mem::transmute(ORIGINAL.load(Ordering::Acquire)) };
    // SAFETY: the title's icon list, which the original reads the same way.
    let count = || unsafe { ((list + LIST_COUNT) as *const i32).read() };
    let before = count();
    // SAFETY: the title's own arguments.
    let result = unsafe { original(sources, list, flag) };
    let rebound = SETS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&(sources as u64))
        .cloned();
    log_once(sources, rebound.as_ref());
    crate::enter::drawn(&set_sources(sources), false);
    // SAFETY: the list the original has just filled; 6 numbers precede the count.
    let icons = unsafe { &mut *(list as *mut [i32; LIST_ROOM as usize]) };
    let after = count();
    let caps = larp_game::prompts::hook::showing_key_caps();
    // A turned left stick: once for its two axes, the whole stick's picture (in key caps, the hook shows it as the
    // mouse while the mouse turns it).
    if (0..LIST_ROOM).contains(&after) && turns(sources) {
        let icon = 17;
        if icons[..after as usize].contains(&icon) {
            return result;
        }
        icons[after as usize] = icon;
        // SAFETY: as above.
        unsafe { ((list + LIST_COUNT) as *mut i32).write(after + 1) };
        return (after + 1) as usize;
    }
    // Pool's stick actions (placing the ball, pulling the cue back): a picture of the keys.
    if caps && let Some(icon) = pool_stick_icon(sources) && (0..LIST_ROOM).contains(&after) && !added(icons, before, after).is_some_and(|a| a.contains(&icon)) {
        icons[after as usize] = icon;
        // SAFETY: as above.
        unsafe { ((list + LIST_COUNT) as *mut i32).write(after + 1) };
        return (after + 1) as usize;
    }
    // The radio's rows go by the mouse up / down (and a key), a source the title has no picture for: only the black disc under it showed.
    if caps
        && after == before
        && (0..LIST_ROOM).contains(&after)
        && larp_game::prompts::has_vertical_move_icon()
        && set_sources(sources).into_iter().any(crate::native_input::radio_rows)
    {
        // The key that goes down them, if there is one.
        let key = crate::native_live::read(|live| live.vehicle_menu[1].first().copied()).and_then(|vk| u8::try_from(vk).ok());
        icons[after as usize] = key.and_then(larp_game::prompts::icon_for_key).unwrap_or(larp_game::prompts::VERTICAL_MOVE_ICON) as i32;
        // SAFETY: as above.
        unsafe { ((list + LIST_COUNT) as *mut i32).write(after + 1) };
        return (after + 1) as usize;
    }
    // A cash machine: the middle button zooms, for the left one selects; the wheel scrolls, which had no picture.
    if caps
        && let Some(picture) = crate::enter::machine_picture(&set_sources(sources), crate::native_input::mapping_on)
        && (0..LIST_ROOM).contains(&before)
        && let Some(icon) = match picture {
            crate::enter::MachinePicture::Zoom => larp_game::prompts::icon_for_key(0x04),
            crate::enter::MachinePicture::Scroll => larp_game::prompts::has_vertical_move_icon().then_some(larp_game::prompts::VERTICAL_SCROLL_ICON),
        }
    {
        icons[before as usize] = icon as i32;
        // SAFETY: as above.
        unsafe { ((list + LIST_COUNT) as *mut i32).write(before + 1) };
        return (before + 1) as usize;
    }
    if caps && let Some(icon) = left_select(&set_sources(sources)) && let Some(new_count) = swap(icons, before, after, icon as i32) {
        // SAFETY: as above.
        unsafe { ((list + LIST_COUNT) as *mut i32).write(new_count) };
        return new_count as usize;
    }
    if caps && let Some(icon) = right_back(&set_sources(sources)).or_else(|| phone_up(&set_sources(sources))) && let Some(new_count) = swap(icons, before, after, icon as i32) {
        // SAFETY: as above.
        unsafe { ((list + LIST_COUNT) as *mut i32).write(new_count) };
        return new_count as usize;
    }
    // A drink in the hand: the left button is its key too, and shown for it. Not told to `enter`: it asks for no click.
    if caps
        && !larp_hle::native::game_menu()
        && (rebound.as_ref().is_some_and(|r| r.hash == crate::reborn::held::SIP && crate::sip::free())
            || crate::sip::shows(&set_sources(sources), crate::native_input::NO_SOURCE, crate::native_input::mapping_on))
        && let Some(icon) = larp_game::prompts::icon_for_key(0x01)
        && let Some(new_count) = swap(icons, before, after, icon as i32)
    {
        // SAFETY: as above.
        unsafe { ((list + LIST_COUNT) as *mut i32).write(new_count) };
        return new_count as usize;
    }
    // The address may since hold another set.
    let zooms = rebound.as_ref().is_some_and(|r| crate::native_input::blocks_scope_zoom_pad_keys(r.hash));
    let own = rebound
        .filter(|r| holds(sources, r.own))
        .and_then(|r| own_key(&r))
        .or_else(|| crate::native_input::camera_menu_key().filter(|_| holds(sources, crate::native_live::MENU_SOURCE)));
    let Some(key) = own else {
        if caps {
            moved_buttons(icons, before, after);
            // On the title's menus a button keeps its own icon: it shows the same key, and only the buttons' icons
            // say where they are for the mouse to click them (`larp_game::prompts::place`), the added ones do not.
            if larp_hle::native::game_menu() && larp_hle::mouselook::menu_or_paused() != Some("shop_menu") {
                if let Some(count) = zoom_prompt(icons, after) {
                    // SAFETY: as above.
                    unsafe { ((list + LIST_COUNT) as *mut i32).write(count) };
                    return usize::try_from(count).unwrap_or(result);
                }
                return result;
            }
            // The gym's set: its line shows LT's and RT's caps for one thing (LIFT / LOWER, either): the right mouse is the
            // set, the left one does nothing. The line is drawn when the equipment opens, before the set's actions are seen on.
            if holds(sources, 0x300c) && !crate::native_input::script_menu() && !prying(sources) {
                // SAFETY: as above.
                let result = gym_prompt(icons, before, after, unsafe { &mut *((list + LIST_COUNT) as *mut i32) }).unwrap_or(result);
                let final_count = count();
                normalize_key_icons(icons, final_count);
                return result;
            }
            normalize_key_icons(icons, after);
        }
        return result;
    };
    if key == 0x01 {
        crate::enter::drawn(&[], true);
    }
    let icon = larp_game::prompts::icon_for_key(key);
    let (true, Some(icon)) = (caps, icon) else {
        return result;
    };
    // Scope and binocular zoom on the wheel: one picture for its two ways.
    if zooms && let Some(new_count) = one_wheel(icons, before, after, key) {
        // SAFETY: as above.
        unsafe { ((list + LIST_COUNT) as *mut i32).write(new_count) };
        return new_count as usize;
    }
    // The grab on its own key: its pad entry went to the key's stand-in, so the title had no picture to draw.
    let drawn = swap(icons, before, after, icon as i32)
        .or_else(|| crate::native_input::shielded_set(sources as u64).then(|| put(icons, before, after, icon as i32)).flatten());
    match drawn {
        Some(new_count) => {
            // SAFETY: as above.
            unsafe { ((list + LIST_COUNT) as *mut i32).write(new_count) };
            new_count as usize
        }
        None => result,
    }
}

/// The left button's picture for a prompt of the select button (A by itself), where a click selects as its key does.
fn left_select(sources: &[u32]) -> Option<u32> {
    use larp_hle::native::{game_menu, menu_clicks, menu_pointer, set_left_selects};
    const RT: u32 = 0x300c;
    /// When a menu last drew a prompt of the right trigger, whose picture is the same.
    static TRIGGER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let menu = menu_clicks();
    let now = crate::reborn::now_ms();
    if menu && sources.contains(&RT) {
        TRIGGER.store(now.max(1), Ordering::Relaxed);
        set_left_selects(false);
    }
    if sources.first() != Some(&0x3006) || sources.get(1) != Some(&crate::native_input::NO_SOURCE) || crate::vehicle_menu::up() {
        return None;
    }
    // The menus' prompts can be clicked, by the pictures of the pad's buttons alone (`larp_game::prompts::place`).
    if menu {
        let trigger = TRIGGER.load(Ordering::Relaxed);
        let free = trigger == 0 || now.saturating_sub(trigger) > 1000;
        let icon = free.then(larp_game::prompts::left_button_icon).flatten().filter(|_| {
            crate::native_live::read(|live| live.buttons.get(&RT).and_then(|keys| keys.first()) == Some(&0x01))
        });
        if icon.is_some() {
            set_left_selects(true);
        }
        return icon;
    }
    let points = crate::reborn::shop::points();
    if game_menu() && !menu_pointer() && !points {
        return None;
    }
    let shop = points || larp_hle::native::shop_menu() && menu_pointer() && !crate::reborn::shop::mirror();
    (shop || crate::keypad::up() || crate::wheel_click::left_takes() || crate::enter::shows(crate::native_input::mapping_on))
        .then(|| larp_game::prompts::icon_for_key(0x01))
        .flatten()
}

/// The right button's picture for a prompt of the back button (B by itself), where a right click goes back as its key does.
/// Not where it is held for something else (a shop's screen without a list, a minigame's aim): there the key alone goes back.
fn right_back(sources: &[u32]) -> Option<u32> {
    use larp_hle::native::{game_menu, menu_clicks, menu_pointer, set_right_backs};
    const LT: u32 = 0x3009;
    const RIGHT: u8 = 0x02;
    /// When a menu last drew a prompt of the left trigger, whose picture is the same.
    static TRIGGER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let menu = menu_clicks();
    let now = crate::reborn::now_ms();
    if menu && sources.contains(&LT) {
        TRIGGER.store(now.max(1), Ordering::Relaxed);
        set_right_backs(false);
    }
    if sources.first() != Some(&0x3005) || sources.get(1) != Some(&crate::native_input::NO_SOURCE) || crate::vehicle_menu::up() {
        return None;
    }
    if menu {
        // The trigger's own picture can be clicked; where that one is the trigger's, the added one still says what goes back.
        let trigger = TRIGGER.load(Ordering::Relaxed);
        let free = trigger == 0 || now.saturating_sub(trigger) > 1000;
        let icon = free.then(larp_game::prompts::right_button_icon).flatten().filter(|_| {
            crate::native_live::read(|live| live.buttons.get(&LT).and_then(|keys| keys.first()) == Some(&u32::from(RIGHT)))
        });
        set_right_backs(icon.is_some());
        return icon.or_else(|| larp_game::prompts::icon_for_key(RIGHT));
    }
    let points = crate::reborn::shop::points();
    let shop = points || larp_hle::native::shop_menu() && menu_pointer() && !crate::reborn::shop::mirror();
    let back = if game_menu() && !menu_pointer() { points } else { shop || crate::keypad::up() || crate::enter::shows_back(crate::native_input::mapping_on) };
    static SAID: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    if !back && SAID.fetch_add(1, Ordering::Relaxed) < 60 {
        tracing::info!(menu = game_menu(), mirror = crate::reborn::shop::mirror(), "a prompt of the back button, not by the right button's rule: {sources:x?}");
    }
    back.then(|| larp_game::prompts::icon_for_key(RIGHT)).flatten()
}

/// The phone's mouse button for the prompt that brings it up in bed, which is the menus' up (the Up arrow does it too).
fn phone_up(sources: &[u32]) -> Option<u32> {
    if larp_hle::native::game_menu() || !crate::enter::brings_phone_up(sources, crate::native_input::mapping_on) {
        return None;
    }
    let key = crate::native_live::read(|live| live.phone_mouse.first().copied())?;
    larp_game::prompts::icon_for_key(u8::try_from(key).ok()?)
}

/// Whether the set at `set` holds an axis of a minigame's turned stick, which the title has no picture for.
fn turns(set: usize) -> bool {
    set_sources(set).into_iter().any(|s| crate::native_input::dial_axis(s).is_some())
}

/// The picture for a set that holds one of pool's stick axes ([`crate::native_input::pool_prompt_icon`]).
fn pool_stick_icon(set: usize) -> Option<i32> {
    set_sources(set).into_iter().find_map(crate::native_input::pool_prompt_icon)
}

/// The first and second sources of the set at `set`.
fn set_sources(set: usize) -> Vec<u32> {
    // SAFETY: the set the title's walk has just read (as in [`holds`]).
    unsafe {
        let count = ((set + 4) as *const u32).read_unaligned() as usize;
        let entries = ((set + 8) as *const usize).read_unaligned();
        if count > MOST_ENTRIES || entries == 0 {
            return Vec::new();
        }
        (0..count).flat_map(|n| [(entries + n * 12) as *const u32, (entries + n * 12 + 4) as *const u32]).map(|at| at.read_unaligned()).collect()
    }
}

/// A line of both triggers in a pause menu is the zoom (the map's, photo mode's): the wheel's keys.
fn zoom_prompt(icons: &mut [i32], after: i32) -> Option<i32> {
    let key = |vk: u32| {
        u8::try_from(vk)
            .ok()
            .and_then(larp_game::prompts::icon_for_key)
            .and_then(|i| i32::try_from(i).ok())
    };
    let photo = |n: usize| crate::native_live::read(|live| live.photo[n].first().copied());
    let (mut closer, mut further) = (Some(0x0a), Some(0x0b));
    if !larp_hle::mouselook::map_active() {
        (closer, further) = (photo(0), photo(1));
    }
    let vertical_scroll = matches!(
        (closer, further),
        (Some(0x0a), Some(0x0b)) | (Some(0x0b), Some(0x0a))
    );
    let (Some(closer_icon), Some(further_icon)) = (closer.and_then(key), further.and_then(key))
    else {
        return None;
    };
    let triggers = both_triggers(
        icons,
        after,
        [key(0x02), key(0x01)],
        [closer_icon, further_icon],
    );
    if vertical_scroll
        && let Ok(vertical_icon) = i32::try_from(larp_game::prompts::VERTICAL_SCROLL_ICON)
        && let Some((left, right)) = triggers
    {
        return collapse_trigger_icons(icons, after, left, right, vertical_icon);
    }
    None
}

fn collapse_trigger_icons(
    icons: &mut [i32],
    count: i32,
    left: usize,
    right: usize,
    to: i32,
) -> Option<i32> {
    let shown = icons.get_mut(..usize::try_from(count).ok()?)?;
    if left >= right || right >= shown.len() {
        return None;
    }
    shown[left] = to;
    shown.copy_within(right + 1.., right);
    Some(count - 1)
}

/// Both triggers' pictures among the first `count` (a button's own, or its mouse button's) become `to`.
fn both_triggers(
    icons: &mut [i32],
    count: i32,
    mouse: [Option<i32>; 2],
    to: [i32; 2],
) -> Option<(usize, usize)> {
    let shown = usize::try_from(count)
        .ok()
        .and_then(|n| icons.get_mut(..n))?;
    let at = |button: i32, mouse: Option<i32>| {
        shown
            .iter()
            .position(|&i| i == button || Some(i) == mouse)
    };
    let (left, right) = (at(35, mouse[0])?, at(37, mouse[1])?);
    let (left, right) = (left.min(right), left.max(right));
    shown[left] = to[0];
    shown[right] = to[1];
    Some((left, right))
}

/// A gym set's trigger prompt: the right mouse (LT's key, the set) once; the attack icon (RT, the left mouse) is dropped.
fn gym_prompt(icons: &mut [i32], before: i32, after: i32, count: &mut i32) -> Option<usize> {
    const LT_ICON: i32 = 35;
    const RT_ICON: i32 = 37;
    let (from, to) = (usize::try_from(before).ok()?, usize::try_from(after).ok()?);
    let left_mouse = larp_game::prompts::icon_for_key(0x01).and_then(|i| i32::try_from(i).ok());
    // Drawn already in this list (a line of two actions, LT's first): RT's cap is dropped. Else, in a set, it becomes LT's.
    let shown = icons.get(..from)?.contains(&LT_ICON);
    let added = icons.get_mut(from..to)?;
    let at = added.iter().position(|i| *i == RT_ICON || Some(*i) == left_mouse)?;
    if shown || added.contains(&LT_ICON) {
        added.copy_within(at + 1.., at);
        *count = after - 1;
        return usize::try_from(after - 1).ok();
    }
    if crate::native_input::gym_active() {
        added[at] = LT_ICON;
    }
    None
}

fn normalize_key_icons(icons: &mut [i32], count: i32) {
    let Ok(count) = usize::try_from(count) else { return };
    let keys = crate::native_input::PROMPT_KEYS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    let Some(shown) = icons.get_mut(..count) else { return };
    for icon in shown {
        let Ok(number) = u32::try_from(*icon) else { continue };
        if let Some(key_icon) = larp_game::prompts::icon_for_button(number, &keys)
            && let Ok(key_icon) = i32::try_from(key_icon)
        {
            *icon = key_icon;
        }
    }
}

/// A button rebound since the start: its picture shows the old key, so the
/// icons just added are swapped for the new key's.
fn moved_buttons(icons: &mut [i32], before: i32, after: i32) {
    let (Ok(from), Ok(to)) = (usize::try_from(before), usize::try_from(after)) else {
        return;
    };
    let Some(added) = icons.get_mut(from..to) else {
        return;
    };
    let keys = crate::native_input::camera_menu_tab_keys().unwrap_or_else(|| {
        crate::native_input::PROMPT_KEYS
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    });
    for icon in added {
        if let Some(now) = u32::try_from(*icon)
            .ok()
            .and_then(|n| larp_game::prompts::moved_icon(n, &keys))
        {
            *icon = now as i32;
        }
    }
}

/// Whether the source set at `set` has `source` as a first or second source.
fn holds(set: usize, source: u32) -> bool {
    // SAFETY: the set the title's walk has just read.
    unsafe {
        let count = ((set + 4) as *const u32).read_unaligned() as usize;
        let entries = ((set + 8) as *const usize).read_unaligned();
        count <= MOST_ENTRIES
            && entries != 0
            && (0..count).any(|n| {
                let at = (entries + n * 12) as *const u32;
                at.read_unaligned() == source || at.add(1).read_unaligned() == source
            })
    }
}

/// The icons a walk added, when the counts are ones the list can hold.
fn added(icons: &[i32], before: i32, after: i32) -> Option<&[i32]> {
    icons.get(usize::try_from(before).ok()?..usize::try_from(after).ok()?)
}

/// Makes what a walk added the one `icon`, and returns the new count; `None`
/// when it added nothing.
fn swap(icons: &mut [i32], before: i32, after: i32, icon: i32) -> Option<i32> {
    if added(icons, before, after)?.is_empty() {
        return None;
    }
    *icons.get_mut(usize::try_from(before).ok()?)? = icon;
    Some(before + 1)
}

/// Where a walk added nothing: `icon`, and the new count; `None` when it added one, or the list is full or has it.
fn put(icons: &mut [i32], before: i32, after: i32, icon: i32) -> Option<i32> {
    let at = usize::try_from(before).ok().filter(|_| before == after)?;
    if icons.get(..at)?.contains(&icon) {
        return None;
    }
    *icons.get_mut(at)? = icon;
    Some(before + 1)
}

/// When `key` is one way of the wheel and the picture before what a walk added is the other way's, that picture becomes
/// the wheel both ways, for the two; returns the new count.
fn one_wheel(icons: &mut [i32], before: i32, after: i32, key: u8) -> Option<i32> {
    let other = match key {
        0x0a => 0x0b,
        0x0b => 0x0a,
        _ => return None,
    };
    let other = i32::try_from(larp_game::prompts::icon_for_key(other)?).ok()?;
    let both = i32::try_from(larp_game::prompts::VERTICAL_SCROLL_ICON).ok()?;
    joined(icons, before, after, other, both)
}

/// The picture before what a walk added, when it is `other`, becomes `both` and what was added goes; the new count.
fn joined(icons: &mut [i32], before: i32, after: i32, other: i32, both: i32) -> Option<i32> {
    if added(icons, before, after)?.is_empty() {
        return None;
    }
    let last = icons.get_mut(usize::try_from(before).ok()?.checked_sub(1)?)?;
    (*last == other).then(|| {
        *last = both;
        before
    })
}

#[cfg(test)]
mod tests {
    use super::{both_triggers, collapse_trigger_icons, holds, joined, mapping_sets, one_wheel, put, shows_own_key, swap};

    #[test]
    fn a_prompt_with_no_picture_gets_its_keys() {
        let mut icons = [7, 0, 0, 0, 0, 0];
        assert_eq!((put(&mut icons, 1, 1, 42), icons[..2].to_vec()), (Some(2), vec![7, 42]));
        assert_eq!(put(&mut icons, 2, 2, 42), None, "there already");
        assert_eq!(put(&mut icons, 1, 2, 9), None, "the title drew one");
        assert_eq!(put(&mut icons, 6, 6, 9), None, "no room");
    }

    #[test]
    fn the_sets_of_a_lines_mappings_are_read_from_its_list() {
        let (mut first, mut second) = ([0usize; 3], [0usize; 3]);
        (first[2], second[2]) = (0x1000, 0x2000);
        let references = [1, first.as_ptr() as usize, 1, second.as_ptr() as usize, 0, 0];
        let list = |count: usize| [count << 32 | 8, references.as_ptr() as usize];
        // SAFETY: lists of that shape, alive here.
        unsafe {
            assert_eq!(mapping_sets(list(2).as_ptr() as usize), [0x1000, 0x2000]);
            assert_eq!(mapping_sets(list(3).as_ptr() as usize), [0x1000, 0x2000, 0]);
            assert!(mapping_sets(list(9).as_ptr() as usize).is_empty());
        }
    }

    #[test]
    fn both_triggers_on_one_line_are_the_wheel_and_one_alone_stays() {
        let mut icons = [35, 37, 0, 0, 0, 0];
        assert_eq!(
            both_triggers(&mut icons, 2, [None, None], [90, 91]),
            Some((0, 1))
        );
        assert_eq!(&icons[..2], &[90, 91]);
        let mut icons = [30, 35, 0, 0, 0, 0];
        assert_eq!(both_triggers(&mut icons, 2, [None, None], [90, 91]), None);
        assert_eq!(&icons[..2], &[30, 35]);
    }

    #[test]
    fn the_wheels_two_ways_on_one_line_are_one_picture() {
        let mut icons = [90, 4, 0, 0, 0, 0];
        assert_eq!(joined(&mut icons, 1, 2, 90, 92), Some(1));
        assert_eq!(icons[0], 92);
        // The first of the two, another key before it, and a walk that added nothing.
        assert_eq!(joined(&mut [4, 0, 0, 0, 0, 0], 0, 1, 90, 92), None);
        assert_eq!(joined(&mut [91, 4, 0, 0, 0, 0], 1, 2, 90, 92), None);
        assert_eq!(joined(&mut [90, 0, 0, 0, 0, 0], 1, 1, 90, 92), None);
        assert_eq!(one_wheel(&mut [90, 4, 0, 0, 0, 0], 1, 2, b'E'), None);
    }

    #[test]
    fn vertical_wheel_zoom_uses_one_icon() {
        let mut icons = [90, 91, 30, 0, 0, 0];
        assert_eq!(collapse_trigger_icons(&mut icons, 3, 0, 1, 92), Some(2));
        assert_eq!(&icons[..2], &[92, 30]);

        let mut icons = [90, 30, 0, 0, 0, 0];
        assert_eq!(collapse_trigger_icons(&mut icons, 2, 0, 2, 92), None);
        assert_eq!(&icons[..2], &[90, 30]);
    }

    #[test]
    fn menu_prompts_keep_the_buttons_key_unless_it_was_taken_away() {
        assert!(shows_own_key("INPUT_DIVE", false));
        assert!(shows_own_key("INPUT_DIVE", true));
        // "INPUT_FRONTEND_ACCEPT = Mouse1, Enter": the button's keys stay, so its cap does.
        assert!(!shows_own_key("INPUT_FRONTEND_ACCEPT", false));
        assert!(!shows_own_key("INPUT_CURSOR_CANCEL", false));
        // "INPUT_FRONTEND_LB = none, Q": the tab key is the action's own.
        assert!(shows_own_key("INPUT_FRONTEND_LB", true));
    }

    #[test]
    fn only_what_the_walk_added_becomes_the_keys_icon() {
        let mut icons = [30, 36, 37, 0, 0, 0];
        assert_eq!(swap(&mut icons, 1, 3, 31), Some(2));
        assert_eq!(&icons[..2], &[30, 31]);
    }

    #[test]
    fn a_walk_that_added_nothing_or_overran_is_left_alone() {
        let mut icons = [36, 0, 0, 0, 0, 0];
        assert_eq!(swap(&mut icons, 1, 1, 31), None);
        assert_eq!(swap(&mut icons, 0, 7, 31), None);
        assert_eq!(swap(&mut icons, -1, 1, 31), None);
        assert_eq!(icons, [36, 0, 0, 0, 0, 0]);
    }

    #[test]
    fn a_set_is_known_by_the_source_it_holds() {
        let entries: [u32; 6] = [0x300b, 0xf000, 0, 0x3006, 0x2200, 0];
        let set: [usize; 2] = [2 << 32 | 2, entries.as_ptr() as usize];
        let at = set.as_ptr() as usize;
        assert!(holds(at, 0x300b));
        assert!(holds(at, 0x2200));
        assert!(!holds(at, 0x1020));
    }
}
