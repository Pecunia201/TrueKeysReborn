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
    pressed: Option<Pressed>,
    /// For the log: when the tab was clicked, the keys pressed for it, and how many of them had to wait
    /// the full time.
    since: u64,
    keys: u32,
    waited: u32,
}

/// The last key: the tab and the list that were up, when, and the picture in which its tab was seen on
/// and the one in which it was let go.
struct Pressed {
    from: usize,
    list: u64,
    at: u64,
    seen: Option<u64>,
    up: Option<u64>,
}

/// What to do with the keys for the tabs.
#[derive(Debug, PartialEq)]
pub enum TabKey {
    /// The next one (to the right)?
    Press(bool),
    Release,
    /// There: keys, how many waited the full time, milliseconds.
    There(u32, u32, u64),
}

/// The tab's list is changed by the game apart from the tab, for each press of the key: a press before
/// that has happened could be lost to it. Known to be enough without a look at the list.
const TAB_MS: u64 = 160;

impl Tabs {
    /// `on` = the tab that is on now, `list` = which list is up (0: none), `picture` = the game's pictures
    /// so far. The key goes down, up once the game has answered, and down again as soon as the list is
    /// there and the game has had pictures enough to see it up.
    pub fn step(&mut self, clicked: Option<usize>, on: Option<usize>, list: u64, picture: u64, now: u64) -> Option<TabKey> {
        if clicked.is_some() {
            (self.want, self.since, self.keys, self.waited) = (clicked, now, 0, 0);
        }
        let (Some(want), Some(on)) = (self.want, on) else { return None };
        if let Some(p) = &mut self.pressed {
            let since = now.saturating_sub(p.at);
            if p.from == on {
                if since > 700 {
                    (self.want, self.pressed) = (None, None); // no answer: left at that
                }
                return None;
            }
            let seen = *p.seen.get_or_insert(picture);
            let Some(up) = p.up else {
                if picture == seen {
                    return None;
                }
                p.up = Some(picture);
                return Some(TabKey::Release);
            };
            let there = list != 0 && list != p.list;
            if picture < up + 2 || !there && since < TAB_MS {
                return None;
            }
            self.waited += u32::from(!there);
            self.pressed = None;
        }
        if want == on {
            self.want = None;
            return (self.keys > 0).then(|| TabKey::There(self.keys, self.waited, now.saturating_sub(self.since)));
        }
        self.pressed = Some(Pressed { from: on, list, at: now, seen: None, up: None });
        self.keys += 1;
        Some(TabKey::Press(want > on))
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
        use TabKey::*;
        let mut t = Tabs::default();
        assert_eq!(t.step(None, Some(0), 7, 0, 1000), None);
        assert_eq!(t.step(Some(1), Some(1), 7, 0, 1000), None, "on already");
        // Down; answered: held one picture more, up, down again once the list is there and two are drawn.
        assert_eq!(t.step(Some(2), Some(0), 7, 10, 1000), Some(Press(true)));
        assert_eq!((t.step(None, Some(0), 7, 11, 1016), t.step(None, None, 0, 11, 1020)), (None, None));
        assert_eq!((t.step(None, Some(1), 7, 12, 1033), t.step(None, Some(1), 7, 12, 1040)), (None, None));
        assert_eq!((t.step(None, Some(1), 8, 13, 1050), t.step(None, Some(1), 8, 14, 1066)), (Some(Release), None));
        assert_eq!(t.step(None, Some(1), 8, 15, 1083), Some(Press(true)));
        // No list yet: waits for it. The list as before: waits the full time.
        assert_eq!((t.step(None, Some(2), 0, 16, 1100), t.step(None, Some(2), 0, 17, 1116)), (None, Some(Release)));
        assert_eq!((t.step(None, Some(2), 0, 25, 1200), t.busy()), (None, true));
        assert_eq!((t.step(None, Some(2), 0, 30, 1243), t.busy()), (Some(There(2, 1, 243)), false));
        // Another tab clicked on the way: not before the key that is down has done its work.
        assert_eq!(t.step(Some(5), Some(2), 7, 40, 2000), Some(Press(true)));
        assert_eq!((t.step(Some(1), Some(3), 8, 41, 2016), t.step(None, Some(3), 8, 42, 2033)), (None, Some(Release)));
        assert_eq!((t.step(None, Some(3), 8, 43, 2050), t.step(None, Some(3), 8, 44, 2066)), (None, Some(Press(false))));
        // No answer: given up, and the next click works.
        assert_eq!((t.step(None, Some(3), 8, 90, 2767), t.busy()), (None, false));
        assert_eq!(t.step(Some(4), Some(3), 8, 91, 2800), Some(Press(true)));
    }
    #[test]
    fn the_smallest_box_under_the_pointer_counts() {
        let b = [[0.0, 0.0, 100.0, 100.0], [10.0, 10.0, 20.0, 20.0], [50.0, 50.0, 5.0, 5.0]];
        assert_eq!((under(&b, (15.0, 15.0)), under(&b, (40.0, 15.0)), under(&b, (100.0, 5.0))), (Some(1), Some(0), None));
    }
}
