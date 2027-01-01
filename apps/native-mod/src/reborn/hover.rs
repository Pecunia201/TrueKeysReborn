//! Picks what the pointer is over on the phone, in the game's own focus lists: no key presses, so
//! no waiting between them. The structures, the game's functions and the checks before calling them
//! are from truekeys' menu hover (crates/controls/src/menu.rs, GPL-3.0, github.com/FiveNine/truekeys),
//! which does the same in the pause menu. All of it runs on the UI's own thread, just before the
//! menus' input job.

use super::pointer::{Choice, Item, Pointer, RowStep, Rows};
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU8, AtomicU64, AtomicUsize, Ordering};
use std::sync::Mutex;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn ReadProcessMemory(process: isize, at: usize, out: *mut u8, len: usize, done: *mut usize) -> i32;
    fn VirtualProtect(at: *mut c_void, size: usize, protect: u32, old: *mut u32) -> i32;
}

const UI_VTABLE_SLOT: usize = 0x0619_E1A0;
const UI_VTABLE: usize = 0x0619_E180;
const GET_BOUNDS: usize = 0x0108_ABF0;
const IS_FOCUSABLE: [usize; 2] = [0x0232_F250, 0x02A2_95F0]; // controller, manager
const DYN_LIST: usize = 0x008E_84E0;
const LIST_ITEM_ID: usize = 0x02A2_BC50;
/// A container's "item of this id" (slot +0x300 of its vtable). For one that isn't a dyn list the ids
/// are the places among its children: the phone's app grid and its lists of messages.
const ITEM_OF_ID: usize = 0x02A2_D270;
const ITEM_OF_ID_SLOT: usize = 0x300;
/// The same slot of a scrolling frame that is itself the list's widget (the Reminders app): it asks
/// its one child, so the ids are the places among that child's children.
const FRAME_ITEM_OF_ID: usize = 0x02A3_EB00;
/// Gives the focus to a child of a controller (parent, child): the list that had it goes dark, the
/// parents follow, and the new list takes the item asked of it. The keys and a click go by this.
const SET_CHILD: usize = 0x0232_E720;
/// The child of a controller that has the focus, or 0.
const CURRENT_CHILD: usize = 0x01A3_F180;
/// A controller's parent.
const PARENT: usize = 0x70;
/// A scrolling frame's "bring this into view" (frame, widget at any depth in it, true), and the slot
/// of its vtable by which such a frame is known.
const SCROLL_TO: usize = 0x02A3_EF00;
/// A frame's scrolling part (its offset down at +0x14, 0 = the very top), the setter of that offset
/// (kept within the content), and what the game calls on the frame after a change.
const SCROLL_PART: usize = 0x0585_E630;
const SET_OFFSET: usize = 0x0585_E8F0;
const SCROLLED_TO: usize = 0x02A2_A680;
/// A frame's content, and the widget in it at a path of ids (content, ids, how many).
const CONTENT: usize = 0x058C_8980;
const AT_PATH: usize = 0x011C_F2C0;
/// The slot by which a list's content is told which way it scrolls (content, x and y): a long list has
/// fewer rows made than it is long, and moves those now out of sight to the other end.
const REFILL_SLOT: usize = 0x288;
const SCROLL_SLOT: usize = 0x2B8;
const SCROLL_ENTRY: usize = 0x02A3_E8F0;
const PROCESS_FOCUS: [usize; 2] = [0x0232_E580, 0x02A2_8670];
const SET_TARGET: [usize; 2] = [0x0232_F300, 0x02A2_8820];
const ROW_HIGHLIGHT: usize = 0x061A_0F90;
const ICON_HIGHLIGHT: usize = 0x061A_7660;
/// A tab in the bar over a shop's or the wardrobe's list, and where it says that it is the one on.
const TAB: usize = 0x0631_4590;
const TAB_ON: usize = 0x1D8;
pub const PROLOGUES: [(usize, [u8; 8]); 19] = [
    (CONTENT, [0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x30, 0x8B]),
    (AT_PATH, [0xE9, 0x0B, 0x00, 0x00, 0x00, 0xCC, 0xCC, 0xCC]),
    (SCROLL_PART, [0x56, 0x48, 0x83, 0xEC, 0x20, 0x48, 0x89, 0xCE]),
    (SET_OFFSET, [0x56, 0x48, 0x83, 0xEC, 0x50, 0xC5, 0x78, 0x29]),
    (SCROLLED_TO, [0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x53, 0x48]),
    (FRAME_ITEM_OF_ID, [0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x83, 0xEC]),
    (SET_CHILD, [0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54]),
    (CURRENT_CHILD, [0x56, 0x57, 0x48, 0x83, 0xEC, 0x28, 0x48, 0x89]),
    (SCROLL_TO, [0x41, 0x56, 0x56, 0x57, 0x53, 0x48, 0x81, 0xEC]),
    (ITEM_OF_ID, [0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54]),
    (GET_BOUNDS, [0x56, 0x57, 0x53, 0x48, 0x83, 0xEC, 0x40, 0x48]),
    (IS_FOCUSABLE[0], [0x56, 0x57, 0x48, 0x83, 0xEC, 0x28, 0x48, 0x8D]),
    (IS_FOCUSABLE[1], [0x56, 0x57, 0x48, 0x83, 0xEC, 0x28, 0x48, 0x8D]),
    (DYN_LIST, [0x56, 0x57, 0x48, 0x83, 0xEC, 0x28, 0x48, 0x8D]),
    (LIST_ITEM_ID, [0x56, 0x57, 0x48, 0x83, 0xEC, 0x28, 0x89, 0xD6]),
    (PROCESS_FOCUS[0], [0x41, 0x57, 0x41, 0x56, 0x41, 0x54, 0x56, 0x57]),
    (PROCESS_FOCUS[1], [0x41, 0x57, 0x41, 0x56, 0x56, 0x57, 0x55, 0x53]),
    (SET_TARGET[0], [0x41, 0x57, 0x41, 0x56, 0x41, 0x55, 0x41, 0x54]),
    (SET_TARGET[1], [0x41, 0x57, 0x41, 0x56, 0x41, 0x54, 0x56, 0x57]),
];
/// A screen has held still this long before its focus is moved (screens being built).
const STEADY_MS: u64 = 120;

static BASE: AtomicUsize = AtomicUsize::new(0);
static NEXT_MESSAGE: AtomicUsize = AtomicUsize::new(0);
static SYSTEMS: [AtomicUsize; 16] = [const { AtomicUsize::new(0) }; 16];

// --- Reading the game's memory: never faults, 0 for what isn't there --------------------------------

fn read<const N: usize>(at: usize) -> [u8; N] {
    let (mut b, mut done) = ([0u8; N], 0);
    if at < 0x1_0000 || at >> 47 != 0 {
        return b;
    }
    // SAFETY: this process, into a buffer of the length given.
    let ok = unsafe { ReadProcessMemory(-1, at, b.as_mut_ptr(), N, &mut done) } != 0 && done == N;
    if ok { b } else { [0; N] }
}
fn r64(at: usize) -> usize {
    usize::from_le_bytes(read(at))
}
fn r32(at: usize) -> u32 {
    u32::from_le_bytes(read(at))
}
fn r16(at: usize) -> usize {
    usize::from(u16::from_le_bytes(read(at)))
}
fn r8(at: usize) -> u8 {
    read::<1>(at)[0]
}
fn ptr(at: usize) -> bool {
    at >= 0x1_0000 && at >> 47 == 0 && at % 4 == 0
}
/// An object the game's own functions may be called on: its vtable is inside the game's image.
fn obj(base: usize, at: usize) -> bool {
    ptr(at) && (base..base + 0x0C00_0000).contains(&r64(at))
}

// --- Widgets ----------------------------------------------------------------------------------------

fn widget_of(node: usize) -> Option<usize> {
    let holder = r64(node + 0x30);
    let w = if ptr(holder) { r64(holder + 0x10) } else { 0 };
    ptr(w).then_some(w)
}
fn visible(base: usize, w: usize) -> bool {
    obj(base, w) && r32(w + 0x148) & 0x400 == 0 && r8(w + 0x155) == 1
}
fn children(w: usize, most: usize) -> Vec<usize> {
    let (n, at) = (r32(w + 0x16C) as usize, r64(w + 0x170));
    if n == 0 || n > most || !ptr(at) {
        return Vec::new();
    }
    (0..n).map(|i| r64(at + 8 * i)).collect()
}
fn focus_active(node: usize) -> bool {
    let p = r64(node + 0x48);
    ptr(p) && r8(p + 0x20) != 0
}

#[repr(C, align(16))]
struct Rect([f32; 4]);

/// The highlight of the row or app `w`: the first right under it.
fn mark(base: usize, w: usize) -> Option<usize> {
    children(w, 64).into_iter().filter(|&c| ptr(c)).find(|&c| [ROW_HIGHLIGHT, ICON_HIGHLIGHT].contains(&r64(c).wrapping_sub(base)))
}

/// Whether the row or app `w` is the one the game shows as picked: its own highlight is
/// on. None: it has none.
fn lit(base: usize, w: usize) -> Option<bool> {
    mark(base, w).map(|m| visible(base, m))
}

/// The scrolling frames around `w`, the inner one first.
fn frames(base: usize, w: usize) -> Vec<usize> {
    let (mut out, mut p) = (Vec::new(), w);
    for _ in 0..33 {
        let next = r64(p + 0x70);
        if next == p || !obj(base, next) {
            break;
        }
        p = next;
        if r64(r64(p) + SCROLL_SLOT) == base + SCROLL_ENTRY {
            out.push(p);
        }
    }
    out
}

/// x, y, width, height. The game's function calls every parent's vtable: all are checked first.
fn bounds(base: usize, w: usize) -> Option<[f32; 4]> {
    let mut p = w;
    let mut whole = false;
    for _ in 0..33 {
        if !obj(base, p) {
            return None;
        }
        let next = r64(p + 0x70);
        if next == 0 || next == p {
            whole = true;
            break;
        }
        p = next;
    }
    if !whole {
        return None;
    }
    let mut r = Rect([0.0; 4]);
    // SAFETY: the game's bounds function (its start checked) on a widget whose parents were checked.
    unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(usize, *mut Rect)>(base + GET_BOUNDS)(w, &mut r) };
    (r.0.iter().all(|v| v.is_finite()) && r.0[2] > 1e-4 && r.0[3] > 1e-4).then_some(r.0)
}

fn has_highlight(base: usize, w: usize, depth: usize) -> bool {
    children(w, 64).into_iter().filter(|&c| ptr(c)).any(|c| {
        let vt = r64(c);
        vt == base + ROW_HIGHLIGHT || (depth == 0 && vt == base + ICON_HIGHLIGHT) || (depth < 2 && has_highlight(base, c, depth + 1))
    })
}

// --- The focus trees --------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Debug)]
enum Act {
    Widget { root: usize, widget: usize, mgr: bool },
    Row { root: usize, list: usize, widget: usize, id: i32, mgr: bool },
}

struct Found {
    item: Item,
    /// The item's own widget.
    own: usize,
    act: Act,
}

fn item(r: [f32; 4]) -> Item {
    Item { x: r[0] + r[2] / 2.0, y: r[1] + r[3] / 2.0, w: r[2], h: r[3] }
}

/// Children, their count, the list flag: where a controller / a manager has them.
fn layout(mgr: bool) -> (usize, usize, usize) {
    if mgr { (0x58, 0x60, 0x198) } else { (0x60, 0x68, 0x1A8) }
}
/// A list's current item, and the one asked for.
fn list_at(mgr: bool) -> (usize, usize) {
    if mgr { (0x190, 0x178) } else { (0x19C, 0x180) }
}

/// The game's is_focusable calls the vtable of every entry of the list at +0x78: checked first.
fn focusable(base: usize, node: usize, mgr: bool) -> Option<bool> {
    let list = r64(node + 0x78);
    if list != 0 {
        if !ptr(list) {
            return None;
        }
        let (entries, n) = (r64(list), r16(list + 8));
        if n > 64 || (n > 0 && !ptr(entries)) || (0..n).map(|i| r64(entries + 8 * i)).any(|e| e != 0 && !obj(base, e)) {
            return None;
        }
    }
    // SAFETY: the game's function (its start checked) on a node that passed.
    Some(unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(usize) -> u8>(base + IS_FOCUSABLE[usize::from(mgr)])(node) } != 0)
}

/// The rows of the list widget `w`, nested lists included: (id, place).
fn rows(base: usize, w: usize, depth: usize, out: &mut Vec<(i32, Item, usize)>) {
    if depth > 5 || !visible(base, w) {
        return;
    }
    let kids = children(w, 512);
    if kids.is_empty() {
        return;
    }
    // SAFETY: the game's helpers (their starts checked) on a visible widget of the image.
    let is_list = unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(usize) -> usize>(base + DYN_LIST)(w) } != 0;
    for (i, c) in kids.into_iter().enumerate() {
        if !visible(base, c) {
            continue;
        }
        let before = out.len();
        rows(base, c, depth + 1, out);
        if out.len() > before || !is_list || !has_highlight(base, c, 0) {
            continue;
        }
        let Some(r) = bounds(base, c) else { continue };
        // SAFETY: as above.
        let id = unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(usize, i32) -> i32>(base + LIST_ITEM_ID)(w, i as i32) };
        if id != -1 {
            out.push((id, item(r), c));
        }
    }
}

/// The direct rows by index, for lists that can't be asked for ids.
fn plain_rows(base: usize, mut w: usize, out: &mut Vec<(i32, Item, usize)>) {
    for _ in 0..2 {
        match children(w, 512)[..] {
            [only] if visible(base, only) && r32(only + 0x16C) > 1 => w = only,
            _ => break,
        }
    }
    direct_rows(base, w, out);
}

