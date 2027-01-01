//! The map's sections, the column of icons at its left, open as the mouse rests on them and close once it has left
//! their list. Only what the mouse itself went to: a list opened with the keys stays while the mouse is elsewhere.

use std::time::{Duration, Instant};

/// With a list open, the mouse is on another icon this long before that one opens: less is on its way to the
/// list. With none open an icon opens at once.
const SWITCHES: Duration = Duration::from_millis(50);
/// Off the open list this long before it closes.
const CLOSES: Duration = Duration::from_millis(60);
/// Below a short list, on the way to it from a low icon, this long.
const GETS_THERE: Duration = Duration::from_millis(500);

/// Where the mouse is on the map.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Spot {
    /// On this icon.
    Icon(usize),
    /// On the open list, its title included.
    List,
    /// Below the open list, no lower than the icons.
    Way,
    /// On the bar of the tabs, or between two icons or those and the list: no say either way.
    Beside,
    Away,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Does {
    Nothing,
    /// Open the icon the mouse is on, in place of the one that is open.
    Open,
    /// Close the open list; said until it has closed.
    Close,
}

/// A list that changes under the mouse, as a click opens the next one: where that is shorter the mouse is below it
/// without having moved, and it stays until the mouse goes off from there.
#[derive(Debug, Default)]
pub(super) struct Changed {
    rows: Option<[f32; 3]>,
    /// The mouse was on the list.
    on: bool,
    /// Where the mouse was as the list changed, until it gets to the new one.
    from: Option<[f32; 2]>,
}

impl Changed {
    pub(super) const NEW: Self = Changed { rows: None, on: false, from: None };

    /// The spot to go by, for the one the mouse is on. `rows`: the left, right and bottom of the list's rows.
    pub(super) fn step(&mut self, spot: Spot, open: bool, rows: Option<[f32; 3]>, [x, y]: [f32; 2]) -> Spot {
        /// The mouse moves this far down and is still there.
        const STILL: f32 = 0.03;
        if !open {
            *self = Self::NEW;
            return spot;
        }
        let off = matches!(spot, Spot::Away | Spot::Way);
        if rows != self.rows && self.on && off {
            self.from = Some([x, y]);
        }
        if let Some([left, right, _]) = rows {
            if !off || x < left || x > right {
                self.from = None;
            }
        }
        self.rows = rows;
        let stays = off && self.from.is_some_and(|from| y <= from[1] + STILL);
        self.on = stays || spot == Spot::List;
        if stays { Spot::List } else { spot }
    }
}

#[derive(Debug, Default)]
pub(super) struct MapHover {
    /// The icon the mouse is on and since when.
    on: Option<(usize, Instant)>,
    /// That icon had its turn: opened, clicked, or closed again by the player.
    done: bool,
    /// The icon last pressed, until its list is open; then the open one.
    asked: Option<usize>,
    opened: Option<usize>,
    was_open: bool,
    /// The mouse has been on the open list, or opened it.
    been: bool,
    /// The mouse has got to the list itself.
    reached: bool,
    away: Option<Instant>,
}

impl MapHover {
    pub(super) const NEW: Self = MapHover { on: None, done: false, asked: None, opened: None, was_open: false, been: false, reached: false, away: None };

    /// The icon `icon` is being opened, by the mouse resting on it or a click.
    pub(super) fn asks(&mut self, icon: usize) {
        self.asked = Some(icon);
    }

