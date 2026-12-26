//! Apps on the phone. truekeys turns mouse movement into one step at a time, the longer way only;
//! here the movement is made into whole steps for it, so that a diagonal becomes two. Pure.

/// truekeys' own time between two steps: the least `gap`.
pub const GAP_MS: u64 = 120;
/// The second step's movement comes this long after the first: later than truekeys' next look
/// (33 ms), sooner than it forgets it.
const SECOND_MS: u64 = 60;
const IDLE_MS: u64 = 120;

pub type Move = (i32, i32);

#[derive(Default)]
pub struct Phone {
    sum: Move,
    last_move: u64,
    next: u64,
    second: Option<(Move, u64)>,
}

impl Phone {
    /// Movement in, the movement truekeys gets out. `counts` = for one step, `whole` = what
    /// truekeys surely takes as one.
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
        assert_eq!(sweep(&mut Phone::default(), (20, 0), 10), [(100, 0)]);
        assert_eq!(sweep(&mut Phone::default(), (-20, 8), 10), [(-100, 0)]);
        assert_eq!(sweep(&mut Phone::default(), (3, -20), 40), [(0, -100); 3]);
    }

    #[test]
    fn big_pictures_take_more_movement_and_time() {
        // 0.8 s of a fast sweep: 7 steps as a rule, 4 there.
        let n = |counts, gap| { let mut p = Phone::default(); (0..100).filter(|i| p.add((0, 20), 1000 + i * 8, counts, 100, gap).is_some()).count() };
        assert_eq!((n(80, GAP_MS), n(120, 200)), (7, 4));
    }

    #[test]
    fn a_diagonal_is_two_steps() {
        assert_eq!(sweep(&mut Phone::default(), (20, 16), 14), [(100, 0), (0, 100)]);
        assert_eq!(sweep(&mut Phone::default(), (-14, -20), 14), [(0, -100), (-100, 0)]);
    }

    #[test]
    fn the_second_step_waits_for_its_time() {
        let mut p = Phone::default();
        assert_eq!(p.add((90, 90), 1000, 80, 100, GAP_MS), Some((100, 0)));
        assert_eq!((p.second(1030), p.second(1060), p.second(1061)), (None, Some((0, 100)), None));
    }
}