fn direct_rows(base: usize, w: usize, out: &mut Vec<(i32, Item, usize)>) {
    for (i, c) in children(w, 512).into_iter().enumerate() {
        if visible(base, c) && has_highlight(base, c, 0) {
            if let Some(r) = bounds(base, c) {
                out.push((i as i32, item(r), c));
            }
        }
    }
}

fn list_rows(base: usize, root: usize, list: usize, mgr: bool, asked: bool, out: &mut Vec<Found>) {
    let Some(widget) = widget_of(list).filter(|&w| visible(base, w)) else { return };
    let mut found = Vec::new();
    rows(base, widget, 0, &mut found);
    let mut holder = widget;
    if r64(r64(widget) + ITEM_OF_ID_SLOT) == base + FRAME_ITEM_OF_ID {
        holder = children(widget, 8).first().copied().filter(|&c| visible(base, c)).unwrap_or(widget);
    }
    if found.is_empty() && r64(r64(holder) + ITEM_OF_ID_SLOT) == base + ITEM_OF_ID && r32(list + layout(mgr).2) == r32(holder + 0x16C) {
        direct_rows(base, holder, &mut found);
    }
    if found.is_empty() && !asked {
        plain_rows(base, widget, &mut found);
    }
    out.extend(found.into_iter().map(|(id, item, own)| Found { item, own, act: Act::Row { root, list, widget, id, mgr } }));
}

/// `any`: lists the game calls not focusable too.
fn tree(base: usize, root: usize, node: usize, mgr: bool, any: bool, depth: usize, out: &mut Vec<Found>) {
    if depth > 6 || !obj(base, node) || !focus_active(node) {
        return;
    }
    let (kids_at, count_at, flag_at) = layout(mgr);
    let (n, kids) = (r16(node + count_at), r64(node + kids_at));
    if n > 0 && n <= 256 && ptr(kids) {
        for child in (0..n).map(|i| r64(kids + 8 * i)) {
            if !obj(base, child) || !focus_active(child) {
                continue;
            }
            let Some(w) = widget_of(child).filter(|&w| visible(base, w)) else { continue };
            let sub = r16(child + count_at);
            if sub > 0 {
                tree(base, root, child, mgr, any, depth + 1, out);
            }
            let listed = r32(child + flag_at) != 0;
            if focusable(base, child, mgr) != Some(true) && !(any && listed) {
                continue;
            }
            if listed {
                list_rows(base, root, child, mgr, true, out);
            } else if sub == 0 {
                if let Some(r) = bounds(base, w) {
                    out.push(Found { item: item(r), own: w, act: Act::Widget { root, widget: w, mgr } });
                }
            }
        }
    } else if r32(node + flag_at) != 0 {
        match focusable(base, node, mgr) {
            Some(false) if !any => {}
            ask => list_rows(base, root, node, mgr, ask.is_some(), out),
        }
    }
}

/// Why a screen gave nothing, for the log.
fn describe(base: usize, node: usize, mgr: bool, depth: usize, note: &mut dyn FnMut(String)) {
    if depth > 5 || !obj(base, node) {
        return;
    }
    let (kids_at, count_at, flag_at) = layout(mgr);
    let (n, w) = (r16(node + count_at), widget_of(node).unwrap_or(0));
    let kids = children(w, 512);
    let lit = kids.iter().filter(|&&c| visible(base, c) && has_highlight(base, c, 0)).count();
    let slot = r64(r64(w) + ITEM_OF_ID_SLOT).wrapping_sub(base);
    note(format!(
        "  {depth}: active {} asked {:?} flag {} current {} nodes {n}; widget {:x} seen {} items {} lit {lit} slot {slot:x}",
        focus_active(node), focusable(base, node, mgr), r32(node + flag_at), r32(node + list_at(mgr).0) as i32, r64(w).wrapping_sub(base), visible(base, w), kids.len()
    ));
    for i in 0..n.min(16) {
        describe(base, r64(r64(node + kids_at) + 8 * i), mgr, depth + 1, note);
    }
}

/// A UI system's screens: (root node, manager), and what tells this set of screens from another.
fn screens(base: usize, ui: usize) -> (Vec<(usize, bool)>, u64) {
    let (depth, at) = (r32(ui + 0x5C) as usize, r64(ui + 0x60));
    let (mut out, mut sig) = (Vec::new(), depth as u64);
    if depth == 0 || depth > 64 || !ptr(at) {
        return (out, 0);
    }
    for e in (0..depth).rev().map(|k| r64(at + 8 * k)).filter(|&e| ptr(e)) {
        let (n, list) = (r32(e + 0x2C) as usize, r64(e + 0x30));
        if !(1..=64).contains(&n) || !ptr(list) {
            continue;
        }
        for wrapper in (0..n).map(|s| r64(list + 8 * s)).filter(|&w| ptr(w)) {
            let (o, kind) = (r64(wrapper), r8(wrapper + 8));
            sig = sig.rotate_left(9) ^ o as u64;
            if kind <= 1 && obj(base, o) && focus_active(o) && widget_of(o).is_some_and(|w| visible(base, w)) {
                out.push((o, kind == 1));
            }
        }
    }
    (out, sig)
}

#[repr(C)]
struct Target {
    widget: usize,
    rest: [i32; 4],
}

/// Big posts, one under the other. None at all: as it `was` on this screen.
fn are_posts(items: &[Item], was: bool) -> bool {
    if items.is_empty() { was } else { items.iter().all(|i| i.h > 300.0) }
}

/// Messages or reminders: a long list, its rows below each other and all alike. Not a few panels or
/// buttons (the fitness app has two, one of them higher than the screen): those have more inside,
/// which only the phone's own steps get to.
fn long_list(items: &[Item]) -> bool {
    let Some(a) = items.first() else { return false };
    let alike = a.h < a.w && items.iter().all(|i| (i.x - a.x).abs() < a.w * 0.3 && (i.h - a.h).abs() < a.h * 0.1 && (i.w - a.w).abs() < a.w * 0.1);
    // A short one of plain low rows too: contacts, settings.
    alike && (items.len() >= LONG || items.len() > 1 && a.h < a.w * 0.3)
}
const LONG: usize = 8;
/// A row of messages is this high. A higher one takes as much more movement and time.
const ROW: f32 = 117.0;
fn size(row: f32) -> f32 {
    (row / ROW).clamp(1.0, 3.0)
}

/// Places on the home screen, row by row.
const PHOTOS: usize = 8;
const GALLERY: usize = 9;
const NEWS: usize = 10;
const ESTATE: usize = 12;

/// The pace for a screen left to the phone's own steps.
fn pace(app: Option<usize>, items: &[Item]) -> u8 {
    let pictures = !items.is_empty() && items.iter().all(|i| i.h > 300.0);
    // Panels of several sizes (fitness).
    let panels = items.iter().any(|i| i.h > 600.0) && !pictures;
    match app {
        Some(PHOTOS | GALLERY | ESTATE) => CALM,
        Some(NEWS) if pictures || items.is_empty() || items.len() > 3 => CALM,
        None if pictures => CALM,
        None if items.is_empty() => NORMAL,
        _ if panels => NORMAL,
        _ => QUICK,
    }
}

fn app_of(f: &Found) -> Option<usize> {
    match f.act {
        Act::Row { .. } if f.item.w > 200.0 => Some(0),
        Act::Row { id, .. } => usize::try_from(id).ok().map(|i| i + 1),
        Act::Widget { .. } => None,
    }
}

/// The item the phone is on, for a screen left to its own steps.
fn on_now(base: usize, found: &[Found]) -> Option<usize> {
    let current = |f: &Found| matches!(f.act, Act::Row { list, id, mgr, .. } if r32(list + list_at(mgr).0) as i32 == id);
    let focus = |f: &Found| matches!(f.act, Act::Row { root, list, mgr: false, .. } if focused(base, root) == Some(list));
    found.iter().position(|f| current(f) && focus(f)).or_else(|| found.iter().position(current))
}

/// Whether `found[i]` is the top row of its list.
fn first_of_list(found: &[Found], i: usize) -> bool {
    let list = |f: &Found| if let Act::Row { list, .. } = f.act { list } else { 0 };
    !found.iter().any(|f| list(f) == list(&found[i]) && f.item.y < found[i].item.y - 1.0)
}

fn scroll_to(base: usize, frame: usize, w: usize) -> bool {
    // SAFETY: the game's function (its start checked) on a frame known by its vtable and a widget in it.
    unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(usize, usize, u8) -> u8>(base + SCROLL_TO)(frame, w, 1) != 0 }
}

/// Brings `over`, or the first in it with an id, into view: the game goes by a widget's own id, one
/// without is no place to scroll to.
fn show(base: usize, frame: usize, over: usize) -> bool {
    let mut level = vec![over];
    for _ in 0..3 {
        if let Some(&t) = level.iter().find(|&&k| visible(base, k) && r32(k + 0x134) != 0 && bounds(base, k).is_some()) {
            return scroll_to(base, frame, t);
        }
        level = level.iter().flat_map(|&k| children(k, 32)).collect();
    }
    false
}

/// How much of the top of what scrolls is out of sight, and the height that shows. `items`: what can
/// be picked there; a heading that can't is only found by what stands around them.
fn hidden(base: usize, items: &[usize]) -> Option<(usize, f32, f32)> {
    let frame = *frames(base, *items.first()?).first()?;
    let seen = bounds(base, frame)?;
    let mut parts: Vec<usize> = items.to_vec();
    for c in children(frame, 8) {
        parts.push(c);
        parts.extend(children(c, 512));
    }
    let top = parts.into_iter().filter(|&c| visible(base, c)).filter_map(|c| bounds(base, c)).map(|b| b[1]).fold(f32::INFINITY, f32::min);
    top.is_finite().then_some((frame, seen[1] - top, seen[3]))
}

/// A frame's glide to an item: each frame of the game the offset is FROM + (TO - FROM) * eased time, x
/// and y each. Since when it glides (0: it rests), whether it is the other kind (by the stick, by an
/// amount), and the offset it was asked for.
const GLIDE_SINCE: usize = 0x39C;
const GLIDE_OTHER: usize = 0x3A0;
const GLIDE_FROM: usize = 0x38C;
const GLIDE_TO: usize = 0x394;
const GLIDE_END: usize = 0x3B0;

/// The path of ids to the item a frame was last asked to show, the picked one: kept in the frame.
const SHOWN: usize = 0x2A8;
const SHOWN_IDS: usize = 0x2B8;

/// Whether the picked item is all in sight with the page at its very top, `by` = how much is hidden
/// above now. None: not known. The page belongs at the top for each such item, however it was come to:
/// stepping down never leaves the top for one, so stepping up mustn't stop short of it.
fn fits(base: usize, frame: usize, by: f32) -> Option<bool> {
    let (ids, count) = (r64(frame + SHOWN), r64(frame + SHOWN + 8));
    if ids != frame + SHOWN_IDS || !(1..=48).contains(&count) {
        return None;
    }
    // SAFETY: the game's functions (their starts checked) that its own scrolling finds that item by, on
    // a frame known by its vtable and the path in it.
    let item = unsafe {
        let content = std::mem::transmute::<usize, unsafe extern "system" fn(usize) -> usize>(base + CONTENT)(frame);
        if !obj(base, content) {
            return None;
        }
        std::mem::transmute::<usize, unsafe extern "system" fn(usize, usize, usize) -> usize>(base + AT_PATH)(content, ids, count)
    };
    if !visible(base, item) {
        return None;
    }
    let (seen, own) = (bounds(base, frame)?, bounds(base, item)?);
    Some(own[1] + own[3] - seen[1] + by <= seen[3] + 1.0)
}

/// The page is let go to the very top when no more than this much of what shows is hidden above.
const NEAR_TOP: f32 = 0.25;

/// A glide of the game's that ends just short of the top, under a heading, ends at the very top
/// instead: the same glide, a bit longer. `near` = how far from the top that is so. Where it is then taken to have come from, so that the page is
/// where it was: with `left` = 1 - eased time, offset = to + (from - to) * left = 0 + new * left. None:
/// not such a glide, or nearly over.
fn longer(offset: f32, from: f32, to: f32, near: f32) -> Option<f32> {
    if !(to > 1.0 && to <= near && from - to > 1.0) {
        return None;
    }
    let left = (offset - to) / (from - to);
    (left > 0.3 && left < 1.05).then(|| offset / left)
}

/// What `frame` is doing: whether it glides, and where that was led to the top now, from how far off.
fn lead(base: usize, frame: usize, near: f32) -> (bool, Option<f32>) {
    let float = |at: usize| f32::from_bits(r32(frame + at + 4));
    if r32(frame + GLIDE_SINCE) == 0 {
        return (false, None);
    }
    // SAFETY: the game's function (its start checked) on a frame known by its vtable; then three numbers
    // of that frame, on the game's own thread for it.
    unsafe {
        let part = std::mem::transmute::<usize, unsafe extern "system" fn(usize) -> usize>(base + SCROLL_PART)(frame);
        if r8(frame + GLIDE_OTHER) == 0 && ptr(part) {
            let offset = f32::from_bits(r32(part + 0x14));
            if let Some(from) = longer(offset, float(GLIDE_FROM), float(GLIDE_TO), near) {
                ((frame + GLIDE_END + 4) as *mut f32).write_unaligned(0.0);
                ((frame + GLIDE_TO + 4) as *mut f32).write_unaligned(0.0);
                ((frame + GLIDE_FROM + 4) as *mut f32).write_unaligned(from);
                return (true, Some(offset));
            }
        }
    }
    (true, None)
}