    /// `open`: a section's list is; `busy`: the mouse is at something else, such as a click or a drag.
    pub(super) fn step(&mut self, spot: Spot, open: bool, busy: bool, now: Instant) -> Does {
        if open != self.was_open {
            self.was_open = open;
            self.opened = if open { self.asked.take() } else { None };
            self.been = open && self.opened.is_some();
            self.reached = false;
            self.away = None;
        }
        self.reached |= open && spot == Spot::List;
        if let Spot::Icon(icon) = spot {
            self.away = None;
            self.been |= open;
            let since = match self.on {
                Some((was, since)) if was == icon => since,
                _ => {
                    self.on = Some((icon, now));
                    self.done = open && self.opened == Some(icon);
                    now
                }
            };
            self.done |= busy;
            if self.done || open && now.duration_since(since) < SWITCHES {
                return Does::Nothing;
            }
            self.done = true;
            return Does::Open;
        }
        self.on = None;
        match spot {
            Spot::Away | Spot::Way if open && self.been => {
                let closes = if spot == Spot::Way && !self.reached { GETS_THERE } else { CLOSES };
                let since = *self.away.get_or_insert(now);
                if !busy && now.duration_since(since) >= closes { Does::Close } else { Does::Nothing }
            }
            _ => {
                self.been |= open && spot == Spot::List;
                self.away = None;
                Does::Nothing
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Steps every 10 ms for `ms`; what it did first, and when.
    fn run(hover: &mut MapHover, clock: &mut Instant, ms: u64, spot: Spot, open: bool, busy: bool) -> Does {
        let mut did = Does::Nothing;
        for _ in 0..ms / 10 {
            *clock += Duration::from_millis(10);
            let does = hover.step(spot, open, busy, *clock);
            if did == Does::Nothing {
                did = does;
            }
        }
        did
    }

    #[test]
    fn an_icon_opens_as_the_mouse_rests_on_it_and_closes_once_it_has_left() {
        let (mut h, mut t) = (MapHover::default(), Instant::now());
        let mut go = |h: &mut MapHover, ms, spot, open| run(h, &mut t, ms, spot, open, false);
        assert_eq!(go(&mut h, 10, Spot::Icon(3), false), Does::Open, "at once");
        h.asks(3);
        assert_eq!(go(&mut h, 1000, Spot::Icon(3), true), Does::Nothing, "once");
        assert_eq!(go(&mut h, 1000, Spot::List, true), Does::Nothing);
        assert_eq!(go(&mut h, 1000, Spot::Icon(3), true), Does::Nothing, "its list is open");
        assert_eq!(go(&mut h, 1000, Spot::Beside, true), Does::Nothing);
        assert_eq!(go(&mut h, 50, Spot::Away, true), Does::Nothing, "a slip");
        assert_eq!(go(&mut h, 100, Spot::List, true), Does::Nothing);
        assert_eq!(go(&mut h, 40, Spot::Icon(5), true), Does::Nothing, "only passing");
        assert_eq!(go(&mut h, 60, Spot::Icon(4), true), Does::Open, "the next in its place");
        h.asks(4);
        go(&mut h, 100, Spot::Icon(4), false);
        assert_eq!(go(&mut h, 300, Spot::Way, true), Does::Nothing, "on its way to the list");
        go(&mut h, 100, Spot::List, true);
        assert_eq!(go(&mut h, 100, Spot::Way, true), Does::Close, "below the list, after it");
        assert_eq!(go(&mut h, 500, Spot::Away, true), Does::Close);
        assert_eq!(go(&mut h, 500, Spot::Away, false), Does::Nothing);
    }

    #[test]
    fn a_shorter_list_that_opens_under_the_mouse_stays() {
        let (long, short) = (Some([0.05, 0.27, 0.63]), Some([0.05, 0.27, 0.13]));
        let mut c = Changed::default();
        assert_eq!(c.step(Spot::List, true, long, [0.13, 0.41]), Spot::List);
        // Clicked: nothing shows for a frame, then the next list, far above the mouse.
        assert_eq!(c.step(Spot::Way, true, None, [0.13, 0.41]), Spot::List);
        assert_eq!(c.step(Spot::Way, true, short, [0.13, 0.41]), Spot::List);
        assert_eq!(c.step(Spot::Way, true, short, [0.14, 0.42]), Spot::List, "a slip");
        assert_eq!(c.step(Spot::Way, true, short, [0.14, 0.3]), Spot::List, "up to it");
        assert_eq!(c.step(Spot::List, true, short, [0.14, 0.12]), Spot::List);
        assert_eq!(c.step(Spot::Way, true, short, [0.14, 0.3]), Spot::Way, "off it again");
        for off in [[0.3, 0.41], [0.13, 0.5]] {
            let mut c = Changed::default();
            c.step(Spot::List, true, long, [0.13, 0.41]);
            assert_eq!(c.step(Spot::Way, true, short, [0.13, 0.41]), Spot::List);
            assert_eq!(c.step(Spot::Away, true, short, off), Spot::Away, "gone from there");
        }
        // The same when the mouse was below it before.
        let mut c = Changed::default();
        c.step(Spot::Icon(7), true, None, [0.03, 0.45]);
        assert_eq!(c.step(Spot::Way, true, short, [0.1, 0.45]), Spot::Way);
    }

    #[test]
    fn what_the_player_opened_or_closed_otherwise_stays_so() {
        let (mut h, mut t) = (MapHover::default(), Instant::now());
        assert_eq!(run(&mut h, &mut t, 2000, Spot::Away, true, false), Does::Nothing, "opened with the keys");
        assert_eq!(run(&mut h, &mut t, 100, Spot::Away, false, false), Does::Nothing);
        assert_eq!(run(&mut h, &mut t, 200, Spot::Icon(1), false, false), Does::Open);
        h.asks(1);
        run(&mut h, &mut t, 200, Spot::Icon(1), true, false);
        assert_eq!(run(&mut h, &mut t, 2000, Spot::Icon(1), false, false), Does::Nothing, "closed with the right button");
        run(&mut h, &mut t, 50, Spot::Away, false, false);
        assert_eq!(run(&mut h, &mut t, 50, Spot::Icon(1), false, true), Does::Nothing, "clicked");
        assert_eq!(run(&mut h, &mut t, 500, Spot::Icon(1), false, false), Does::Nothing);
        h.asks(1);
        // Opened as the mouse had gone already.
        assert_eq!(run(&mut h, &mut t, 500, Spot::Away, true, false), Does::Close);
    }
}
