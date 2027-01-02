//! Mouse movement -> steps. Pure, tested on its own.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    /// The radio menu: sideways through the stations, up / down through its tabs.
    Radio,
    /// The character picker: one step per flick, however long, as there are few characters.
    Switch,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step {
    Left,
    Right,
    Up,
    Down,
}

/// Counts for one step.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Counts {
    radio: i32,
    tabs: i32,
    switch: i32,
}

const COUNTS: Counts = Counts { radio: 120, tabs: 150, switch: 85 };
const STATION_GAP_MS: u64 = 160;
const TAB_GAP_MS: u64 = 300;
const IDLE_MS: u64 = 150;
/// The hand springs back after a flick: so soon after it, the other way takes this many times as much.
const SPRING_MS: u64 = 300;
const SPRING: i32 = 3;

pub struct Steps {
    x: i32,
    y: i32,
    last_move: u64,
    /// When the next step may come.
    next: u64,
    /// Switch: the direction already stepped in during this flick.
    done: i32,
    /// Switch: when the mouse last went that way.
    went: u64,
}

fn add(sum: i32, d: i32, limit: i32) -> i32 {
    // Turned round: count from here.
    let sum = if sum.signum() == -d.signum() { 0 } else { sum };
    sum.saturating_add(d).clamp(-limit, limit)
}

impl Steps {
    pub const fn new() -> Self {
        Self { x: 0, y: 0, last_move: 0, next: 0, done: 0, went: 0 }
    }

    pub fn add(&mut self, mode: Mode, dx: i32, dy: i32, now: u64) -> Option<Step> {
        self.add_by(mode, dx, dy, now, COUNTS)
    }

    fn add_by(&mut self, mode: Mode, dx: i32, dy: i32, now: u64, c: Counts) -> Option<Step> {
        if (dx, dy) == (0, 0) {
            return None;
        }
        if now.saturating_sub(self.last_move) >= IDLE_MS {
            (self.x, self.y) = (0, 0);
            if now.saturating_sub(self.went) >= SPRING_MS {
                self.done = 0;
            }
        }
        self.last_move = now;
        if self.done != 0 && dx.signum() == self.done {
            // Another flick the same way, after a rest.
            if now.saturating_sub(self.went) >= IDLE_MS {
                self.done = 0;
            }
            self.went = now;
        }
        let (cx, cy) = (if mode == Mode::Radio { c.radio } else { c.switch }, c.tabs);
        // Far above a step, so that a long slanted sweep keeps its direction.
        self.x = add(self.x, dx, 50 * cx);
        self.y = add(self.y, dy, 50 * cy);
        // The way the mouse mostly goes: a slanted sweep doesn't do both.
        let sideways = i64::from(self.x.abs()) * i64::from(cy) >= i64::from(self.y.abs()) * i64::from(cx);
        if mode == Mode::Switch {
            let dir = self.x.signum();
            let back = self.done == -dir && now.saturating_sub(self.went) < SPRING_MS;
            if self.x.abs() < if back { SPRING * cx } else { cx } || !sideways || self.done == dir {
                return None;
            }
            (self.x, self.y, self.done, self.went) = (0, 0, dir, now);
            return Some(if dir < 0 { Step::Left } else { Step::Right });
        }
        if now < self.next {
            return None;
        }
        let (step, gap) = if sideways && self.x.abs() >= cx {
            (if self.x < 0 { Step::Left } else { Step::Right }, STATION_GAP_MS)
        } else if !sideways && self.y.abs() >= cy {
            (if self.y < 0 { Step::Up } else { Step::Down }, TAB_GAP_MS)
        } else {
            return None;
        };
        (self.x, self.y) = (0, 0);
        self.next = now + gap;
        Some(step)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Step::*;
    const C: Counts = Counts { radio: 100, tabs: 100, switch: 100 };

    fn sweep(s: &mut Steps, mode: Mode, (dx, dy): (i32, i32), n: u64, from: u64) -> Vec<Step> {
        (0..n).filter_map(|i| s.add_by(mode, dx, dy, from + i * 8, C)).collect()
    }

    #[test]
    fn small_movement_does_nothing() {
        assert!(sweep(&mut Steps::new(), Mode::Radio, (5, 3), 15, 1000).is_empty());
    }

    #[test]
    fn stations_go_the_way_the_mouse_does_at_the_rate_truekeys_takes() {
        assert_eq!(sweep(&mut Steps::new(), Mode::Radio, (20, 0), 10, 1000), [Right]);
        // 0.8 s: at 32 ms, then every 160 ms or so.
        assert_eq!(sweep(&mut Steps::new(), Mode::Radio, (-20, 0), 100, 1000), [Left; 5]);
    }

    #[test]
    fn up_and_down_change_the_tab_and_a_slant_does_one_of_them() {
        assert_eq!(sweep(&mut Steps::new(), Mode::Radio, (0, -20), 10, 1000), [Up]);
        assert_eq!(sweep(&mut Steps::new(), Mode::Radio, (8, 20), 30, 1000), [Down]);
        assert_eq!(sweep(&mut Steps::new(), Mode::Radio, (20, 8), 12, 1000), [Right]);
    }

    #[test]
    fn switch_steps_once_per_flick_and_never_up_or_down() {
        let mut s = Steps::new();
        assert_eq!(sweep(&mut s, Mode::Switch, (20, 0), 100, 1000), [Right]);
        assert_eq!(sweep(&mut s, Mode::Switch, (-20, 0), 100, 1800), [Left]);
        assert_eq!(sweep(&mut s, Mode::Switch, (-20, 0), 100, 3000), [Left]);
        assert!(sweep(&mut s, Mode::Switch, (3, 40), 100, 5000).is_empty());
    }

    #[test]
    fn the_hand_springing_back_after_a_flick_switches_nothing() {
        let mut s = Steps::new();
        assert_eq!(sweep(&mut s, Mode::Switch, (-20, 0), 10, 1000), [Left]);
        assert!(sweep(&mut s, Mode::Switch, (20, 0), 10, 1080).is_empty(), "back to where it was");
        assert_eq!(sweep(&mut s, Mode::Switch, (-20, 0), 10, 1600), [Left], "another");
        assert_eq!(sweep(&mut s, Mode::Switch, (20, 0), 10, 2100), [Right], "after a moment the other way counts");
        assert_eq!(sweep(&mut s, Mode::Switch, (20, 0), 10, 2400), [Right], "and again");
    }

    #[test]
    fn slow_drift_with_rests_never_adds_up() {
        let mut s = Steps::new();
        assert!((0..50).all(|i| s.add(Mode::Radio, 30, 30, 1000 + i * 300).is_none()));
    }
}
