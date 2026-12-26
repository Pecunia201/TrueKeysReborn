//! Finds truekeys inside a host that has it built in, by its code: the instructions around each
//! variable carry the variable's place, so they serve any build in which these few functions came out
//! the same, wherever they and the variables are. Every pattern has to lead to one single place;
//! anything else counts as not found.
//!
//! In a pattern: hex bytes, `??` any byte, `>n` a place 4 bytes long, relative to the end of its
//! instruction, which has n more bytes.

use std::ops::Range;

#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentProcess() -> isize;
    fn ReadProcessMemory(process: isize, at: usize, out: *mut u8, size: usize, done: *mut usize) -> i32;
    fn K32EnumProcessModules(process: isize, out: *mut usize, size: u32, needed: *mut u32) -> i32;
}

/// learn::read: the frame, stored for an action: FRAME, READ.
const READ: &str = "8B 15 >0 4C 8D 05 >0 41 89 14 88 F7 40 04 FF FF FF 7F";
/// worldmap::drag_cursor: DRAG_ON, DRAG_FROM_X, DRAG_FROM_Y, DRAG_TO_X, DRAG_TO_Y.
const DRAG: &str = "8B 05 >0 85 C0 75 28 C7 05 >4 00 00 00 3F C7 05 >4 00 00 00 3F C7 05 >4 00 00 00 3F C7 05 >4 00 00 00 3F";
/// The map's camera fetch: SEEN_MS = now, at least 1.
const MAP_SEEN: &str = "48 83 FA 01 48 83 D2 00 48 89 15 >0 85 F6 48 89 D8 0F 85";
/// learn::set_tracking(PHONE_READS, false): READ_TRACKING &= !64.
const TRACKING: &str = "F0 83 25 >1 BF";
/// sys::readable; the jump taken without native::on() is `READABLE_JUMP` bytes in.
const READABLE: &str = "56 48 83 EC 40 8A 05 >0 84 C0 74 1A 48 8D 54 24 20 C6 02 00 41 B8 01 00 00 00 E8 ?? ?? ?? ?? 90 48 83 C4 40 5E C3";
const READABLE_JUMP: usize = 13;

/// Offsets from the module's base.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Places {
    pub read: usize,
    pub frame: usize,
    pub tracking: usize,
    pub map_seen: usize,
    pub drag: [usize; 5],
    /// Not needed for the rest: only the quick check is off without it.
    pub readable_jump: Option<usize>,
}

enum Part {
    Byte(u8),
    Any,
    Place(usize),
}

fn parts(pattern: &str) -> Vec<Part> {
    pattern
        .split(' ')
        .flat_map(|p| match p.strip_prefix('>') {
            Some(n) => vec![Part::Place(n.parse().unwrap()), Part::Any, Part::Any, Part::Any],
            None if p == "??" => vec![Part::Any],
            None => vec![Part::Byte(u8::from_str_radix(p, 16).unwrap())],
        })
        .collect()
}

/// Where the pattern is in `code`, which starts at offset `start`, and the places it holds.
fn matches(code: &[u8], start: usize, pattern: &str) -> Vec<(usize, Vec<usize>)> {
    let parts = parts(pattern);
    // The first four bytes known one after another make for a quick look.
    let known = |i: usize| match parts.get(i) {
        Some(Part::Byte(b)) => Some(*b),
        _ => None,
    };
    let len = (0..).take_while(|&i| known(i).is_some()).count();
    let head: Vec<u8> = (0..len).filter_map(known).collect();
    let mut found = Vec::new();
    for at in 0..(code.len() + 1).saturating_sub(parts.len()) {
        if code[at] != head[0] || !code[at..].starts_with(&head) {
            continue;
        }
        if !parts.iter().enumerate().all(|(i, p)| !matches!(p, Part::Byte(b) if code[at + i] != *b)) {
            continue;
        }
        let places = parts.iter().enumerate().filter_map(|(i, p)| {
            let Part::Place(more) = p else { return None };
            let rel = i32::from_le_bytes(code[at + i..at + i + 4].try_into().unwrap());
            Some((start + at + i + 4 + more).wrapping_add_signed(rel as isize))
        });
        found.push((start + at, places.collect()));
    }
    found
}

/// All matches agree on the places, which are 4-byte variables inside `data`.
fn single(code: &[u8], start: usize, pattern: &str, data: &Range<usize>) -> Option<Vec<usize>> {
    let found = matches(code, start, pattern);
    let first = &found.first()?.1;
    (found.iter().all(|f| f.1 == *first) && first.iter().all(|p| p % 4 == 0 && data.contains(p))).then(|| first.clone())
}

/// truekeys' places in a module, from its code (at offset `start`) and where its variables can be.
pub fn places(code: &[u8], start: usize, data: Range<usize>) -> Option<Places> {
    // The rarest first: most modules are done with it.
    let drag = single(code, start, DRAG, &data)?;
    let reads = single(code, start, READ, &data)?;
    let tracking = single(code, start, TRACKING, &data)?[0];
    let map_seen = single(code, start, MAP_SEEN, &data).filter(|p| p[0] % 8 == 0)?[0];
    let readable = matches(code, start, READABLE);
    Some(Places {
        read: reads[1],
        frame: reads[0],
        tracking,
        map_seen,
        drag: drag.try_into().ok()?,
        readable_jump: if let [(at, _)] = readable[..] { Some(at + READABLE_JUMP) } else { None },
    })
}