/// For where no glide was led to the top: tells from how much is hidden above, look by look, when only
/// a heading is left there. The way the page moves counts, not the key: down from the last item is the
/// first again. And down to the third workout ends as far from the top as up to the first.
#[derive(Default)]
struct Top {
    by: f32,
    looked: u64,
    /// The page last moved towards its top.
    rose: bool,
    /// Scrolled to the top then, and how often without it showing.
    at: u64,
    tries: u32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Then {
    Shows,
    Leave,
    Wait,
    Scroll,
    Other,
}

impl Top {
    /// `fits` = the picked item is known to be in sight at the top too. `went` = the way of the last key,
    /// step or notch, and when.
    fn look(&mut self, by: f32, glides: bool, fits: bool, height: f32, went: (i32, u64), now: u64) -> Then {
        self.looked = now;
        let d = by - std::mem::replace(&mut self.by, by);
        let still = d.abs() <= 1.0 && !glides;
        // The game may still put its own place in after it was scrolled.
        let recent = self.at != 0 && went.1 <= self.at && now.saturating_sub(self.at) < 1000;
        if !recent {
            self.tries = 0;
            if d.abs() > 1.0 {
                self.rose = d < 0.0;
            }
        }
        if by <= 1.0 {
            self.rose &= recent;
            return Then::Shows;
        }
        if by > height * NEAR_TOP && !fits {
            return Then::Leave;
        }
        if !still || recent && now.saturating_sub(self.at) < 150 {
            return Then::Wait;
        }
        if !(recent || fits || self.rose || went.0 < 0 && now.saturating_sub(went.1) >= 100) {
            return Then::Leave;
        }
        self.at = now;
        self.tries += 1;
        match self.tries {
            1..=3 => Then::Scroll,
            4 => Then::Other,
            _ => Then::Leave,
        }
    }
}

/// Shows what scrolls in `frame` from its very top.
fn to_top(base: usize, frame: usize) -> bool {
    // SAFETY: the game's functions (their starts checked), called as its own scrolling does, on a frame
    // known by its vtable; its offset is copied to the frame as there.
    unsafe {
        let part = std::mem::transmute::<usize, unsafe extern "system" fn(usize) -> usize>(base + SCROLL_PART)(frame);
        if !ptr(part) {
            return false;
        }
        // It glides from here; without this from where the last one began.
        ((frame + GLIDE_FROM) as *mut u64).write_unaligned(r64(part + 0x10) as u64);
        std::mem::transmute::<usize, unsafe extern "system" fn(usize, f32) -> u8>(base + SET_OFFSET)(part, 0.0);
        ((frame + GLIDE_END) as *mut u64).write_unaligned(r64(part + 0x10) as u64);
        std::mem::transmute::<usize, unsafe extern "system" fn(usize, u8)>(base + SCROLLED_TO)(frame, 1);
    }
    true
}

/// Brings what stands over the first row `own` of a list (its heading) into view too.
fn heading(base: usize, own: usize) -> bool {
    let Some(&frame) = frames(base, own).first() else { return false };
    let Some(seen) = bounds(base, frame) else { return false };
    let mut w = own;
    for _ in 0..8 {
        let parent = r64(w + 0x70);
        if parent == frame || !obj(base, parent) {
            return false;
        }
        let kids = children(parent, 512);
        let at = kids.iter().position(|&k| k == w).unwrap_or(0);
        for &over in kids[..at].iter().rev().filter(|&&k| visible(base, k)) {
            let Some(r) = bounds(base, over) else { continue };
            if r[3] > seen[3] * 0.4 {
                return false; // another list, no heading
            }
            return show(base, frame, over);
        }
        w = parent;
    }
    false
}

/// The list (or item) under the controller `root` that has the game's focus.
fn focused(base: usize, root: usize) -> Option<usize> {
    let mut node = root;
    for _ in 0..8 {
        if r16(node + layout(false).1) == 0 {
            return Some(node);
        }
        // SAFETY: the game's function (its start checked) on a controller of the tree.
        node = unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(usize) -> usize>(base + CURRENT_CHILD)(node) };
        if !obj(base, node) {
            return None;
        }
    }
    None
}

/// # Safety
/// On the UI's thread, with objects just found. `own`: the item's widget to scroll to, 0: nothing scrolls.
unsafe fn pick(base: usize, act: Act, own: usize) {
    let set = |root: usize, widget: usize, mgr: bool| {
        let f: unsafe extern "system" fn(usize, *const Target, u32) = std::mem::transmute(base + SET_TARGET[usize::from(mgr)]);
        f(root, &Target { widget, rest: [-1; 4] }, if mgr { 2 } else { 3 });
    };
    match act {
        Act::Widget { root, widget, mgr } => set(root, widget, mgr),
        Act::Row { root, list, widget, id, mgr } => {
            // A controller's list without the focus: asked first, then given it, which takes the item.
            let parent = r64(list + PARENT);
            let hand_over = !mgr && list != root && obj(base, parent) && focused(base, root) != Some(list);
            if mgr && list != root {
                set(root, widget, mgr);
            }
            let ask = list + list_at(mgr).1;
            (ask as *mut [i32; 2]).write_unaligned([id, -1]);
            let f: unsafe extern "system" fn(usize, u32, u8) = std::mem::transmute(base + PROCESS_FOCUS[usize::from(mgr)]);
            if hand_over {
                std::mem::transmute::<usize, unsafe extern "system" fn(usize, usize)>(base + SET_CHILD)(parent, list);
            }
            if !hand_over || r32(list + list_at(mgr).0) as i32 != id {
                (ask as *mut [i32; 2]).write_unaligned([id, -1]);
                f(list, if mgr { 2 } else { 3 }, 1);
            }
            for frame in frames(base, own) {
                scroll_to(base, frame, own);
            }
        }
    }
}

/// Messages: mouse movement for one row, and the least time (ms) between two. (The test's own times are made for its.)
pub const LIST_COUNTS: i32 = if cfg!(test) { 45 } else { 60 };
const LIST_GAP: u64 = if cfg!(test) { 65 } else { 90 };
/// The pace of the phone's own steps on this screen.
pub static PACE: AtomicU8 = AtomicU8::new(NORMAL);
pub const NORMAL: u8 = 0;
/// Big pictures.
pub const CALM: u8 = 1;
/// As near to messages as those steps go.
pub const QUICK: u8 = 2;
/// The phone came or went: which app it was is not known any more.
static FORGET: AtomicBool = AtomicBool::new(false);
pub fn other_phone() {
    FORGET.store(true, Ordering::Relaxed);
}
/// The way last gone in what the phone shows: below 0 = up.
static WENT: AtomicI32 = AtomicI32::new(0);
/// And when (ms).
static WENT_AT: AtomicU64 = AtomicU64::new(0);
/// The game glides on to the picked item, and takes a long sweep's steps one by one: the page is
/// looked at each frame, for this long, and whether it rests every REST_MS.
const GLIDE_MS: u64 = 10;
const REST_MS: u64 = 50;
/// When (ms) next; 0: not.
static GLIDE: AtomicU64 = AtomicU64::new(0);
const GLIDES_MS: u64 = 4000;
/// Gone up (below 0) or down: soon after, whether the top of it shows is looked at.
pub fn went(y: i32, now: u64) {
    if y != 0 {
        WENT.store(y.signum(), Ordering::Relaxed);
        WENT_AT.store(now, Ordering::Relaxed);
        // While moving too, not only after.
        let next = GLIDE.load(Ordering::Relaxed);
        if next == 0 || next > now + GLIDE_MS {
            GLIDE.store(now + GLIDE_MS, Ordering::Relaxed);
        }
    }
    LOOK.store(now + 250, Ordering::Relaxed);
}
/// A list is running on: `moved` is wanted each frame, movement or not.
static HELD: AtomicBool = AtomicBool::new(false);
/// A key, a click or the wheel: no more running on.
static STOP: AtomicBool = AtomicBool::new(false);
/// When (ms) to see whether the heading over the first row shows; 0: no need.
static LOOK: AtomicU64 = AtomicU64::new(0);

/// A key, a click or the wheel was used, or the phone came or went.
pub fn other_input(now: u64) {
    STOP.store(true, Ordering::Relaxed);
    LOOK.store(now + 300, Ordering::Relaxed);
}
/// The home screen shows, and the wheel's notches there (up positive): as the mouse, they pick at once.
pub static HOME: AtomicBool = AtomicBool::new(false);
pub static NOTCHES: AtomicI32 = AtomicI32::new(0);
/// A page of an app shows, and nothing of it is for here: the mouse is an unseen pointer there (`larp_hle`'s `phone`).
pub static APP: AtomicBool = AtomicBool::new(false);
pub static POINTER: AtomicBool = AtomicBool::new(false);
/// The select button went down.
pub static SELECTED: AtomicBool = AtomicBool::new(false);
/// When (ms) the app opened last was asked for again; 0: not. It waits this long for the home screen.
pub static FORWARD: AtomicU64 = AtomicU64::new(0);
const FORWARD_MS: u64 = 800;
/// It is picked, and seen to be ([`OPEN`]) after the first of these and until the second.
static OPENING: AtomicBool = AtomicBool::new(false);
const OPENING_MS: [u64; 2] = [20, 600];
/// Asked for already, the home screen need not have settled for long.
const STEADY_ASKED_MS: u64 = 25;
/// Not picked by then, as the game may just have had something else to do: once more.
const AGAIN_MS: u64 = 150;
/// It is the one picked: select it.
pub static OPEN: AtomicBool = AtomicBool::new(false);

/// There is something to do without movement.
pub fn due(now: u64) -> bool {
    let look = LOOK.load(Ordering::Relaxed);
    let glide = GLIDE.load(Ordering::Relaxed);
    let asked = NOTCHES.load(Ordering::Relaxed) != 0 || SELECTED.load(Ordering::Relaxed) || FORWARD.load(Ordering::Relaxed) != 0 || OPENING.load(Ordering::Relaxed);
    asked || HELD.load(Ordering::Relaxed) || look != 0 && now >= look || glide != 0 && now >= glide
}

#[derive(Default)]
struct Hover {
    rows: Rows,
    /// Rows gone one way in a row, and how many of them at that edge of the frame.
    run: (i32, u32, u32),
    /// The list these are about: the first item's, and how many items there are.
    of: (usize, usize),
    /// The app opened from the home screen: its place there, 1 the first (0: the wide button).
    app: Option<usize>,
    /// The home screen shows; the app last opened there; the one being opened again, since when.
    home: bool,
    opened: Option<usize>,
    again: Option<(Act, u64)>,
    /// This screen showed big posts when last looked at.
    posts: bool,
    top: Top,
    /// What was logged about it last, and how many lines so far.
    said: Option<Then>,
    tops: u32,
    pointer: Pointer,
    screen: u64,
    since: u64,
    last: Option<Act>,
    picked_at: u64,
    noted: bool,
    /// Picks in long lists told in the log.
    told: u32,
}
static HOVER: Mutex<Option<Hover>> = Mutex::new(None);

/// What became of a movement.
#[derive(PartialEq, Eq, Debug)]
pub enum Done {
    Used,
    /// For the phone's keys: nothing to pick here, or pushed on from the last item.
    Keys(i32, i32),
}

/// The screens of every UI system, and what tells them from others.
fn all_screens(base: usize) -> (Vec<(usize, bool)>, u64) {
    let (mut all, mut screen) = (Vec::new(), 0u64);
    for slot in &SYSTEMS {
        let ui = slot.load(Ordering::Relaxed);
        if ui == 0 {
            continue;
        }
        if !ptr(ui) || r64(ui) != base + UI_VTABLE {
            slot.store(0, Ordering::Relaxed);
            continue;
        }
        let (roots, sig) = screens(base, ui);
        screen = screen.rotate_left(21) ^ sig;
        all.extend(roots);
    }
    (all, screen)
}

/// The phone is up and the mouse moved. `note` gets a line about each new screen.
pub fn moved(d: (i32, i32), now: u64, counts: i32, note: &mut dyn FnMut(String)) -> Done {
    moved_in(BASE.load(Ordering::Acquire), d, now, counts, note)
}

