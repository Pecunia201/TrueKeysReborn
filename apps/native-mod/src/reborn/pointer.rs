//! An unseen pointer over the phone's items: the mouse moves it, the nearest item is picked.
//! Distances are in items, so apps and messages of any size take the same movement. Pure.

/// The mouse rested this long: what comes is another movement ([`Choice::Beyond`]). The pointer stays where it is, as the
/// desktop's does: what is aimed at by eye is reached by the same way each time.
const IDLE_MS: u64 = 260;
/// So far (in items) the pointer goes into a wide item over a grid, and is there as it comes.
const WIDE_DEEP: f32 = 0.9;
/// On it a way to a side counts so many times, slow (first) and fast (second: the app at that side is meant); and at
/// which speeds (items in a second).
const ASIDE: [f32; 2] = [1.0, 2.0];
const ASIDE_SPEED: [f32; 2] = [5.0, 15.0];
/// And for this long after, if it goes on that way: a hand often goes down first, and only then aside.
const ASIDE_MS: u64 = 150;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Item {
    /// Middle and size, any unit.
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Choice {
    Keep,
    Pick(usize),
    /// Pushed on from the last item, by a movement that began on it: there may be more that way
    /// (another page, a list not wholly built), for the phone's own keys to find.
    Beyond(i32, i32),
}

#[derive(Default)]
pub struct Pointer {
    /// From the middle of the picked item, in items: a list that scrolls takes the pointer along,
    /// or it would run on under it. (From the first item, while none is known.)
    off: Option<(f32, f32)>,
    last_move: u64,
    /// The item this movement began on has not been left yet.
    began_here: bool,
    /// Items in a second.
    speed: f32,
    /// When a wide item was left.
    aside: u64,
}

/// The distance from one item to the next: the smallest step between middles, else its size.
fn pitch(mut middles: Vec<f32>, size: f32) -> f32 {
    middles.sort_by(f32::total_cmp);
    let least = (size * 0.4).max(1.0);
    middles.windows(2).map(|w| w[1] - w[0]).filter(|d| *d > least).fold(f32::INFINITY, f32::min).min(size * 4.0).max(least)
}

/// The same across, among items beside each other only: one wide item above a grid is in no column.
fn pitch_across(items: &[Item], w: f32, h: f32) -> f32 {
    let least = (w * 0.4).max(1.0);
    let mut best = f32::INFINITY;
    for a in items {
        for b in items {
            if (a.y - b.y).abs() < h * 0.5 && b.x - a.x > least {
                best = best.min(b.x - a.x);
            }
        }
    }
    best.min(w * 4.0)
}

impl Pointer {
    pub fn reset(&mut self) {
        self.off = None;
    }

    /// Back to the middle of its row: a notch of the wheel is a whole one from there.
    pub fn level(&mut self) {
        if let Some(off) = &mut self.off {
            off.1 = 0.0;
        }
    }

    /// `current` = the picked item, if known. `counts` = mouse movement from one item to the next.
    pub fn step(&mut self, items: &[Item], current: Option<usize>, (dx, dy): (i32, i32), now: u64, counts: i32) -> Choice {
        let since = now.saturating_sub(self.last_move);
        let idle = since >= IDLE_MS;
        self.last_move = now;
        let per = counts.max(1) as f32;
        // The clock goes in steps of 16 ms.
        let speed = (dx as f32).hypot(dy as f32) / per * 1000.0 / if idle { 40.0 } else { since.clamp(16, 50) as f32 };
        self.speed = if idle { speed } else { (self.speed + speed) / 2.0 };
        if items.is_empty() {
            return Choice::Keep;
        }
        let (w, h) = (items.iter().map(|i| i.w).fold(f32::INFINITY, f32::min), items.iter().map(|i| i.h).fold(f32::INFINITY, f32::min));
        let (px, py) = (pitch_across(items, w, h), pitch(items.iter().map(|i| i.y).collect(), h));
        let ends = |f: fn(&Item) -> f32| (items.iter().map(f).fold(f32::INFINITY, f32::min), items.iter().map(f).fold(f32::NEG_INFINITY, f32::max));
        let ((x0, x1), (y0, y1)) = (ends(|i| i.x), ends(|i| i.y));
        if idle || self.off.is_none() {
            self.off = Some(self.off.unwrap_or_default());
            self.began_here = true;
        }
        let (ox, mut oy) = self.off.unwrap_or_default();
        // No item known (messages just opened): from the topmost, leftmost one.
        let first = (0..items.len()).min_by(|&a, &b| items[a].y.total_cmp(&items[b].y).then(items[a].x.total_cmp(&items[b].x))).unwrap_or(0);
        let from = current.map_or((items[first].x, items[first].y), |c| (items[c].x, items[c].y));
        // Over a grid, an item as wide as several columns: the pointer is as free on it as elsewhere, and comes out where
        // it is.
        let wide = |i: usize| items.len() > 1 && i == first && items[i].w > px * 1.5;
        // Nor how far up: it goes no further than that, and is soon back among the others.
        let edge = 0.45;
        let top = &items[first];
        let highest = if wide(first) { top.y + top.h / 2.0 - WIDE_DEEP * py } else { y0 - edge * py };
        let (mut across, mut along) = (dx as f32 / per, dy as f32 / per);
        let fast = ((self.speed - ASIDE_SPEED[0]) / (ASIDE_SPEED[1] - ASIDE_SPEED[0])).clamp(0.0, 1.0);
        let gain = ASIDE[0] + fast * (ASIDE[1] - ASIDE[0]);
        if current.is_some_and(wide) {
            // Each movement has the same way down, whatever came of the last one.
            if idle {
                oy = (highest - from.1) / py;
            }
            let to = ox + across * gain;
            let most = ((x1 - x0) / 2.0 / px + edge).max(0.0);
            // At a side already, and on that way: to the app there.
            if dy * 3 >= -dx.abs() {
                along += (to.abs() - most).max(0.0) / gain;
            }
            across = to.clamp(-most, most) - ox;
        } else if !idle && now.saturating_sub(self.aside) < ASIDE_MS && across.abs() > along.abs() * 0.7 {
            across *= gain;
        }
        let (x, y) = (from.0 + (ox + across) * px, from.1 + (oy + along) * py);
        // No further than just past the ends: turning round answers at once.
        let clamped = (x.clamp(x0 - edge * px, x1 + edge * px), y.clamp(highest.min(y1), y1 + edge * py));
        let off = |to: (f32, f32)| Some(((clamped.0 - to.0) / px, (clamped.1 - to.1) / py));
        self.off = off(from);
        // No item known: the first one takes a real movement.
        if current.is_none() && self.off.is_some_and(|(x, y)| x.hypot(y) < 0.3) {
            return Choice::Keep;
        }
        // From an item's edges, not its middle, or a big one is hard to reach and to leave; between
        // two as near, the nearer middle.
        let gap = |to: f32, size: f32, at: f32, unit: f32| (((to - at).abs() - size / 2.0).max(0.0) / unit, (to - at) / unit);
        let far = |i: &Item| {
            let ((ex, mx), (ey, my)) = (gap(i.x, i.w, clamped.0, px), gap(i.y, i.h, clamped.1, py));
            ex.hypot(ey) + 0.02 * mx.hypot(my)
        };
        let best = (0..items.len()).min_by(|&a, &b| far(&items[a]).total_cmp(&far(&items[b]))).unwrap_or(0);
        if current != Some(best) {
            self.began_here = false;
            if current.is_some_and(wide) {
                self.aside = now;
            }
            self.off = if wide(best) { Some(((clamped.0 - top.x) / px, (highest - top.y) / py)) } else { off((items[best].x, items[best].y)) };
            return Choice::Pick(best);
        }
        if self.began_here && (x, y) != clamped {
            return Choice::Beyond(if x == clamped.0 { 0 } else { dx }, if y == clamped.1 { 0 } else { dy });
        }
        Choice::Keep
    }
}

/// A list in one column (messages): one row at a time, no faster than `gap` ms a row.
#[derive(Default)]
pub struct Rows {
    sum: (i32, i32),
    last_move: u64,
    next: u64,
    /// The way it runs on by itself, the mouse resting at that end of the list (0: it doesn't), and
    /// how far the mouse has gone back.
    hold: i32,
    back: i32,
    /// This movement has made no step yet.
    pub fresh: bool,
}

/// Going back this far leaves the edge; less is a hand at rest.
pub const BACK: i32 = 20;

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum RowStep {
    No,
    /// -1 up, 1 down.
    Row(i32),
    /// To a side, -1 or 1.
    Side(i32),
}

impl Rows {
    /// Runs on that way from now, until the mouse goes back.
    pub fn hold(&mut self, way: i32) {
        (self.hold, self.back) = (way, 0);
    }
    pub fn release(&mut self) {
        (self.hold, self.back, self.sum) = (0, 0, (0, 0));
    }
    /// When the row after the one at `now` may come: `gap` after that one was due, so that whole frames
    /// don't add up to a slower or uneven pace.
    fn after(due: u64, now: u64, gap: u64) -> u64 {
        if now.saturating_sub(due) < gap { due + gap } else { now + gap }
    }
    pub fn held(&self) -> bool {
        self.hold != 0
    }
    /// The next row while it runs on, at the pace of a sweep by hand.
    pub fn rest(&mut self, now: u64, gap: u64) -> RowStep {
        if self.hold == 0 || now < self.next {
            return RowStep::No;
        }
        self.next = Self::after(self.next, now, gap);
        RowStep::Row(self.hold)
    }

    /// `counts` = mouse movement for one row.
    pub fn step(&mut self, (dx, dy): (i32, i32), now: u64, counts: i32, gap: u64) -> RowStep {
        if now.saturating_sub(self.last_move) >= IDLE_MS {
            (self.sum, self.back, self.fresh) = ((0, 0), 0, true);
        }
        self.last_move = now;
        if self.hold != 0 && dy != 0 {
            self.back = if dy.signum() == self.hold { 0 } else { self.back + dy.abs() };
            if self.back >= BACK {
                self.release();
            } else {
                // Moving on that way changes nothing: one pace, whether the mouse moves or rests.
                return self.rest(now, gap);
            }
        }
        // Turning round answers at once.
        let add = |sum: i32, d: i32, most: i32| (if sum.signum() * d.signum() < 0 { d } else { sum.saturating_add(d) }).clamp(-most, most);
        // At most one row waits, so a flick doesn't run on.
        self.sum = (add(self.sum.0, dx, 2 * SIDE), add(self.sum.1, dy, 2 * counts));
        let (x, y) = self.sum;
        if now < self.next {
            return RowStep::No;
        }
        if x.abs() >= SIDE && x.abs() > 2 * y.abs() {
            self.sum = (0, 0);
            self.next = now + 2 * gap;
            self.hold = 0;
            return RowStep::Side(x.signum());
        }
        if y.abs() < counts {
            return RowStep::No;
        }
        self.sum = (0, y - y.signum() * counts);
        self.next = Self::after(self.next, now, gap);
        RowStep::Row(y.signum())
    }
}
/// Movement for a step to a side in such a list.
const SIDE: i32 = 80;

#[cfg(test)]
mod tests {
    use super::*;

    /// 3 across, 4 down.
    fn apps() -> Vec<Item> {
        (0..12).map(|i| Item { x: 1500.0 + 100.0 * (i % 3) as f32, y: 500.0 + 120.0 * (i / 3) as f32, w: 80.0, h: 90.0 }).collect()
    }
    fn go(p: &mut Pointer, items: &[Item], cur: &mut usize, d: (i32, i32), n: u64, from: u64) -> Vec<Choice> {
        (0..n)
            .map(|i| {
                let c = p.step(items, Some(*cur), d, from + i * 16, 60);
                if let Choice::Pick(b) = c {
                    *cur = b;
                }
                c
            })
            .filter(|c| *c != Choice::Keep)
            .collect()
    }

    #[test]
    fn one_quick_movement_crosses_any_number_of_apps_at_once() {
        let (mut p, mut cur) = (Pointer::default(), 0);
        assert_eq!(go(&mut p, &apps(), &mut cur, (120, 180), 1, 1000), [Choice::Pick(11)]);
        assert_eq!(go(&mut p, &apps(), &mut cur, (-60, 0), 1, 1016), [Choice::Pick(10)]);
    }

    #[test]
    fn a_long_flick_stops_at_the_last_app_and_a_new_push_goes_beyond() {
        let (mut p, mut cur) = (Pointer::default(), 0);
        assert_eq!(go(&mut p, &apps(), &mut cur, (40, 0), 20, 1000), [Choice::Pick(1), Choice::Pick(2)]);
        assert_eq!(go(&mut p, &apps(), &mut cur, (40, 0), 2, 2000), [Choice::Beyond(40, 0); 2]);
        assert_eq!(cur, 2);
    }

    #[test]
    fn it_stays_where_the_mouse_left_it() {
        // Small movements with rests add up, and the same way back is the same app.
        let (mut p, mut cur) = (Pointer::default(), 4);
        for i in 0..5 {
            go(&mut p, &apps(), &mut cur, (12, 0), 1, 1000 + 400 * i);
        }
        assert_eq!(cur, 5);
        for i in 0..5 {
            go(&mut p, &apps(), &mut cur, (-12, 0), 1, 9000 + 400 * i);
        }
        assert_eq!(cur, 4);
        // A notch is a row wherever in the item it was.
        go(&mut p, &apps(), &mut cur, (0, 25), 1, 20_000);
        p.level();
        go(&mut p, &apps(), &mut cur, (0, 60), 1, 20_016);
        assert_eq!(cur, 7);
    }

    #[test]
    fn messages_go_up_and_down_whatever_the_mouse_does_sideways() {
        let rows: Vec<Item> = (0..6).map(|i| Item { x: 1600.0, y: 400.0 + 70.0 * i as f32, w: 300.0, h: 64.0 }).collect();
        let (mut p, mut cur) = (Pointer::default(), 0);
        go(&mut p, &rows, &mut cur, (25, 60), 3, 1000);
        assert_eq!(cur, 3);
    }

    #[test]
    fn with_no_known_item_it_starts_at_the_first() {
        let mut p = Pointer::default();
        assert_eq!(p.step(&apps(), None, (2, 2), 1000, 60), Choice::Keep);
        assert_eq!(p.step(&apps(), None, (20, 10), 1016, 60), Choice::Pick(0));
        assert_eq!(p.step(&apps(), Some(0), (0, 60), 1032, 60), Choice::Pick(3));
    }

    /// The phone's home screen: a wide button over a grid of four columns.
    fn home() -> Vec<Item> {
        let mut v = vec![Item { x: 256.0, y: 188.0, w: 455.0, h: 163.0 }];
        v.extend((0..14).map(|i| Item { x: 100.0 + 104.0 * (i % 4) as f32, y: 374.0 + 116.0 * (i / 4) as f32, w: 85.0, h: 96.0 }));
        v
    }

    #[test]
    fn on_the_wide_button_the_pointer_stays_where_it_is() {
        for column in 1..=4 {
            for from in [1100, 3000] {
                let (mut p, mut cur) = (Pointer::default(), column);
                go(&mut p, &home(), &mut cur, (0, -20), 5, 1000);
                assert_eq!(cur, 0, "up from column {column}");
                go(&mut p, &home(), &mut cur, (0, 18), 6, from);
                assert_eq!(cur, column, "and down again, at {from}");
            }
        }
        // Moved along on it, slowly, and after a rest too: as far as the mouse went.
        let (mut p, mut cur) = (Pointer::default(), 4);
        go(&mut p, &home(), &mut cur, (0, -20), 5, 1000);
        go(&mut p, &home(), &mut cur, (-3, 0), 40, 3000);
        assert_eq!(cur, 0);
        go(&mut p, &home(), &mut cur, (0, 18), 6, 5000);
        assert_eq!(cur, 2);
    }

    #[test]
    fn far_up_on_the_wide_button_a_short_way_is_back() {
        let (mut p, mut cur) = (Pointer::default(), 3);
        go(&mut p, &home(), &mut cur, (0, -50), 10, 1000);
        assert_eq!(cur, 0);
        go(&mut p, &home(), &mut cur, (3, 20), 1, 3000);
        assert_eq!(cur, 0, "a hand at rest stays on it");
        go(&mut p, &home(), &mut cur, (3, 20), 4, 3016);
        assert_eq!(cur, 3);
    }

    /// From the wide button, a movement of `d` every `ms`; the first app picked and the last.
    fn leave(d: &[(i32, i32)], ms: u64) -> (usize, usize) {
        let (mut p, mut cur, mut first) = (Pointer::default(), 2, 0);
        go(&mut p, &home(), &mut cur, (0, -50), 6, 1000);
        for (i, &d) in d.iter().enumerate() {
            if let Choice::Pick(b) = p.step(&home(), Some(cur), d, 3000 + i as u64 * ms, 60) {
                cur = b;
                first = if first == 0 { b } else { first };
            }
        }
        (first, cur)
    }

    #[test]
    fn from_the_wide_button_slow_is_the_app_below_and_fast_the_next_or_the_far_one() {
        for (side, next, far) in [(-1, 1, 1), (1, 3, 4)] {
            assert_eq!(leave(&[(3 * side, 8); 10], 40).0, 2, "slow");
            assert_eq!(leave(&[(12 * side, 32); 3], 40), (next, next), "the same way, fast");
            assert_eq!(leave(&[(40 * side, 4); 7], 40), (far, far), "nearly level");
            assert_eq!(leave(&[(40 * side, 0); 7], 40), (far, far), "level");
            // Down first, then aside.
            assert_eq!(leave(&[(0, 35), (2 * side, 36), (15 * side, 6), (15 * side, 0)], 40).1, next, "round a corner");
        }
    }

    #[test]
    fn half_a_movement_on_the_wide_button_is_forgotten_after_a_rest() {
        let (mut p, mut cur) = (Pointer::default(), 3);
        go(&mut p, &home(), &mut cur, (0, -50), 6, 1000);
        go(&mut p, &home(), &mut cur, (0, 20), 3, 3000);
        assert_eq!(cur, 0);
        assert_eq!(go(&mut p, &home(), &mut cur, (-20, 8), 12, 5000).last(), Some(&Choice::Pick(1)));
    }

    #[test]
    fn across_the_home_grid_one_app_is_one_step() {
        let (mut p, mut cur) = (Pointer::default(), 1);
        assert_eq!(go(&mut p, &home(), &mut cur, (60, 0), 3, 1000), [Choice::Pick(2), Choice::Pick(3), Choice::Pick(4)]);
    }

    #[test]
    fn rows_go_one_at_a_time_at_their_pace() {
        // A fast sweep, a frame each 33 ms for a second: one row in two or three frames, never two at once.
        let mut r = Rows::default();
        let n = (0..30).filter(|i| r.step((5, 90), 1000 + i * 33, 45, 65) == RowStep::Row(1)).count();
        assert_eq!(n, 15);
        // A slow one goes by the distance.
        let mut r = Rows::default();
        let n = (0..30).filter(|i| r.step((0, -9), 1000 + i * 33, 45, 65) == RowStep::Row(-1)).count();
        assert_eq!(n, 6);
        // A small twitch does nothing; back the other way answers at once.
        let mut r = Rows::default();
        assert_eq!(r.step((0, 30), 1000, 45, 65), RowStep::No);
        assert_eq!(r.step((0, -45), 1033, 45, 65), RowStep::Row(-1));
        assert_eq!(Rows::default().step((90, 10), 1000, 45, 65), RowStep::Side(1));
    }

    #[test]
    fn a_held_list_runs_on_at_the_same_pace_until_the_mouse_goes_back() {
        // Frames of 33 ms: two for a row, by hand, resting and moving on alike.
        let mut r = Rows::default();
        let rows = |r: &mut Rows, d: (i32, i32), from: u64| (0..30).filter(|i| (if d == (0, 0) { r.rest(from + i * 33, 65) } else { r.step(d, from + i * 33, 45, 65) }) == RowStep::Row(1)).count();
        assert!((15..=16).contains(&rows(&mut r, (0, 90), 1000)));
        r.hold(1);
        assert!((15..=16).contains(&rows(&mut r, (0, 0), 1990)));
        assert!((15..=16).contains(&rows(&mut r, (0, 3), 2980)));
        assert!((15..=16).contains(&rows(&mut r, (0, 90), 3970)));
        // A hand at rest is not a way back; a real one is.
        r.step((0, -4), 5000, 45, 65);
        r.step((1, -4), 5400, 45, 65);
        assert!(r.held());
        assert_eq!((r.step((0, -25), 5430, 45, 65), r.held()), (RowStep::No, false));
        assert_eq!(r.rest(8000, 65), RowStep::No);
    }

    #[test]
    fn slow_frames_lose_no_movement() {
        let (mut p, mut cur) = (Pointer::default(), 0);
        for i in 0..8 {
            if let Choice::Pick(b) = p.step(&apps(), Some(cur), (0, 25), 1000 + 200 * i, 60) {
                cur = b;
            }
        }
        assert_eq!(cur, 9);
    }

    #[test]
    fn a_list_that_scrolls_under_the_pointer_does_not_run_on() {
        let rows = |up: f32| (0..8).map(|i| Item { x: 1600.0, y: 400.0 + 70.0 * i as f32 - up, w: 300.0, h: 64.0 }).collect::<Vec<_>>();
        let mut p = Pointer::default();
        assert_eq!(p.step(&rows(0.0), Some(5), (0, 40), 1000, 60), Choice::Pick(6));
        // The game brought row 6 up by two rows.
        assert_eq!(p.step(&rows(140.0), Some(6), (0, 2), 1016, 60), Choice::Keep);
    }
}