/// A copy of this process' memory; None where it can't be read.
fn copy(at: usize, len: usize) -> Option<Vec<u8>> {
    let mut out = vec![0u8; len];
    let mut done = 0;
    // SAFETY: a buffer of that length; bad addresses make the call fail.
    let ok = unsafe { ReadProcessMemory(GetCurrentProcess(), at, out.as_mut_ptr(), len, &mut done) } != 0;
    (ok && done == len).then_some(out)
}

/// truekeys' places in the module loaded at `base`.
pub fn in_module(base: usize) -> Option<Places> {
    let head = copy(base, 0x1000)?;
    let int = |at: usize, n: usize| head.get(at..at + n).map(|b| b.iter().rev().fold(0usize, |v, b| v << 8 | usize::from(*b)));
    let pe = int(0x3C, 4)?;
    let sections = pe + 24 + int(pe + 20, 2)?;
    let (mut code, mut data) = (None, None::<Range<usize>>);
    for s in (0..int(pe + 6, 2)?).map(|i| sections + 40 * i) {
        let (size, start, flags) = (int(s + 8, 4)?, int(s + 12, 4)?, int(s + 36, 4)?);
        if flags & 0x2000_0000 != 0 && code.is_none() {
            code = Some((start, size));
        } else if flags & 0x8000_0000 != 0 {
            data = Some(data.map_or(start..start + size, |d| d.start.min(start)..d.end.max(start + size)));
        }
    }
    let (start, size) = code?;
    places(&copy(base + start, size)?, start, data?)
}

/// The modules loaded in this process.
pub fn modules() -> Vec<usize> {
    let mut all = vec![0usize; 1024];
    let mut needed = 0;
    // SAFETY: a buffer of the size given.
    if unsafe { K32EnumProcessModules(GetCurrentProcess(), all.as_mut_ptr(), (all.len() * 8) as u32, &mut needed) } == 0 {
        return Vec::new();
    }
    all.truncate(needed as usize / 8);
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Code made from the patterns, each place at the offset given.
    fn made(places: &[(&str, &[usize])]) -> Vec<u8> {
        let mut code = vec![0xCC; 7];
        for (pattern, at) in places {
            let mut at = at.iter();
            let mut skip = 0;
            for p in parts(pattern) {
                match p {
                    Part::Byte(b) => code.push(b),
                    Part::Place(more) => {
                        let end = 0x1000 + code.len() + 4 + more;
                        code.extend((*at.next().unwrap() as i32 - end as i32).to_le_bytes());
                        skip = 3;
                    }
                    Part::Any if skip > 0 => skip -= 1,
                    Part::Any => code.push(0x77),
                }
            }
            code.extend([0xCC; 5]);
        }
        code
    }

    const ALL: [(&str, &[usize]); 5] = [
        (READ, &[0x9000, 0x9100]),
        (DRAG, &[0x9010, 0x9014, 0x9018, 0x9020, 0x9024]),
        (MAP_SEEN, &[0x9030]),
        (TRACKING, &[0x9040]),
        (READABLE, &[0x9044]),
    ];

    #[test]
    fn places_are_read_out_of_the_code_wherever_it_is() {
        let code = made(&ALL);
        let p = places(&code, 0x1000, 0x9000..0xA000).unwrap();
        assert_eq!((p.frame, p.read, p.tracking, p.map_seen), (0x9000, 0x9100, 0x9040, 0x9030));
        assert_eq!(p.drag, [0x9010, 0x9014, 0x9018, 0x9020, 0x9024]);
        let jump = p.readable_jump.unwrap() - 0x1000;
        assert_eq!(code[jump..jump + 2], [0x74, 0x1A]);
        let mut other = vec![0x90; 1000];
        other.extend(made(&ALL[..4]));
        // The same code further on: its distances now lead elsewhere, all by as much.
        let q = places(&other, 0x1000, 0x9000..0xA000).unwrap();
        assert_eq!((q.frame, q.drag[0], q.readable_jump), (0x9000 + 1000, 0x9010 + 1000, None));
    }

    #[test]
    fn doubt_is_not_found() {
        assert_eq!(places(&made(&ALL[1..]), 0x1000, 0x9000..0xA000), None, "one missing");
        assert_eq!(places(&made(&ALL), 0x1000, 0xA000..0xB000), None, "outside the variables");
        let mut two = ALL.to_vec();
        two.push((TRACKING, &[0x9050]));
        assert_eq!(places(&made(&two), 0x1000, 0x9000..0xA000), None, "two that differ");
        two[5].1 = &[0x9040];
        assert!(places(&made(&two), 0x1000, 0x9000..0xA000).is_some(), "two that agree");
        assert_eq!(places(&[], 0x1000, 0..1), None);
    }

    #[test]
    fn modules_without_truekeys_have_none() {
        let all = modules();
        assert!(all.len() > 3);
        assert!(all.iter().all(|&m| in_module(m).is_none()));
    }
}