fn moved_in(base: usize, d: (i32, i32), now: u64, counts: i32, note: &mut dyn FnMut(String)) -> Done {
    let Ok(mut guard) = HOVER.lock() else { return Done::Keys(d.0, d.1) };
    let h = guard.get_or_insert_with(Hover::default);
    let mut found = Vec::new();
    let (all, screen) = all_screens(base);
    for any in [false, true] {
        if found.len() < 2 {
            found.clear();
            for &(o, mgr) in &all {
                tree(base, o, o, mgr, any, 0, &mut found);
            }
        }
    }
    if FORGET.swap(false, Ordering::Relaxed) {
        (h.app, h.home) = (None, false);
    }
    if SELECTED.swap(false, Ordering::Relaxed) && h.home {
        // By the keys it may be on another than the mouse picked; just picked, the game may not say so yet.
        let sure = screen == h.screen && now.saturating_sub(h.picked_at) >= 100;
        let on = if sure { on_now(base, &found).and_then(|c| app_of(&found[c])) } else { None };
        h.opened = on.or(h.app).or(h.opened);
    }
    if screen != h.screen || h.since == 0 {
        (h.home, h.again) = (false, None);
        for on in [&HOME, &APP] {
            on.store(false, Ordering::Relaxed);
        }
        OPENING.store(false, Ordering::Relaxed);
        (h.screen, h.since, h.last) = (screen, now.max(1), None);
        h.pointer.reset();
        h.noted = false;
        h.top = Top::default();
        h.posts = false;
        (h.rows, h.run) = (Rows::default(), (0, 0, 0));
    }
    let of = (found.first().map_or(0, |f| if let Act::Row { list, .. } = f.act { list } else { 0 }), found.len());
    if STOP.swap(false, Ordering::Relaxed) || std::mem::replace(&mut h.of, of) != of {
        h.rows.release();
        h.run = (0, 0, 0);
    }
    HELD.store(h.rows.held(), Ordering::Relaxed);
    let steady = if FORWARD.load(Ordering::Relaxed) != 0 { STEADY_ASKED_MS } else { STEADY_MS };
    if now.saturating_sub(h.since) < steady {
        return Done::Used;
    }
    if !h.noted {
        h.noted = true;
        let first: Vec<String> = found.iter().take(4).map(|f| format!("{:.0},{:.0} {:.0}x{:.0}", f.item.x, f.item.y, f.item.w, f.item.h)).collect();
        let lists = found.iter().filter(|f| matches!(f.act, Act::Row { .. })).count();
        note(format!("phone screen (last app {:?}): {} items ({lists} in lists) {}", h.app, found.len(), first.join(" | ")));
        if found.len() < 2 {
            for &(o, mgr) in &all {
                describe(base, o, mgr, 0, note);
            }
        }
    }
    // Only the home screen's apps are picked at once. A long list (messages, reminders) goes a row at
    // a time; all the rest by the phone's own steps, as without this add-on.
    let all: Vec<Item> = found.iter().map(|f| f.item).collect();
    let column = !matches!(h.app, Some(PHOTOS | GALLERY | ESTATE)) && found.iter().all(|f| matches!(f.act, Act::Row { .. })) && long_list(&all);
    let apps = found.len() >= LONG && !column && found.iter().any(|f| mark(base, f.own).is_some_and(|m| r64(m) == base + ICON_HIGHLIGHT));
    h.home = apps;
    HOME.store(apps, Ordering::Relaxed);
    // Big posts, one under the other, go one by one by the phone's own steps.
    // While the feed puts others in their place there may be none for a moment: still posts, and no page for the
    // unseen pointer, which scrolls on by itself at the top and bottom.
    let posts = are_posts(&all, h.posts);
    h.posts = posts;
    if APP.swap(!apps && !posts, Ordering::Relaxed) == (apps || posts) && h.told < 60 {
        h.told += 1;
        let sizes: Vec<String> = all.iter().take(8).map(|i| format!("{:.0}x{:.0}", i.w, i.h)).collect();
        note(format!("the mouse is {} here, {} items {}", if apps || posts { "in steps" } else { "an unseen pointer" }, all.len(), sizes.join(" ")));
    }
    // A notch is the movement from one app to the next. Where the home screen has gone since, a step of the phone's own.
    let notches = NOTCHES.swap(0, Ordering::Relaxed);
    if !apps && !posts && POINTER.load(Ordering::Relaxed) {
        LOOK.store(0, Ordering::Relaxed);
        GLIDE.store(0, Ordering::Relaxed);
        h.rows.release();
        HELD.store(false, Ordering::Relaxed);
        return Done::Used;
    }
    let one = if apps { counts } else if column { LIST_COUNTS } else { 100 };
    let d = (d.0, d.1.saturating_sub(notches.saturating_mul(one)));
    if again(base, h, &found, now, note) {
        return Done::Used;
    }
    let look = LOOK.load(Ordering::Relaxed);
    PACE.store(pace(h.app, &all), Ordering::Relaxed);
    let look = look != 0 && now >= look && LOOK.swap(0, Ordering::Relaxed) != 0;
    let glide = GLIDE.load(Ordering::Relaxed);
    let glide = glide != 0 && now >= glide && GLIDE.swap(0, Ordering::Relaxed) != 0;
    if look && apps {
        if let Some(c) = on_now(base, &found) {
            h.app = app_of(&found[c]);
        }
    }
    if glide && !column && !apps && !found.is_empty() {
        let went = (WENT.load(Ordering::Relaxed), WENT_AT.load(Ordering::Relaxed));
        let items: Vec<usize> = found.iter().map(|f| f.own).collect();
        if let Some((frame, by, height)) = hidden(base, &items) {
            let fits = fits(base, frame, by);
            let near = match fits {
                Some(true) => f32::INFINITY,
                Some(false) => height * NEAR_TOP,
                None => height * 0.5,
            };
            let (glides, led) = lead(base, frame, near);
            if let Some(from) = led.filter(|_| h.tops < 80) {
                h.tops += 1;
                note(format!("top (last app {:?}): the glide led there from {from:.0} on, fits {fits:?}", h.app));
            }
            let then = (now.saturating_sub(h.top.looked) >= REST_MS).then(|| h.top.look(by, glides, fits == Some(true), height, went, now));
            let done = match then {
                Some(Then::Scroll) => to_top(base, frame),
                Some(Then::Other) => show(base, frame, items[0]),
                _ => true,
            };
            if now.saturating_sub(went.1) < GLIDES_MS {
                GLIDE.store(now + GLIDE_MS, Ordering::Relaxed);
            }
            if let Some(then) = then.filter(|&t| h.tops < 80 && h.said.replace(t) != Some(t)) {
                h.tops += 1;
                note(format!("top (last app {:?}): {by:.0} of {height:.0} hidden, glides {glides}, fits {fits:?}, went {}, rose {}: {then:?}{}", h.app, went.0, h.top.rose, if done { "" } else { " failed" }));
            }
        }
    }
    if d == (0, 0) && !column {
        h.rows.release();
        HELD.store(false, Ordering::Relaxed);
        return Done::Used;
    }
    if found.len() < 2 || !(apps || column) {
        return Done::Keys(d.0, d.1);
    }
    let is_current = |f: &Found| match f.act {
        Act::Row { list, id, mgr, .. } => r32(list + list_at(mgr).0) as i32 == id,
        Act::Widget { .. } => Some(f.act) == h.last,
    };
    // The list used last first: a screen can have several, each with a current item.
    let list_of = |a: &Act| if let Act::Row { list, .. } = a { *list } else { 0 };
    // Just picked: the game may take a frame to say so.
    let just = h.last.filter(|_| now.saturating_sub(h.picked_at) < 100);
    // The item with the game's focus, which the keys move and a click opens.
    let mut leaf = (0, None);
    let led = found.iter().position(|f| match f.act {
        Act::Row { root, list, mgr: false, .. } => {
            if leaf.0 != root {
                leaf = (root, focused(base, root));
            }
            leaf.1 == Some(list) && is_current(f)
        }
        _ => false,
    });
    // Else what the game shows as picked, if it is certain.
    let mut on = found.iter().enumerate().filter(|(_, f)| lit(base, f.own) == Some(true)).map(|(i, _)| i);
    let shown = led.or_else(|| on.next().filter(|_| on.next().is_none()));
    let age = now.saturating_sub(h.picked_at);
    if let (Some(s), Some(wanted)) = (shown, found.iter().position(|f| h.last == Some(f.act))) {
        if apps && s != wanted && (100..400).contains(&age) {
            // The game did not take it: one step by key that way.
            h.last = None;
            h.pointer.reset();
            if h.told < 60 {
                h.told += 1;
                note(format!("pick {wanted} not taken, still {s}: by key"));
            }
            let (a, b) = (found[s].item, found[wanted].item);
            let way = |d: f32, size: f32| if d.abs() > size * 0.55 { d.signum() as i32 * 100 } else { 0 };
            return Done::Keys(way(b.x - a.x, a.w), way(b.y - a.y, a.h));
        }
    }
    let current = found
        .iter()
        .position(|f| just == Some(f.act))
        .or(shown)
        .or_else(|| found.iter().position(|f| h.last.is_some_and(|l| list_of(&l) == list_of(&f.act)) && is_current(f)))
        .or_else(|| found.iter().position(is_current));
    if apps {
        h.app = current.and_then(|c| app_of(&found[c])).or(h.app);
    }
    let items: Vec<Item> = found.iter().map(|f| f.item).collect();
    let choice = if apps {
        if notches != 0 {
            h.pointer.level();
        }
        match h.pointer.step(&items, current, d, now, counts) {
            // At the edge the mouse only stops, as on the desktop; the wheel goes round.
            Choice::Beyond(..) if notches == 0 => Choice::Keep,
            choice => choice,
        }
    } else {
        let Some(c) = current else {
            h.rows.release();
            HELD.store(false, Ordering::Relaxed);
            return Done::Keys(d.0, d.1);
        };
        if look && first_of_list(&found, c) {
            let done = heading(base, found[c].own);
            if h.told < 60 {
                h.told += 1;
                note(format!("first row {c}: heading {}", if done { "brought into view" } else { "none to scroll to" }));
            }
        }
        let resting = d == (0, 0);
        // News: its high rows slower. The rest as messages.
        let size = if matches!(h.app, None | Some(NEWS)) { size(items[c].h) } else { 1.0 };
        let gap = (LIST_GAP as f32 * size) as u64;
        let counts = (LIST_COUNTS as f32 * size) as i32;
        let step = if resting {
            h.rows.rest(now, gap)
        } else {
            h.rows.step(d, now, counts, gap)
        };
        let choice = match step {
            RowStep::No => Choice::Keep,
            RowStep::Side(x) => Choice::Beyond(x * 100, 0),
            RowStep::Row(way) => {
                let from = items[c].y;
                let next = (0..items.len()).filter(|&i| (items[i].y - from) * way as f32 > 1.0).min_by(|&a, &b| (items[a].y - from).abs().total_cmp(&(items[b].y - from).abs()));
                let fresh = std::mem::replace(&mut h.rows.fresh, false);
                match next {
                    Some(i) => {
                        // Two rows running at the edge of what shows: the mouse is held there.
                        let view = frames(base, found[i].own).first().and_then(|&f| bounds(base, f));
                        let at_edge = view.is_some_and(|[_, y, _, high]| {
                            let it = &items[i];
                            if way > 0 { it.y + it.h / 2.0 > y + high - it.h * 0.25 } else { it.y - it.h / 2.0 < y + it.h * 0.25 }
                        });
                        let (was, run, edge) = h.run;
                        h.run = if was == way { (way, run + 1, if at_edge { edge + 1 } else { 0 }) } else { (way, 1, u32::from(at_edge)) };
                        // A frame whose own size says nothing: by the rows gone.
                        let vague = items.len() > 10 && view.is_none_or(|[_, y, _, high]| items.iter().all(|it| it.y > y && it.y < y + high));
                        if !h.rows.held() && (h.run.2 >= 2 || vague && h.run.1 >= 8) {
                            h.rows.hold(way);
                            if h.told < 60 {
                                h.told += 1;
                                note(format!("runs on from row {i} at y {:.0}, frame {view:?}", items[i].y));
                            }
                        }
                        if first_of_list(&found, i) {
                            LOOK.store(now + 150, Ordering::Relaxed);
                        }
                        Choice::Pick(i)
                    }
                    None => {
                        h.rows.release();
                        // Past the end: the phone's own step, for a movement that began there.
                        if fresh && !resting { Choice::Beyond(0, way * 100) } else { Choice::Keep }
                    }
                }
            }
        };
        HELD.store(h.rows.held(), Ordering::Relaxed);
        choice
    };
    match choice {
        Choice::Keep => Done::Used,
        Choice::Beyond(x, y) if matches!(current.map(|c| found[c].act), Some(Act::Row { .. })) => Done::Keys(x, y),
        Choice::Beyond(..) => Done::Used,
        Choice::Pick(i) => {
            (h.last, h.picked_at) = (Some(found[i].act), now);
            if apps {
                h.app = app_of(&found[i]);
            }
            if h.told < 40 {
                h.told += 1;
                note(format!("pick {i} at y {:.0}, from {:?} at y {:.0}", items[i].y, current, current.map_or(0.0, |c| items[c].y)));
            }
            // SAFETY: on the UI's thread (frame), objects found this moment.
            unsafe { pick(base, found[i].act, found[i].own) };
            if !apps && first_of_list(&found, i) {
                heading(base, found[i].own);
            }
            Done::Used
        }
    }
}

/// The forward button: picks the app opened last on the home screen, and has it selected once it is the one
/// picked. Whether it is at that: the mouse then moves nothing.
fn again(base: usize, h: &mut Hover, found: &[Found], now: u64, note: &mut dyn FnMut(String)) -> bool {
    if let Some((act, at)) = h.again {
        let age = now.saturating_sub(at);
        let there = h.home && on_now(base, found).is_some_and(|c| found[c].act == act);
        if h.home && age < OPENING_MS[0] || h.home && !there && age < OPENING_MS[1] {
            if !there
                && now.saturating_sub(h.picked_at) >= AGAIN_MS
                && let Some(f) = found.iter().find(|f| f.act == act)
            {
                h.picked_at = now;
                // SAFETY: on the UI's thread (frame), objects found this moment.
                unsafe { pick(base, f.act, f.own) };
            }
            return true;
        }
        h.again = None;
        OPENING.store(false, Ordering::Relaxed);
        let open = there && age < OPENING_MS[1];
        OPEN.store(open, Ordering::Relaxed);
        note(format!("forward: {}", if open { "opens it" } else { "it was not picked" }));
        return open;
    }
    let asked = FORWARD.load(Ordering::Relaxed);
    if asked == 0 || !h.home && now.saturating_sub(asked) < FORWARD_MS {
        return false;
    }
    FORWARD.store(0, Ordering::Relaxed);
    let i = h.opened.filter(|_| h.home).and_then(|app| found.iter().position(|f| app_of(f) == Some(app)));
    note(format!("forward: home {}, last opened {:?}, item {i:?}", h.home, h.opened));
    let Some(i) = i else { return false };
    h.pointer.reset();
    h.app = h.opened;
    if on_now(base, found) == Some(i) {
        // As it was left: nothing to wait for.
        OPEN.store(true, Ordering::Relaxed);
        return true;
    }
    // SAFETY: on the UI's thread (frame), objects found this moment.
    unsafe { pick(base, found[i].act, found[i].own) };
    (h.last, h.picked_at) = (Some(found[i].act), now);
    h.again = Some((found[i].act, now));
    OPENING.store(true, Ordering::Relaxed);
    true
}

