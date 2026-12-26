//! Screens over the game that truekeys takes for walking around: the wardrobe, shops. The mouse gets
//! a pointer there. Pure, tested on its own.

/// Screens opening and closing make the game read nearly everything for a moment.
const SETTLE_MS: u64 = 200;

#[derive(Default)]
pub struct Panel {
    since: Option<u64>,
    pub at: (f32, f32),
}

impl Panel {
    /// `reads` = the game reads a list's keys and nothing of play. Returns whether such a screen is up.
    pub fn update(&mut self, reads: bool, now: u64) -> bool {
        if reads && self.since.is_none() {
            self.at = (0.25, 0.45); // the lists are on the left
        }
        self.since = reads.then(|| self.since.unwrap_or(now));
        self.since.is_some_and(|t| now.saturating_sub(t) >= SETTLE_MS)
    }

    /// Mouse counts, as pixels of a picture 1080 high; `speed` 1 = as they are.
    pub fn shift(&mut self, (dx, dy): (i32, i32), speed: f32, aspect: f32) {
        let to = |at: f32, d: i32, size: f32| (at + d as f32 * speed / size).clamp(0.0, 0.999);
        self.at = (to(self.at.0, dx, 1080.0 * aspect.max(0.1)), to(self.at.1, dy, 1080.0));
    }
}

/// The wheel: one row a notch, no two closer than `every` ms. What is turned meanwhile adds up to one
/// more at most.
#[derive(Default)]
pub struct Rows {
    turned: i32,
    next: u64,
}

impl Rows {
    /// `by`: 120 a notch, more than 0 = up. Returns the key to press: up?
    pub fn step(&mut self, by: i32, now: u64, every: u64) -> Option<bool> {
        if by.signum() * self.turned.signum() < 0 {
            self.turned = 0;
        }
        self.turned = self.turned.saturating_add(by).clamp(-120, 120);
        if now < self.next || self.turned.abs() < 120 {
            return None;
        }
        self.next = now + every;
        Some(std::mem::take(&mut self.turned) > 0)
    }
}

/// A tab clicked: the game's own next / previous tab key, until that one is on.
#[derive(Default)]
pub struct Tabs {
    want: Option<usize>,
    /// The tab and the list that were up at the last press, and when that was.
    pressed: Option<(usize, u64, u64)>,
}

/// The tab's list is changed by the game apart from the tab, for each press of the key: a press before
/// that has happened could be lost to it. Known to be enough without a look at the list.
const TAB_MS: u64 = 160;
/// The key down and up again.
const TAB_LEAST_MS: u64 = 80;

impl Tabs {
    /// `on` = the tab that is on now, `list` = which list is up (0: none). Returns the key to press: the next one (to the right)?
    pub fn step(&mut self, clicked: Option<usize>, on: Option<usize>, list: u64, now: u64) -> Option<bool> {
        if clicked.is_some() {
            (self.want, self.pressed) = (clicked, None);
        }
        let (Some(want), Some(on)) = (self.want, on) else { return None };
        if want == on {
            self.want = None;
            return None;
        }
        if let Some((from, old, at)) = self.pressed {
            let since = now.saturating_sub(at);
            if from == on && since > 700 {
                self.want = None; // no answer: left at that
                return None;
            }
            let there = list != 0 && list != old && since >= TAB_LEAST_MS;
            if from == on || !there && since < TAB_MS {
                return None;
            }
        }
        self.pressed = Some((on, list, now));
        Some(want > on)
    }
    pub fn busy(&self) -> bool {
        self.want.is_some()
    }
}

/// The smallest box the pointer is in. Boxes: x, y, width, height.
pub fn under(boxes: &[[f32; 4]], (x, y): (f32, f32)) -> Option<usize> {
    let has = |b: &[f32; 4]| x >= b[0] && x < b[0] + b[2] && y >= b[1] && y < b[1] + b[3];
    (0..boxes.len()).filter(|&i| has(&boxes[i])).min_by(|&a, &b| (boxes[a][2] * boxes[a][3]).total_cmp(&(boxes[b][2] * boxes[b][3])))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_counts_once_it_stays_and_the_pointer_keeps_to_the_picture() {
        let mut p = Panel::default();
        assert!(!p.update(true, 1000) && !p.update(false, 1100) && !p.update(true, 1200));
        assert!(p.update(true, 1400));
        p.shift((192, -108), 1.0, 16.0 / 9.0);
        assert!((p.at.0 - 0.35).abs() < 1e-4 && (p.at.1 - 0.35).abs() < 1e-4, "{:?}", p.at);
        assert!(p.update(true, 1500) && p.at.0 > 0.3, "stays where it is");
        p.shift((-9000, 9000), 1.0, 1.0);
        assert_eq!(p.at, (0.0, 0.999));
        assert!(!p.update(false, 1600));
    }

    #[test]
    fn the_wheel_goes_a_row_at_a_time() {
        let mut r = Rows::default();
        assert_eq!((r.step(120, 1000, 250), r.step(0, 1008, 250)), (Some(true), None));
        // A fast spin: one more, not all of them.
        assert!((0..10).all(|i| r.step(120, 1010 + i, 250).is_none()));
        assert_eq!((r.step(0, 1250, 250), r.step(0, 1600, 250)), (Some(true), None));
        // The other way counts at once; a fine wheel's small steps add up to a notch.
        assert_eq!((r.step(60, 1700, 250), r.step(-60, 1710, 250), r.step(-60, 1720, 250)), (None, None, Some(false)));
    }

    #[test]
    fn a_clicked_tab_is_reached_key_by_key() {
        let mut t = Tabs::default();
        assert_eq!(t.step(None, Some(0), 7, 1000), None);
        assert_eq!((t.step(Some(2), Some(0), 7, 1000), t.step(None, Some(0), 7, 1100)), (Some(true), None));
        assert_eq!((t.step(None, None, 7, 1150), t.step(None, Some(1), 7, 1200)), (None, Some(true)));
        assert_eq!((t.step(None, Some(2), 7, 1400), t.step(None, Some(2), 7, 9000)), (None, None));
        assert_eq!(t.step(Some(0), Some(2), 7, 9100), Some(false));
        assert_eq!((t.step(None, Some(2), 7, 9900), t.step(None, Some(1), 7, 9950)), (None, None), "no answer: given up");
        // As soon as the new list is up, but not while there is none.
        let mut t = Tabs::default();
        assert_eq!(t.step(Some(3), Some(0), 7, 1000), Some(true));
        assert_eq!((t.step(None, Some(1), 0, 1090), t.step(None, Some(1), 8, 1100)), (None, Some(true)));
        assert_eq!((t.step(None, Some(2), 9, 1150), t.step(None, Some(2), 9, 1185)), (None, Some(true)));
        assert!(t.busy() && t.step(None, Some(3), 9, 1200).is_none() && !t.busy());
        let mut t = Tabs::default();
        assert_eq!(t.step(Some(1), Some(1), 7, 9960), None);
    }

    #[test]
    fn the_smallest_box_under_the_pointer_counts() {
        let b = [[0.0, 0.0, 100.0, 100.0], [10.0, 10.0, 20.0, 20.0], [50.0, 50.0, 5.0, 5.0]];
        assert_eq!((under(&b, (15.0, 15.0)), under(&b, (40.0, 15.0)), under(&b, (100.0, 5.0))), (Some(1), Some(0), None));
    }
}
