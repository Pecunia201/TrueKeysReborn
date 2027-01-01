//! The phone's own steps from the mouse's movement: one at a time, and two for a diagonal. Pure.

/// The least time between two steps.
pub const GAP_MS: u64 = 120;
/// The second step comes this long after the first: once that one's press and its rest are over.
const SECOND_MS: u64 = 100;
const IDLE_MS: u64 = 120;
/// See [`Phone::post`].
const TURN_MS: u64 = 600;
const SOONEST_MS: u64 = 140;
/// What is left of a stroke of the hand after its first post: for this long it is no second one. A slow or long
/// one goes on for up to half a second (recorded); only a hand that is still moving after that scrolls on.
const STROKE_MS: u64 = 650;

pub type Move = (i32, i32);

pub struct Phone {
    sum: Move,
    last_move: u64,
    next: u64,
    second: Option<(Move, u64)>,
    /// The way the last step up or down went, and when, for [`Phone::post`].
    went: (i32, u64),
    /// How far the other way since.
    back: i32,
    /// When this stroke of the hand made its first post, for [`Phone::post`]; `None`: not yet.
    first: Option<u64>,
}

impl Phone {
    pub const fn new() -> Self {
        Self { sum: (0, 0), last_move: 0, next: 0, second: None, went: (0, 0), back: 0, first: None }
    }

    /// Movement in, the step out. `counts` = for one step, `whole` = the size of the step given.
    pub fn add(&mut self, (dx, dy): Move, now: u64, counts: i32, whole: i32, gap: u64) -> Option<Move> {
        if now.saturating_sub(self.last_move) >= IDLE_MS {
            self.sum = (0, 0);
        }
        self.last_move = now;
        if self.second.is_some() {
            return None; // finishing a diagonal
        }
        let limit = 2 * counts;
        self.sum = (self.sum.0.saturating_add(dx).clamp(-limit, limit), self.sum.1.saturating_add(dy).clamp(-limit, limit));
        let (x, y) = self.sum;
        let (ax, ay) = (x.abs(), y.abs());
        if now < self.next || ax.max(ay) < counts {
            return None;
        }
        self.sum = (0, 0);
        self.next = now + gap.max(GAP_MS);
        let (across, along) = ((x.signum() * whole, 0), (0, y.signum() * whole));
        let (first, other) = if ax >= ay { (across, along) } else { (along, across) };
        // Within 14 degrees of the diagonal: a sweep to one side that drifts stays one step.
        if ax.min(ay) * 5 >= ax.max(ay) * 3 {
            self.second = Some((other, now + SECOND_MS));
            self.next += gap.max(GAP_MS);
        }
        Some(first)
    }

    /// The same among big posts. The further the mouse went, the sooner comes the next ([`SOONEST_MS`]), and what
    /// was left over counts for it. For [`TURN_MS`] after one, movement the other way is only the mouse put back,
    /// unless it is far. One stroke of the hand is one post: only one that goes on past [`STROKE_MS`] makes more.
    pub fn post(&mut self, (dx, dy): Move, now: u64, counts: i32, whole: i32, gap: u64) -> Option<Move> {
        let since = now.saturating_sub(self.went.1);
        if now.saturating_sub(self.last_move) >= IDLE_MS {
            self.first = None;
        }
        if dy.signum() * self.went.0 < 0 && since < TURN_MS {
            (self.sum, self.last_move) = ((0, 0), now);
            self.back += dy.abs();
            // More than the hand's own recoil: another stroke.
            if self.back >= counts / 4 {
                self.first = None;
            }
            if self.back < 2 * counts {
                return None;
            }
            (self.sum, self.next) = ((0, dy.signum() * counts), now);
        } else if dy != 0 {
            self.back = 0;
        }
        if self.first.is_some_and(|at| now.saturating_sub(at) < STROKE_MS) {
            // Half a post of it counts, so that a slow hand loses nothing.
            let half = counts / 2;
            (self.sum, self.last_move) = ((0, self.sum.1.saturating_add(dy).clamp(-half, half)), now);
            return None;
        }
        let along = if now.saturating_sub(self.last_move) >= IDLE_MS { dy } else { self.sum.1.saturating_add(dy) };
        let far = (along.abs() - counts).clamp(0, counts) as u64;
        if self.went.0 != 0 && since >= gap - gap.saturating_sub(SOONEST_MS) * far / counts.max(1) as u64 {
            self.next = self.next.min(now);
        }
        let step = self.add((dx, dy), now, counts, whole, gap);
        if let Some((_, y)) = step.filter(|s| s.1 != 0) {
            (self.went, self.back) = ((y.signum(), now), 0);
            if self.first.is_none() {
                self.first = Some(now);
            } else if self.second.is_none() {
                self.sum.1 = y.signum() * (along.abs() - counts).clamp(0, counts / 2);
            }
        }
        step
    }