// --- Shops and the wardrobe: a pointer that shows ---------------------------------------------------

/// How many things can be picked on the screen, tabs too.
pub static PANEL_ITEMS: AtomicUsize = AtomicUsize::new(0);
/// The left button went down: the next look takes what is under the pointer, nothing beside it.
pub static PANEL_CLICK: AtomicBool = AtomicBool::new(false);
/// Its answer: the item under it has the focus, accept it.
pub static PANEL_TAKE: AtomicBool = AtomicBool::new(false);
/// The wheel's turns (120 a notch, more than 0 = up), how far one goes (percent of a row), and what is
/// left of them for the arrow keys: a list that does not scroll in a frame known here.
pub static PANEL_TURN: AtomicI32 = AtomicI32::new(0);
pub static PANEL_WHEEL: AtomicI32 = AtomicI32::new(100);
pub static PANEL_STEP: AtomicI32 = AtomicI32::new(0);
/// After the wheel or a key the pointer picks nothing for this long.
const PANEL_REST_MS: u64 = 120;
/// Looked at this often without movement: lists change under the pointer.
const PANEL_MS: u64 = 80;

#[derive(Default)]
struct PanelHover {
    screen: u64,
    since: u64,
    at: (f32, f32),
    looked: u64,
    last: Option<Act>,
    kept: Option<Kept>,
    rest: u64,
    /// Scrolled by the wheel: once it rests, what is then under the pointer is picked.
    after: bool,
    /// The bar of tabs, when it was looked for and how often in vain.
    bar: (usize, u64),
    vain: u32,
    flags: Vec<u32>,
    /// The list and how long it is.
    list: (usize, u32),
    told: u32,
}
static PANEL: Mutex<Option<PanelHover>> = Mutex::new(None);

/// The tabs in `bar`; none if it is no bar of tabs.
fn tabs_in(base: usize, bar: usize) -> Vec<usize> {
    let all = if obj(base, bar) { children(bar, 32) } else { Vec::new() };
    if all.len() > 1 && all.iter().all(|&w| ptr(w) && r64(w) == base + TAB) { all } else { Vec::new() }
}

/// The bar of tabs somewhere under `top`, in the order of the screen; not looked for in `rows`, which
/// are most of it. Or how many widgets there were.
fn find_bar(base: usize, top: usize, rows: &[usize]) -> Result<usize, usize> {
    let mut open = vec![top];
    let mut seen = 0;
    while let Some(w) = open.pop() {
        if !tabs_in(base, w).is_empty() {
            return Ok(w);
        }
        seen += 1;
        if seen > 3000 {
            break;
        }
        open.extend(children(w, 64).into_iter().rev().filter(|&c| obj(base, c) && !rows.contains(&c)));
    }
    Err(seen)
}

/// The list while the mouse has it: it stays where it is, whatever is picked in it (the game would keep
/// the picked one some rows off the edge, and the row under the pointer would be another one), and only
/// the wheel moves it.
struct Kept {
    frame: usize,
    at: f32,
    to: f32,
    when: u64,
    /// The way it last moved (less than 0 = up), since when it rests, and when its rows were last seen to.
    way: f32,
    rests: u64,
    filled: u64,
}

/// The rows are seen to this often, as the game does that a picture later, and this long after the end.
const REFILL_MS: u64 = 30;
const REFILL_FOR_MS: u64 = 400;

/// Has the game bring the rows of a long list to where it is now scrolled to, as its own scrolling does.
fn refill(base: usize, frame: usize, way: f32) {
    // SAFETY: the game's function (its start checked) on a frame known by its vtable; then what the game
    // calls on the content it gives, by that one's own vtable, if that leads into the image.
    unsafe {
        let content = std::mem::transmute::<usize, unsafe extern "system" fn(usize) -> usize>(base + CONTENT)(frame);
        if !obj(base, content) {
            return;
        }
        let f = r64(r64(content) + REFILL_SLOT);
        if (base..base + 0x0C00_0000).contains(&f) {
            std::mem::transmute::<usize, unsafe extern "system" fn(usize, *const [f32; 2])>(f)(content, &[0.0, way]);
        }
    }
}

impl Kept {
    fn new(base: usize, frame: usize, now: u64) -> Option<Self> {
        let at = offset(base, frame)?.1;
        Some(Self { frame, at, to: at, when: now, way: 0.0, rests: now, filled: 0 })
    }
    /// One picture further. False: the list is gone.
    fn step(&mut self, base: usize, now: u64) -> bool {
        if !visible(base, self.frame) || r64(r64(self.frame) + SCROLL_SLOT) != base + SCROLL_ENTRY {
            return false;
        }
        let dt = now.saturating_sub(std::mem::replace(&mut self.when, now)).min(100) as f32;
        if self.at != self.to {
            (self.way, self.rests) = (self.to - self.at, now);
        }
        if self.way != 0.0 && now.saturating_sub(self.filled) >= REFILL_MS {
            self.filled = now;
            refill(base, self.frame, self.way);
            if now.saturating_sub(self.rests) > REFILL_FOR_MS {
                self.way = 0.0;
            }
        }
        self.at = if (self.to - self.at).abs() < 1.0 { self.to } else { self.at + (self.to - self.at) * (1.0 - (-dt / 65.0).exp()) };
        let Some((part, is)) = offset(base, self.frame) else { return false };
        if (is - self.at).abs() < 0.05 && r32(self.frame + GLIDE_SINCE) == 0 {
            return true;
        }
        // SAFETY: as in to_top, without the game's glide.
        unsafe {
            ((self.frame + GLIDE_SINCE) as *mut u32).write_unaligned(0);
            std::mem::transmute::<usize, unsafe extern "system" fn(usize, f32) -> u8>(base + SET_OFFSET)(part, self.at);
            ((self.frame + GLIDE_END) as *mut u64).write_unaligned(r64(part + 0x10) as u64);
            std::mem::transmute::<usize, unsafe extern "system" fn(usize, u8)>(base + SCROLLED_TO)(self.frame, 0);
        }
        // Kept within the content: that was the end.
        let got = f32::from_bits(r32(part + 0x14));
        if (got - self.at).abs() > 0.5 {
            (self.at, self.to) = (got, got);
        }
        true
    }
}

/// What scrolls in `frame`, and how far down it is.
fn offset(base: usize, frame: usize) -> Option<(usize, f32)> {
    // SAFETY: the game's function (its start checked) on a frame known by its vtable.
    let part = unsafe { std::mem::transmute::<usize, unsafe extern "system" fn(usize) -> usize>(base + SCROLL_PART)(frame) };
    ptr(part).then(|| (part, f32::from_bits(r32(part + 0x14))))
}

/// Before and after the game's own work of a picture: the list stays with the mouse.
fn keep_in(base: usize, now: u64) {
    let Ok(mut guard) = PANEL.lock() else { return };
    let Some(h) = guard.as_mut() else { return };
    if h.kept.as_mut().is_some_and(|k| !k.step(base, now)) {
        h.kept = None;
    }
}

/// Shops and the wardrobe are up, the pointer at `at` (0..1 of the picture): what is under it gets the
/// focus, once the pointer moves.
fn panel_in(base: usize, at: (f32, f32), now: u64, note: &mut dyn FnMut(String)) {
    let Ok(mut guard) = PANEL.lock() else { return };
    let h = guard.get_or_insert_with(PanelHover::default);
    let moved = h.at != at;
    let click = PANEL_CLICK.load(Ordering::Relaxed);
    if !moved && !click && PANEL_TURN.load(Ordering::Relaxed) == 0 && now.saturating_sub(h.looked) < PANEL_MS {
        return;
    }
    h.looked = now;
    let (roots, screen) = all_screens(base);
    if screen != h.screen || h.since == 0 {
        // Where the pointer rests as a screen opens picks nothing.
        (h.screen, h.since, h.last, h.at, h.kept, h.bar) = (screen, now.max(1), None, at, None, (0, 0));
        (h.after, h.vain) = (false, 0);
        h.flags.clear();
    }
    PANEL_CLICK.store(false, Ordering::Relaxed);
    if now.saturating_sub(h.since) < STEADY_MS {
        return;
    }
    let mut all: Vec<(Found, (f32, f32))> = Vec::new();
    let mut tops: Vec<(usize, (f32, f32))> = Vec::new();
    for &(o, mgr) in &roots {
        // The screen this one is on: the pointer in its measure.
        let mut top = widget_of(o).unwrap_or(0);
        for _ in 0..33 {
            let next = r64(top + 0x70);
            if next == 0 || next == top || !obj(base, next) {
                break;
            }
            top = next;
        }
        let Some([x, y, w, high]) = bounds(base, top) else { continue };
        let point = (x + at.0 * w, y + at.1 * high);
        tops.push((top, point));
        let mut found = Vec::new();
        for any in [false, true] {
            if found.is_empty() {
                tree(base, o, o, mgr, any, 0, &mut found);
            }
        }
        all.extend(found.into_iter().map(|f| (f, point)));
    }
    if tabs_in(base, h.bar.0).is_empty() && now.saturating_sub(h.bar.1) >= 500 << h.vain.min(3) {
        let rows: Vec<usize> = all.iter().map(|(f, _)| f.own).collect();
        let looks: Vec<Result<usize, usize>> = tops.iter().map(|&(top, ..)| find_bar(base, top, &rows)).collect();
        h.bar = (looks.iter().find_map(|l| l.ok()).unwrap_or(0), now);
        h.vain = if h.bar.0 == 0 { h.vain + 1 } else { 0 };
        if h.vain == 3 && h.told < 40 {
            h.told += 1;
            note(format!("shop / wardrobe: no tabs among {looks:?} parts"));
        }
    }
    // The pointer in the tabs' measure: that of the screen whose topmost widget is theirs too.
    let mut up = h.bar.0;
    for _ in 0..33 {
        let next = r64(up + 0x70);
        if next == 0 || next == up || !obj(base, next) {
            break;
        }
        up = next;
    }
    let tab_at = tops.iter().find(|(top, ..)| *top == up).map(|t| t.1);
    let tabs = if tab_at.is_some() { tabs_in(base, h.bar.0) } else { Vec::new() };
    let flags: Vec<u32> = tabs.iter().map(|w| r32(w + TAB_ON) & 0xFF).collect();
    if flags != h.flags && h.told < 40 {
        h.told += 1;
        note(format!("shop / wardrobe: tabs {flags:?}"));
    }
    if flags != h.flags {
        h.kept = None; // another list
    }
    h.flags = flags;
    // The wheel moves the list, not the choice: each one passed would be put on.
    let turn = PANEL_TURN.swap(0, Ordering::Relaxed);
    if turn != 0 {
        if let Some((frame, row)) = all.iter().find_map(|(f, _)| Some((*frames(base, f.own).first()?, f.item.h))) {
            let by = -(turn as f32) / 120.0 * row * PANEL_WHEEL.load(Ordering::Relaxed) as f32 / 100.0;
            if h.kept.as_ref().is_none_or(|k| k.frame != frame) {
                h.kept = Kept::new(base, frame, now);
            }
            if let Some(k) = &mut h.kept {
                k.to = (k.to + by).max(0.0);
                (k.way, k.rests) = (by, now); // also at the very end already
            }
            (h.last, h.after, h.rest) = (None, true, now + PANEL_REST_MS);
        } else if !all.is_empty() {
            PANEL_STEP.fetch_add(turn, Ordering::Relaxed);
        }
    }
    let count = all.len() + tabs.len();
    // How many rows are made may change as a long list scrolls: its length tells whether it is another.
    let list = all.iter().find_map(|(f, _)| match f.act {
        Act::Row { list, mgr, .. } => Some((list, r32(list + layout(mgr).2))),
        Act::Widget { .. } => None,
    });
    let list = list.unwrap_or((0, count as u32));
    if std::mem::replace(&mut h.list, list) != list {
        h.kept = None;
    }
    if PANEL_ITEMS.swap(count, Ordering::Relaxed) != count && h.told < 40 {
        h.told += 1;
        let first: Vec<String> = all.iter().take(4).map(|(f, _)| format!("{:.0},{:.0} {:.0}x{:.0}", f.item.x, f.item.y, f.item.w, f.item.h)).collect();
        note(format!("shop / wardrobe: {} items, pointer {:?}: {}", all.len(), all.first().map(|a| a.1), first.join(" | ")));
        if all.is_empty() {
            for &(o, mgr) in &roots {
                describe(base, o, mgr, 0, note);
            }
        }
    }
    // The tabs lie over rows that are scrolled away under them: nothing is picked there. They are the
    // keys' (Q / E).
    if let Some(p) = tab_at {
        let boxes: Vec<[f32; 4]> = tabs.iter().map(|&w| bounds(base, w).filter(|_| visible(base, w)).unwrap_or([0.0; 4])).collect();
        if super::shop::under(&boxes, p).is_some() {
            (h.at, h.last, h.after) = (at, None, false);
            return;
        }
    }
    // Within the frame it scrolls in: rows further on lie under other things.
    let seen = |f: &Found, (x, y): (f32, f32)| frames(base, f.own).into_iter().filter_map(|w| bounds(base, w)).all(|b| super::shop::under(&[b], (x, y)).is_some());
    let mut on: Vec<(usize, f32)> = (0..all.len())
        .filter(|&i| {
            let Item { x, y, w, h } = all[i].0.item;
            super::shop::under(&[[x - w / 2.0, y - h / 2.0, w, h]], all[i].1).is_some() && seen(&all[i].0, all[i].1)
        })
        .map(|i| (i, all[i].0.item.w * all[i].0.item.h))
        .collect();
    on.sort_by(|a, b| a.1.total_cmp(&b.1));
    let Some(&(i, _)) = on.first() else {
        (h.at, h.last) = (at, None);
        h.after &= now < h.rest || h.kept.as_ref().is_some_and(|k| k.at != k.to);
        return;
    };
    let f = &all[i].0;
    if !click && (now < h.rest || h.kept.as_ref().is_some_and(|k| k.at != k.to)) {
        h.at = at;
        return;
    }
    if (moved || click || h.after) && h.last != Some(f.act) {
        if let Some(&frame) = frames(base, f.own).first().filter(|&&fr| h.kept.as_ref().is_none_or(|k| k.frame != fr)) {
            h.kept = Kept::new(base, frame, now);
        }
        h.after = false;
        h.last = Some(f.act);
        let there = matches!(f.act, Act::Row { root, list, id, mgr: false, .. } if r32(list + list_at(false).0) as i32 == id && focused(base, root) == Some(list));
        if !there {
            // SAFETY: on the UI's thread (frame), objects found this moment.
            unsafe { pick(base, f.act, 0) };
        }
    }
    h.at = at;
    if click {
        PANEL_TAKE.store(true, Ordering::Relaxed);
    }
}

/// The keys or the wheel moved on: the next movement picks again, even the same item.
pub fn panel_keys(now: u64) {
    if let Ok(mut g) = PANEL.lock() {
        if let Some(h) = g.as_mut() {
            (h.last, h.after, h.kept) = (None, false, None);
            h.rest = now + PANEL_REST_MS;
        }
    }
}

/// [`panel_in`] and [`keep_in`] for the title itself.
pub fn panel(at: (f32, f32), now: u64, note: &mut dyn FnMut(String)) {
    panel_in(BASE.load(Ordering::Acquire), at, now, note);
}

pub fn keep(now: u64) {
    keep_in(BASE.load(Ordering::Acquire), now);
}

// --- Getting onto the UI's thread -------------------------------------------------------------------

unsafe extern "system" fn message(this: usize, a: usize, b: usize, c: usize) -> usize {
    if !SYSTEMS.iter().any(|s| s.load(Ordering::Relaxed) == this) && ptr(this) && r64(this) == BASE.load(Ordering::Acquire) + UI_VTABLE {
        let free = SYSTEMS.iter().find(|s| s.load(Ordering::Relaxed) == 0).unwrap_or(&SYSTEMS[0]);
        free.store(this, Ordering::Relaxed);
    }
    std::mem::transmute::<usize, unsafe extern "system" fn(usize, usize, usize, usize) -> usize>(NEXT_MESSAGE.load(Ordering::Acquire))(this, a, b, c)
}

/// Whether the game is the build all this is for: asked before anything is hooked in it.
pub fn check(base: usize) -> bool {
    let fits = PROLOGUES.iter().all(|&(at, b)| read::<8>(base + at) == b);
    if fits {
        BASE.store(base, Ordering::Release);
    }
    fits
}

unsafe fn write<const N: usize>(at: usize, bytes: [u8; N], protect: u32) -> bool {
    let mut old = 0;
    if VirtualProtect(at as *mut c_void, N, protect, &mut old) == 0 {
        return false;
    }
    (at as *mut [u8; N]).write_unaligned(bytes);
    VirtualProtect(at as *mut c_void, N, old, &mut old);
    true
}