    /// The second step of a diagonal, once due.
    pub fn second(&mut self, now: u64) -> Option<Move> {
        let (m, _) = self.second.filter(|&(_, at)| now >= at)?;
        self.second = None;
        Some(m)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sweep(p: &mut Phone, d: Move, n: u64) -> Vec<Move> {
        (0..n).filter_map(|i| p.second(1000 + i * 8).or_else(|| p.add(d, 1000 + i * 8, 80, 100, GAP_MS))).collect()
    }

    #[test]
    fn straight_sweeps_step_one_way_at_truekeys_pace() {
        assert_eq!(sweep(&mut Phone::new(), (20, 0), 10), [(100, 0)]);
        assert_eq!(sweep(&mut Phone::new(), (-20, 8), 10), [(-100, 0)]);
        assert_eq!(sweep(&mut Phone::new(), (3, -20), 40), [(0, -100); 3]);
    }

    #[test]
    fn big_pictures_take_more_movement_and_time() {
        // 0.8 s of a fast sweep: 7 steps as a rule, 4 there.
        let n = |counts, gap| { let mut p = Phone::new(); (0..100).filter(|i| p.add((0, 20), 1000 + i * 8, counts, 100, gap).is_some()).count() };
        assert_eq!((n(80, GAP_MS), n(120, 200)), (7, 4));
    }

    #[test]
    fn among_posts_there_is_no_way_back_for_a_moment() {
        let mut p = Phone::new();
        let mut go = |d: Move, n: u64, from: u64| (0..n).filter_map(|i| p.post(d, from + i * 8, 120, 100, 200)).collect::<Vec<_>>();
        assert_eq!(go((0, 20), 6, 1000), [(0, 100)]);
        assert!(go((1, -6), 39, 1060).is_empty(), "the mouse put back");
        assert_eq!(go((0, 20), 6, 1390), [(0, 100)], "and on at once");
        assert_eq!(go((0, -20), 6, 2050), [(0, -100)], "later up as easily as down");
        assert!(go((0, 20), 11, 2100).is_empty(), "the same the other way");
        assert_eq!(go((0, 20), 1, 2188), [(0, 100)], "but far enough it is meant");
    }

    #[test]
    fn among_posts_the_faster_the_mouse_the_sooner_the_next() {
        // Two seconds of it, a frame each 8 ms: the first at once, more only for a hand that goes on.
        let n = |dy| { let mut p = Phone::new(); (0..250).filter(|i| p.post((0, dy), 1000 + i * 8, 120, 100, 200).is_some()).count() };
        assert_eq!((n(2), n(4), n(20)), (3, 6, 10));
    }

    #[test]
    fn among_posts_one_stroke_of_the_hand_is_one() {
        for way in [-1, 1] {
            let mut p = Phone::new();
            let mut go = |dy: i32, n: u64, from: u64| (0..n).filter_map(|i| p.post((0, way * dy), from + i * 16, 120, 100, 200)).collect::<Vec<_>>();
            assert_eq!(go(50, 16, 1000), [(0, way * 100)], "a fast long one: 800 counts in a quarter of a second");
            assert_eq!(go(50, 16, 1400), [(0, way * 100)], "the next, the mouse lifted between");
            assert!(go(-20, 11, 1660).is_empty(), "put back on the table");
            assert_eq!(go(50, 10, 1850), [(0, way * 100)], "and the next at once");
            assert_eq!(go(25, 20, 2500), [(0, way * 100)], "a slower one, a third of a second");
            // Recorded: one move, its second post came 400 ms after the first.
            assert_eq!(go(18, 36, 3000), [(0, way * 100)], "a long one, over half a second");
            assert!(go(50, 75, 4000).len() > 2, "a sweep that goes on for 1.2 s scrolls on");
        }
    }

    #[test]
    fn a_diagonal_is_two_steps() {
        assert_eq!(sweep(&mut Phone::new(), (20, 16), 18), [(100, 0), (0, 100)]);
        assert_eq!(sweep(&mut Phone::new(), (-14, -20), 20), [(0, -100), (-100, 0)]);
    }

    #[test]
    fn the_second_step_waits_for_its_time() {
        let mut p = Phone::new();
        assert_eq!(p.add((90, 90), 1000, 80, 100, GAP_MS), Some((100, 0)));
        assert_eq!((p.second(1060), p.second(1100), p.second(1101)), (None, Some((0, 100)), None));
    }
}