/// Each of the menus' frames: hears of the UI systems from the first one on, through their table's message call.
pub fn watch() {
    static ASKED: AtomicBool = AtomicBool::new(false);
    let base = BASE.load(Ordering::Acquire);
    if base == 0 || ASKED.swap(true, Ordering::AcqRel) {
        return;
    }
    let next = r64(base + UI_VTABLE_SLOT);
    if next == 0 {
        return;
    }
    NEXT_MESSAGE.store(next, Ordering::Release);
    // SAFETY: an entry of the title's own table, whole at once; ours calls on to what was there.
    if unsafe { write(base + UI_VTABLE_SLOT, (message as *const () as usize).to_le_bytes(), 4) } {
        tracing::info!("phone: items are picked directly");
    } else {
        tracing::warn!("phone: the UI's table could not be written: one step at a time");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicI32;

    unsafe extern "system" {
        fn VirtualAlloc(at: usize, size: usize, kind: u32, protect: u32) -> usize;
    }

    #[test]
    fn a_feed_with_no_posts_for_a_moment_is_still_one() {
        let of = |h: f32| vec![Item { x: 256.0, y: 437.0, w: 512.0, h }; 3];
        assert!(are_posts(&of(875.0), false) && are_posts(&[], true));
        assert!(!are_posts(&[], false) && !are_posts(&of(164.0), true));
    }

    /// Sizes from the game: fitness, an app of four panels, reminders, messages.
    #[test]
    fn only_long_lists_of_like_rows_are_scrolled_here() {
        let rows = |n: usize, w: f32, h: f32| (0..n).map(|i| Item { x: 256.0, y: 142.0 + 128.0 * i as f32, w, h }).collect::<Vec<_>>();
        assert!(!long_list(&[Item { x: 256.0, y: 65.0, w: 512.0, h: 130.0 }, Item { x: 256.0, y: 810.0, w: 465.0, h: 1340.0 }]));
        assert!(!long_list(&rows(4, 474.0, 613.0)) && !long_list(&rows(2, 465.0, 170.0)));
        assert!(long_list(&rows(16, 474.0, 117.0)) && long_list(&rows(43, 465.0, 117.0)));
        assert!(!long_list(&rows(12, 474.0, 613.0)), "panels, however many");
        assert!(long_list(&rows(3, 474.0, 117.0)), "a few reminders");
        let apart = [124.0, 376.0, 507.0].map(|y| Item { x: 256.0, y, w: 465.0, h: 120.0 });
        assert!(long_list(&apart) && long_list(&rows(4, 465.0, 77.0)) && long_list(&rows(5, 474.0, 117.0)), "contacts, settings, scooters");
        let fitness = [Item { x: 256.0, y: 65.0, w: 512.0, h: 130.0 }, Item { x: 256.0, y: 810.0, w: 465.0, h: 1340.0 }];
        assert_eq!((pace(Some(7), &fitness), pace(None, &fitness)), (NORMAL, NORMAL));
        assert_eq!((pace(Some(GALLERY), &rows(6, 512.0, 875.0)), pace(Some(ESTATE), &rows(5, 474.0, 117.0)), pace(Some(PHOTOS), &[])), (CALM, CALM, CALM));
        assert_eq!((pace(Some(6), &rows(5, 474.0, 117.0)), pace(Some(4), &[]), pace(None, &[])), (QUICK, QUICK, NORMAL));
    }

    #[test]
    fn higher_rows_go_slower() {
        let pace = |h: f32| size(h) * 80.0;
        assert_eq!((pace(117.3).round(), pace(176.0).round()), (80.0, 120.0));
    }

    const VT: usize = 0x0600_0000; // any vtable in the image
    static ASKED: AtomicI32 = AtomicI32::new(-9);

    unsafe extern "system" fn t_bounds(w: usize, r: *mut Rect) {
        (*r).0 = *((w + 0x200) as *const [f32; 4]);
    }
    unsafe extern "system" fn t_yes(_: usize) -> usize {
        1
    }
    unsafe extern "system" fn t_no(_: usize) -> usize {
        0
    }
    unsafe extern "system" fn t_id(_: usize, i: i32) -> i32 {
        i
    }
    unsafe extern "system" fn t_process(list: usize, how: u32, one: u8) {
        assert_eq!((how, one), (3, 1));
        let [id, none] = *((list + 0x180) as *const [i32; 2]);
        assert_eq!(none, -1);
        ((list + 0x19C) as *mut i32).write(id);
        ASKED.store(id, Ordering::Relaxed);
    }
    static LEAF: AtomicUsize = AtomicUsize::new(0);
    static HANDED: AtomicI32 = AtomicI32::new(0);
    unsafe extern "system" fn t_child(_: usize) -> usize {
        LEAF.load(Ordering::Relaxed)
    }
    unsafe extern "system" fn t_set_child(parent: usize, list: usize) {
        assert_eq!(r64(list + PARENT), parent);
        LEAF.store(list, Ordering::Relaxed);
        HANDED.fetch_add(1, Ordering::Relaxed);
        t_process(list, 3, 1);
    }
    static SCROLLED: AtomicUsize = AtomicUsize::new(0);
    unsafe extern "system" fn t_scroll(_: usize, w: usize, _: u8) -> u8 {
        SCROLLED.store(w, Ordering::Relaxed);
        1
    }
    static PART: AtomicUsize = AtomicUsize::new(0);
    static APPLIED: AtomicUsize = AtomicUsize::new(0);
    unsafe extern "system" fn t_part(_: usize) -> usize {
        PART.load(Ordering::Relaxed)
    }
    unsafe extern "system" fn t_content(frame: usize) -> usize {
        r64(r64(frame + 0x170))
    }
    static AT: AtomicUsize = AtomicUsize::new(0);
    unsafe extern "system" fn t_at_path(_: usize, _: usize, _: usize) -> usize {
        AT.load(Ordering::Relaxed)
    }
    unsafe extern "system" fn t_offset(part: usize, y: f32) -> u8 {
        d(part + 0x14, y.to_bits());
        1
    }
    unsafe extern "system" fn t_applied(frame: usize, _: u8) {
        APPLIED.store(frame, Ordering::Relaxed);
    }
    /// The game's own answer for a long list.
    const REFILL: usize = 0x02A3_AC90;
    static FILLS: AtomicUsize = AtomicUsize::new(0);
    static FILL_WAY: AtomicI32 = AtomicI32::new(0);
    unsafe extern "system" fn t_refill(_: usize, way: *const [f32; 2]) {
        FILLS.fetch_add(1, Ordering::Relaxed);
        FILL_WAY.store((*way)[1] as i32, Ordering::Relaxed);
    }
    unsafe extern "system" fn t_message(_: usize, a: usize, _: usize, _: usize) -> usize {
        a
    }

    struct Fake(usize);
    impl Fake {
        fn page(&self, rva: usize) {
            assert_ne!(unsafe { VirtualAlloc((self.0 + rva) & !0xFFF, 0x2000, 0x1000, 0x40) }, 0);
        }
        fn jump(&self, rva: usize, to: usize) {
            self.page(rva);
            unsafe { ((self.0 + rva) as *mut [u8; 6]).write([0xFF, 0x25, 0, 0, 0, 0]) };
            unsafe { ((self.0 + rva + 6) as *mut usize).write_unaligned(to) };
        }
    }
    fn block() -> usize {
        Box::leak(Box::new([0u64; 128])).as_ptr() as usize
    }
    unsafe fn p(at: usize, v: usize) {
        (at as *mut usize).write_unaligned(v)
    }
    unsafe fn d(at: usize, v: u32) {
        (at as *mut u32).write_unaligned(v)
    }
    unsafe fn widget(base: usize, kids: &[usize], r: [f32; 4]) -> usize {
        let w = block();
        p(w, base + VT);
        *((w + 0x155) as *mut u8) = 1;
        d(w + 0x16C, kids.len() as u32);
        p(w + 0x170, Box::leak(kids.to_vec().into_boxed_slice()).as_ptr() as usize);
        *((w + 0x200) as *mut [f32; 4]) = r;
        for &k in kids {
            p(k + 0x70, w);
        }
        w
    }

    /// A made-up game with a phone of 3 x 4 apps, laid out as truekeys describes it: one movement
    /// picks the app that far away.
    /// Looks 50 ms apart: how much is hidden each time. Which of them scroll to the top?
    fn scrolls(top: &mut Top, went: (i32, u64), from: u64, by: &[f32]) -> Vec<usize> {
        (0..by.len()).filter(|&i| top.look(by[i], false, false, 917.0, went, from + 50 * i as u64) == Then::Scroll).collect()
    }

    #[test]
    fn the_top_shows_whichever_way_the_first_item_is_reached() {
        let none = Vec::<usize>::new();
        // Down to the third workout, on to the end, and once more: the first.
        let mut t = Top::default();
        assert_eq!(scrolls(&mut t, (1, 1000), 1050, &[0.0, 40.0, 150.0, 185.0, 185.0, 185.0]), none);
        assert_eq!(scrolls(&mut t, (1, 2000), 2050, &[185.0, 400.0, 563.0, 563.0]), none);
        assert_eq!(scrolls(&mut t, (1, 3000), 3050, &[563.0, 400.0, 210.0, 192.0, 192.0, 90.0, 0.0, 0.0]), [4], "at rest only");
        // Up from the third: the second, and nothing moves by itself.
        let mut t = Top::default();
        assert_eq!(scrolls(&mut t, (1, 1000), 1050, &[0.0, 100.0, 185.0, 185.0]), none);
        assert_eq!(scrolls(&mut t, (-1, 2000), 2050, &[185.0, 185.0, 120.0, 40.0, 0.0]), [1]);
        // Up from the first: the last. It passes there on its way down.
        assert_eq!(scrolls(&mut t, (-1, 4000), 4050, &[0.0, 60.0, 190.0, 420.0, 563.0, 563.0, 563.0]), none);
        // Never for ever; not while the game glides.
        let mut t = Top { by: 563.0, ..Top::default() };
        assert_eq!(scrolls(&mut t, (1, 8000), 8050, &[192.0; 60]).len(), 3);
        // The second workout, come to from the end, is in sight at the top as well: there too.
        let mut t = Top { by: 419.0, ..Top::default() };
        assert_eq!(t.look(419.0, false, true, 917.0, (-1, 9000), 9050), Then::Scroll);
        let mut t = Top { by: 419.0, ..Top::default() };
        assert_eq!(t.look(419.0, false, false, 917.0, (-1, 9000), 9500), Then::Leave);
        let mut t = Top { by: 192.0, rose: true, ..Top::default() };
        assert_eq!(t.look(192.0, true, false, 917.0, (-1, 9000), 9500), Then::Wait);
    }

    #[test]
    fn the_games_own_glide_ends_at_the_very_top_without_a_jump() {
        // From 563 to 192, seen a little after it began.
        let ease = |t: f32| 1.0 - (1.0 - t).powi(3);
        let (from, to) = (563.0, 192.0);
        let at = |t: f32| from + (to - from) * ease(t);
        let new = longer(at(0.08), from, to, 917.0).unwrap();
        assert_eq!(longer(from, from, to, 917.0), Some(from), "seen at once");
        assert!((new * (1.0 - ease(0.08)) - at(0.08)).abs() < 0.01, "where it was");
        let mut was = at(0.08);
        for i in 9..=100 {
            let y = new * (1.0 - ease(i as f32 / 100.0));
            assert!(y <= was && was - y < 25.0, "on without a jump");
            was = y;
        }
        assert!(was.abs() < 0.01);
        assert_eq!(longer(100.0, 0.0, 185.0, 917.0), None, "down to the third workout");
        assert_eq!(longer(500.0, 563.0, 419.0, 229.0), None, "up, but not to one in sight at the top");
        assert!(longer(550.0, 563.0, 419.0, f32::INFINITY).is_some(), "to the second workout");
        assert_eq!(longer(300.0, 563.0, 0.0, 917.0), None, "to the top already");
        assert_eq!(longer(200.0, 563.0, 192.0, 229.0), None, "nearly over");
    }

    #[test]
    fn a_movement_reaches_the_games_list_through_the_hooks() {
        unsafe {
            let f = Fake(VirtualAlloc(0, 0x0C00_0000, 0x2000, 0x40));
            let base = f.0;
            assert_ne!(base, 0);
            for (at, to) in [
                (GET_BOUNDS, t_bounds as *const () as usize),
                (IS_FOCUSABLE[0], t_yes as *const () as usize),
                (DYN_LIST, t_no as *const () as usize),
                (LIST_ITEM_ID, t_id as *const () as usize),
                (PROCESS_FOCUS[0], t_process as *const () as usize),
                (SET_CHILD, t_set_child as *const () as usize),
                (CURRENT_CHILD, t_child as *const () as usize),
                (SCROLL_TO, t_scroll as *const () as usize),
                (SCROLL_PART, t_part as *const () as usize),
                (CONTENT, t_content as *const () as usize),
                (AT_PATH, t_at_path as *const () as usize),
                (SET_OFFSET, t_offset as *const () as usize),
                (SCROLLED_TO, t_applied as *const () as usize),
                (REFILL, t_refill as *const () as usize),
            ] {
                f.jump(at, to);
            }
            f.page(VT);
            p(base + VT + ITEM_OF_ID_SLOT, base + ITEM_OF_ID); // the phone's own kind of list
            p(base + VT + REFILL_SLOT, base + REFILL);
            f.page(UI_VTABLE);
            p(base + UI_VTABLE_SLOT, t_message as *const () as usize);
            BASE.store(base, Ordering::Release);
            watch();

            let apps: Vec<usize> = (0..12)
                .map(|i| {
                    let light = widget(base, &[], [0.0; 4]);
                    p(light, base + ICON_HIGHLIGHT);
                    widget(base, &[light], [1500.0 + 100.0 * (i % 3) as f32, 500.0 + 120.0 * (i / 3) as f32, 80.0, 90.0])
                })
                .collect();
            let grid = widget(base, &apps, [1490.0, 490.0, 320.0, 480.0]);
            // The grid is in a scrolling frame.
            let frame = widget(base, &[grid], [1490.0, 490.0, 320.0, 480.0]);
            p(frame, base + VT + 0x800);
            p(base + VT + 0x800 + SCROLL_SLOT, base + SCROLL_ENTRY);
            let (holder, active, node, wrapper, entry, ui) = (block(), block(), block(), block(), block(), block());
            p(holder + 0x10, grid);
            *((active + 0x20) as *mut u8) = 1;
            p(node, base + VT);
            p(node + 0x30, holder);
            p(node + 0x48, active);
            d(node + 0x1A8, 12);
            d(node + 0x19C, 0);
            p(wrapper, node);
            let screens = block();
            p(screens, wrapper);
            d(entry + 0x2C, 1);
            p(entry + 0x30, screens);
            let stack = block();
            p(stack, entry);
            p(ui, base + UI_VTABLE);
            d(ui + 0x5C, 1);
            p(ui + 0x60, stack);
            // The game's message call.
            let msg: unsafe extern "system" fn(usize, usize, usize, usize) -> usize = std::mem::transmute(r64(base + UI_VTABLE_SLOT));
            assert_eq!(msg(ui, 7, 0, 0), 7);
            // A pointer over them, as in the wardrobe: the picture is the grid's topmost widget.
            let part = block();
            PART.store(part, Ordering::Relaxed);
            d(part + 0x14, 200f32.to_bits());
            let mut lines = Vec::new();
            let mut point = |x, y, now| panel_in(base, (x, y), now, &mut |l| lines.push(l));
            point(0.5, 0.5, 100);
            point(0.5, 0.5, 300);
            assert_eq!(ASKED.load(Ordering::Relaxed), -9, "resting picks nothing");
            assert_eq!(PANEL_ITEMS.load(Ordering::Relaxed), 12);
            point(0.72, 0.4, 310); // x 1720, y 682: right column, second row
            assert_eq!((ASKED.load(Ordering::Relaxed), PANEL_TAKE.load(Ordering::Relaxed)), (5, false));
            PANEL_CLICK.store(true, Ordering::Relaxed);
            point(0.31, 0.5, 320); // between two columns
            assert!(!PANEL_TAKE.load(Ordering::Relaxed) && !PANEL_CLICK.load(Ordering::Relaxed), "a click beside takes nothing");
            // After the wheel the pointer waits; a click takes what is under it all the same.
            panel_keys(330);
            point(0.72, 0.1, 340);
            assert_eq!(ASKED.load(Ordering::Relaxed), 5);
            PANEL_CLICK.store(true, Ordering::Relaxed);
            point(0.72, 0.1, 350);
            assert_eq!((ASKED.load(Ordering::Relaxed), PANEL_TAKE.swap(false, Ordering::Relaxed)), (2, true));
            // Picking leaves the list where it is, also when the game moves it; the wheel moves it, a row a
            // notch, and what is under the pointer once it rests is picked.
            let of = || f32::from_bits(r32(part + 0x14));
            d(part + 0x14, 90f32.to_bits());
            d(frame + GLIDE_SINCE, 5);
            keep_in(base, 360);
            assert_eq!((of(), r32(frame + GLIDE_SINCE)), (200.0, 0));
            ASKED.store(-9, Ordering::Relaxed);
            for _ in 0..2 {
                PANEL_TURN.store(-120, Ordering::Relaxed);
                point(0.72, 0.1, 900);
            }
            assert_eq!(FILLS.load(Ordering::Relaxed), 0, "a list at rest needs no other rows");
            keep_in(base, 930);
            keep_in(base, 930);
            assert_eq!((FILLS.load(Ordering::Relaxed), FILL_WAY.load(Ordering::Relaxed)), (1, 180), "once a picture, down");
            assert!(of() > 220.0 && of() < 380.0, "on its way: {}", of());
            point(0.72, 0.1, 1100);
            assert_eq!(ASKED.load(Ordering::Relaxed), -9, "not while it moves");
            (0..12).for_each(|i| keep_in(base, 1130 + 60 * i));
            assert_eq!(of(), 380.0);
            let fills = FILLS.load(Ordering::Relaxed);
            (0..12).for_each(|i| keep_in(base, 2400 + 60 * i));
            assert!(fills > 3 && FILLS.load(Ordering::Relaxed) <= fills + 1, "and then no more");
            d(node + 0x19C, 0);
            point(0.72, 0.1, 1900);
            assert_eq!((ASKED.load(Ordering::Relaxed), PANEL_STEP.load(Ordering::Relaxed)), (2, 0));
            // The keys: the list is the game's again.
            panel_keys(1950);
            d(part + 0x14, 50f32.to_bits());
            keep_in(base, 1960);
            assert_eq!(of(), 50.0);
            // Tabs, over a row: a click there does nothing.
            let bar = widget(base, &[0, 1, 2].map(|i| widget(base, &[], [1500.0 + 100.0 * i as f32, 500.0, 80.0, 40.0])), [1490.0, 490.0, 320.0, 60.0]);
            for (i, t) in children(bar, 32).into_iter().enumerate() {
                p(t, base + TAB);
                d(t + TAB_ON, u32::from(i == 1));
            }
            let picture = widget(base, &[frame, bar], [1490.0, 490.0, 320.0, 480.0]);
            ASKED.store(-9, Ordering::Relaxed);
            PANEL_CLICK.store(true, Ordering::Relaxed);
            point(0.72, 0.05, 9000);
            assert_eq!(PANEL_ITEMS.load(Ordering::Relaxed), 15);
            assert_eq!((ASKED.load(Ordering::Relaxed), PANEL_TAKE.load(Ordering::Relaxed)), (-9, false));
            d(picture + 0x16C, 0);
            p(frame + 0x70, 0);
            d(node + 0x19C, 0);
            ASKED.store(-9, Ordering::Relaxed);
            let mut lines = Vec::new();
            let mut go = |dx, dy, now| moved_in(base, (dx, dy), now, 60, &mut |l| lines.push(l));
            assert_eq!(go(5, 5, 1000), Done::Used);
            assert_eq!(ASKED.load(Ordering::Relaxed), -9, "a new screen settles first");
            assert_eq!(go(120, 60, 1200), Done::Used);
            assert_eq!(ASKED.load(Ordering::Relaxed), 5, "two right and one down");
            assert_eq!(SCROLLED.load(Ordering::Relaxed), apps[5], "brought into view");
            // Another way (the wheel, a key) moved it meanwhile: goes on from there.
            d(node + 0x19C, 11);
            go(-60, 0, 2000);
            assert_eq!(ASKED.load(Ordering::Relaxed), 10);
            // The keys went to app 0: on from there.
            for (i, &a) in apps.iter().enumerate() {
                *((r64(r64(a + 0x170)) + 0x155) as *mut u8) = u8::from(i == 0);
            }
            d(node + 0x19C, 0);
            go(60, 0, 2500);
            assert_eq!(ASKED.load(Ordering::Relaxed), 1);
            // It did not take that: a key press the same way.
            d(node + 0x19C, 0);
            assert_eq!(go(5, 0, 2700), Done::Keys(100, 0));
            // The wheel: a row a notch, at once.
            d(node + 0x19C, 1);
            NOTCHES.store(-1, Ordering::Relaxed);
            assert!(due(0) && HOME.load(Ordering::Relaxed));
            go(0, 0, 2701);
            assert_eq!(r32(node + 0x19C), 4, "down");
            NOTCHES.store(-1, Ordering::Relaxed);
            go(0, 0, 2703);
            assert_eq!(r32(node + 0x19C), 7, "and down again, however soon");
            NOTCHES.store(2, Ordering::Relaxed);
            go(0, 0, 2706);
            assert_eq!(r32(node + 0x19C), 1, "two up");
            // App 4 is opened; back on the home screen, with another picked, forward opens it again.
            d(node + 0x19C, 4);
            SELECTED.store(true, Ordering::Relaxed);
            go(0, 0, 2810);
            d(node + 0x19C, 0);
            FORWARD.store(2820, Ordering::Relaxed);
            go(0, 0, 2820);
            assert_eq!((ASKED.load(Ordering::Relaxed), OPEN.load(Ordering::Relaxed)), (4, false), "picked first");
            assert_eq!(go(300, 0, 2840), Done::Used);
            assert_eq!(r32(node + 0x19C), 4, "the mouse moves nothing meanwhile");
            go(0, 0, 2890);
            assert!(OPEN.swap(false, Ordering::Relaxed) && !OPENING.load(Ordering::Relaxed));
            // Not picked: once more. Never picked: nothing is opened.
            d(node + 0x19C, 0);
            FORWARD.store(2900, Ordering::Relaxed);
            go(0, 0, 2900);
            d(node + 0x19C, 0);
            go(0, 0, 2970);
            assert_eq!(r32(node + 0x19C), 0, "not yet");
            go(0, 0, 3060);
            assert_eq!((r32(node + 0x19C), OPEN.load(Ordering::Relaxed)), (4, false));
            d(node + 0x19C, 0);
            go(0, 0, 3510);
            assert!(!OPEN.load(Ordering::Relaxed) && !OPENING.load(Ordering::Relaxed));
            // Still on it: at once.
            d(node + 0x19C, 4);
            FORWARD.store(3512, Ordering::Relaxed);
            go(0, 0, 3512);
            assert!(OPEN.swap(false, Ordering::Relaxed) && !OPENING.load(Ordering::Relaxed));
            d(node + 0x19C, 0);
            // Home screen: a wide button, a list of its own, over the apps; the apps have the focus.
            let light = widget(base, &[], [0.0; 4]);
            p(light, base + ROW_HIGHLIGHT);
            let button = widget(base, &[light], [1490.0, 380.0, 320.0, 100.0]);
            let above = widget(base, &[button], [1490.0, 380.0, 320.0, 100.0]);
            let whole = widget(base, &[above, frame], [1490.0, 380.0, 320.0, 590.0]);
            let make = |w: usize, count: u32| {
                let (n, h) = (block(), block());
                p(h + 0x10, w);
                p(n, base + VT);
                p(n + 0x30, h);
                p(n + 0x48, active);
                d(n + 0x1A8, count);
                n
            };
            let (top, root) = (make(above, 1), make(whole, 0));
            let kids = block();
            p(kids, top);
            p(kids + 8, node);
            p(root + 0x60, kids);
            d(root + 0x68, 2);
            p(top + PARENT, root);
            p(node + PARENT, root);
            d(top + 0x19C, -1i32 as u32);
            d(node + 0x19C, 2);
            p(wrapper, root);
            LEAF.store(node, Ordering::Relaxed);
            go(1, 0, 3520);
            go(0, -60, 3720);
            assert_eq!((LEAF.load(Ordering::Relaxed), HANDED.load(Ordering::Relaxed)), (top, 1), "up to the button");
            // The apps still remember app 2 and both stay lit: the button is where it goes on from.
            go(0, 90, 3780);
            assert_eq!((LEAF.load(Ordering::Relaxed), HANDED.load(Ordering::Relaxed), r32(node + 0x19C)), (node, 2, 2), "and down again, where it came up");
            go(0, 60, 3840);
            assert_eq!((HANDED.load(Ordering::Relaxed), r32(node + 0x19C)), (2, 5), "within the apps nothing is handed over");
            // The arrow keys go up to the button; the mouse goes on from it.
            LEAF.store(top, Ordering::Relaxed);
            go(0, 90, 5000);
            assert_eq!((LEAF.load(Ordering::Relaxed), HANDED.load(Ordering::Relaxed)), (node, 3));
            assert!(r32(node + 0x19C) < 3);
            // A list of rows, as messages: for the keys, nothing picked.
            for &a in &apps {
                p(r64(r64(a + 0x170)), base + ROW_HIGHLIGHT);
            }
            ASKED.store(1, Ordering::Relaxed);
            assert_eq!(go(0, 60, 5500), Done::Keys(0, 60));
            assert_eq!((ASKED.load(Ordering::Relaxed), HANDED.load(Ordering::Relaxed)), (1, 3));
            // Messages: rows in one column, one at a time however far the mouse went.
            let rows: Vec<usize> = (0..8)
                .map(|i| {
                    let mark = widget(base, &[], [0.0; 4]);
                    p(mark, base + ROW_HIGHLIGHT);
                    widget(base, &[mark], [1490.0, 380.0 + 100.0 * i as f32, 320.0, 90.0])
                })
                .collect();
            let column = make(widget(base, &rows, [1490.0, 380.0, 320.0, 800.0]), 8);
            p(kids, column);
            d(root + 0x68, 1);
            p(column + PARENT, root);
            d(column + 0x19C, 0);
            LEAF.store(column, Ordering::Relaxed);
            assert_eq!(go(0, 1, 5600), Done::Used);
            assert_eq!((go(0, 200, 5800), r32(column + 0x19C)), (Done::Used, 1));
            assert_eq!((go(0, 200, 5833), r32(column + 0x19C)), (Done::Used, 1), "not yet");
            assert_eq!((go(0, 200, 5866), r32(column + 0x19C)), (Done::Used, 2));
            d(column + 0x19C, 7);
            assert_eq!(go(0, 200, 6000), Done::Used, "the end");
            assert_eq!(go(0, 200, 6300), Done::Keys(0, 100), "a new push there: past it");
            // The arrow keys went to the first: on from there.
            d(column + 0x19C, 0);
            assert_eq!((go(0, 60, 6550), r32(column + 0x19C)), (Done::Used, 1));
            // Reminders: the list's widget is a scrolling frame round the rows.
            p(base + VT + 0x800 + ITEM_OF_ID_SLOT, base + FRAME_ITEM_OF_ID);
            let view = widget(base, &[r64(r64(column + 0x30) + 0x10)], [1490.0, 380.0, 320.0, 200.0]);
            p(view, base + VT + 0x800);
            let reminders = make(view, 8);
            p(kids, reminders);
            p(reminders + PARENT, root);
            d(reminders + 0x19C, 0);
            LEAF.store(reminders, Ordering::Relaxed);
            go(0, 1, 6700);
            assert_eq!((go(0, 200, 6900), r32(reminders + 0x19C)), (Done::Used, 1));
            assert_eq!((go(0, 200, 6966), r32(reminders + 0x19C)), (Done::Used, 2));
            assert_eq!(SCROLLED.load(Ordering::Relaxed), rows[2]);
            // With the unseen pointer there, nothing of it is for here.
            assert!(APP.load(Ordering::Relaxed) && !HOME.load(Ordering::Relaxed));
            POINTER.store(true, Ordering::Relaxed);
            assert_eq!((go(0, 200, 7100), r32(reminders + 0x19C)), (Done::Used, 2));
            POINTER.store(false, Ordering::Relaxed);
            ASKED.store(1, Ordering::Relaxed);
            // Messages in full: a heading over eight rows, in a frame that shows three.
            let row = |i: usize| {
                let mark = widget(base, &[], [0.0; 4]);
                p(mark, base + ROW_HIGHLIGHT);
                widget(base, &[mark], [1490.0, 420.0 + 100.0 * i as f32, 320.0, 90.0])
            };
            let eight: Vec<usize> = (0..8).map(row).collect();
            let title = widget(base, &[], [1490.0, 380.0, 320.0, 30.0]);
            d(title + 0x134, 77);
            let list = widget(base, &eight, [1490.0, 420.0, 320.0, 800.0]);
            let content = widget(base, &[title, list], [1490.0, 380.0, 320.0, 840.0]);
            let window = widget(base, &[content], [1490.0, 380.0, 320.0, 340.0]);
            p(window, base + VT + 0x800);
            let node = make(list, 8);
            p(kids, node);
            p(node + PARENT, root);
            d(node + 0x19C, 0);
            LEAF.store(node, Ordering::Relaxed);
            let at = || r32(node + 0x19C);
            STOP.store(false, Ordering::Relaxed);
            go(0, 1, 10_000);
            for (i, want) in [(1u64, 1), (2, 2)] {
                go(0, 50, 10_100 + 100 * i);
                assert_eq!((at(), HELD.load(Ordering::Relaxed)), (want, false), "the last row that shows is only reached");
            }
            go(0, 50, 10_400);
            assert_eq!((at(), HELD.load(Ordering::Relaxed)), (3, true), "pushed on past it");
            for (t, want) in [(10_433, 3), (10_466, 4), (10_499, 4), (10_532, 5), (10_598, 6), (10_664, 7)] {
                go(0, 0, t);
                assert_eq!((t, at()), (t, want), "on at the pace of a sweep");
            }
            go(0, 0, 10_730);
            assert_eq!((at(), HELD.load(Ordering::Relaxed)), (7, false), "ends at the end");
            // Back up to the first: its heading too.
            d(node + 0x19C, 1);
            go(0, -50, 12_000);
            assert_eq!((at(), SCROLLED.load(Ordering::Relaxed)), (0, title));
            SCROLLED.store(0, Ordering::Relaxed);
            assert!(!due(12_100) && due(12_150));
            go(0, 0, 12_150);
            assert_eq!((SCROLLED.load(Ordering::Relaxed), due(12_200)), (title, false), "and once it has settled");
            // A heading without an id is left alone.
            d(title + 0x134, 0);
            assert!(!heading(base, eight[0]));
            // A key stops it running on.
            d(node + 0x19C, 1);
            go(0, 50, 13_000);
            go(0, 50, 13_100);
            assert!(HELD.load(Ordering::Relaxed));
            other_input(13_150);
            go(0, 0, 13_600);
            assert_eq!((at(), HELD.load(Ordering::Relaxed)), (3, false));
            let row = |r: [f32; 4]| {
                let light = widget(base, &[], [0.0; 4]);
                p(light, base + ROW_HIGHLIGHT);
                widget(base, &[light], r)
            };
            // Fitness, scrolled down by its heading (a name, no item): the workouts are in the panel under it.
            let part = block();
            PART.store(part, Ordering::Relaxed);
            d(part + 0x14, 110f32.to_bits());
            let name = widget(base, &[], [1490.0, 270.0, 320.0, 110.0]);
            let strength = row([1490.0, 390.0, 320.0, 100.0]);
            let cardio = row([1490.0, 640.0, 320.0, 700.0]);
            let panel = widget(base, &[strength, cardio], [1490.0, 380.0, 320.0, 900.0]);
            let two = widget(base, &[name, panel], [1490.0, 270.0, 320.0, 1010.0]);
            let shown = widget(base, &[two], [1490.0, 380.0, 320.0, 570.0]);
            p(shown, base + VT + 0x800);
            let fit = make(panel, 2);
            p(kids, fit);
            p(fit + PARENT, root);
            LEAF.store(fit, Ordering::Relaxed);
            go(0, 1, 13_650);
            let glide = |hidden: f32, offset: f32| {
                [name, two].iter().for_each(|w| d(w + 0x204, (380.0 - hidden).to_bits()));
                d(part + 0x14, offset.to_bits());
            };
            let mut looks = |hide: f32, from: u64| {
                glide(hide, hide);
                (0..4).for_each(|i| drop(go(0, 0, from + 50 * i)));
                (r32(part + 0x14) == 0, APPLIED.swap(0, Ordering::Relaxed) == shown)
            };
            glide(0.0, 0.0);
            went(1, 13_750);
            assert!(!due(13_755) && due(13_800));
            assert_eq!(looks(110.0, 13_800), (false, false), "gone down: left");
            assert_eq!(looks(400.0, 14_000), (false, false), "to the end");
            assert_eq!(looks(110.0, 14_200), (true, true), "down again: the first, from the very top");
            glide(0.0, 0.0);
            looks(0.0, 14_400);
            assert!(!due(60_000) || { go(0, 0, 60_000); !due(70_000) }, "not for ever");
            // The game glides up to the first: that glide goes on to the very top, nothing else moves it.
            let float = |at: usize| f32::from_bits(r32(shown + at));
            glide(500.0, 500.0);
            d(shown + GLIDE_SINCE, 7);
            d(shown + GLIDE_FROM + 4, 510f32.to_bits());
            d(shown + GLIDE_TO + 4, 110f32.to_bits());
            APPLIED.store(0, Ordering::Relaxed);
            went(1, 23_000);
            go(0, 0, 23_050);
            assert_eq!((float(GLIDE_TO + 4), APPLIED.load(Ordering::Relaxed)), (0.0, 0));
            assert!((float(GLIDE_FROM + 4) * (390.0 / 400.0) - 500.0).abs() < 0.01);
            d(shown + GLIDE_SINCE, 0);
            // The picked one is known by the frame's path. In sight at the top: the page goes there from
            // further off than a heading; not in sight there: it stays.
            glide(200.0, 200.0);
            let (first, third) = (widget(base, &[], [1490.0, 400.0, 320.0, 100.0]), widget(base, &[], [1490.0, 700.0, 320.0, 100.0]));
            p(shown + SHOWN, shown + SHOWN_IDS);
            p(shown + SHOWN + 8, 1);
            for w in [first, third] {
                p(w + 0x70, two);
            }
            AT.store(third, Ordering::Relaxed);
            assert_eq!(fits(base, shown, 200.0), Some(false));
            AT.store(first, Ordering::Relaxed);
            assert_eq!(fits(base, shown, 200.0), Some(true));
            p(shown + SHOWN + 8, 0);
            assert_eq!(fits(base, shown, 200.0), None);
            glide(0.0, 0.0);
            // More hidden than a heading: the user is further down.
            let far = widget(base, &[two], [1490.0, 600.0, 320.0, 340.0]);
            p(far, base + VT + 0x800);
            APPLIED.store(0, Ordering::Relaxed);
            went(-1, 24_300);
            (0..6).for_each(|i| drop(go(0, 0, 24_400 + 50 * i)));
            assert_eq!(APPLIED.load(Ordering::Relaxed), 0);
            // A few buttons or panels are the phone's own business.
            let tall: Vec<usize> = (0..3).map(|i| row([1490.0, 420.0 + 160.0 * i as f32, 320.0, 150.0])).collect();
            let few = make(widget(base, &tall, [1490.0, 420.0, 320.0, 480.0]), 3);
            p(kids, few);
            p(few + PARENT, root);
            d(few + 0x19C, 0);
            LEAF.store(few, Ordering::Relaxed);
            go(0, 1, 25_000);
            assert_eq!((go(0, 200, 25_200), r32(few + 0x19C)), (Done::Keys(0, 200), 0));
            // Contacts, settings: a few low rows go as messages do.
            let low: Vec<usize> = [420.0, 520.0, 560.0].iter().map(|&y| row([1490.0, y, 320.0, 40.0])).collect();
            let short = make(widget(base, &low, [1490.0, 420.0, 320.0, 180.0]), 3);
            p(kids, short);
            p(short + PARENT, root);
            d(short + 0x19C, 0);
            LEAF.store(short, Ordering::Relaxed);
            go(0, 1, 25_500);
            assert_eq!((go(0, 60, 25_700), r32(short + 0x19C)), (Done::Used, 1));
            assert_eq!((go(0, 60, 25_800), r32(short + 0x19C)), (Done::Used, 2));
            go(0, 200, 26_000);
            assert_eq!(r32(short + 0x19C), 2, "stays on the last");
            ASKED.store(1, Ordering::Relaxed);
            // The phone put away: its objects gone, nothing touched.
            d(ui + 0x5C, 0);
            go(0, 0, 28_000);
            assert_eq!(go(60, 0, 28_500), Done::Keys(60, 0));
            assert_eq!(ASKED.load(Ordering::Relaxed), 1);
            assert!(lines[0].contains("12 items (12 in lists)"), "{lines:?}");
        }
    }
}
