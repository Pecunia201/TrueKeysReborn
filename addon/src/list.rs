//! Lists the game opens outside its menus (Game / Load): truekeys takes them for walking around, where
//! the arrows are the phone and the minimap. Pure, tested on its own.

/// Menus opening and closing make the game read nearly everything for a moment.
const SETTLE_MS: u64 = 200;

#[derive(Default)]
pub struct List {
    since: Option<u64>,
}

impl List {
    /// `reads` = the game reads a list's keys and nothing of play or its other menus.
    /// Returns whether a list is open.
    pub fn update(&mut self, reads: bool, now: u64) -> bool {
        self.since = reads.then(|| self.since.unwrap_or(now));
        self.since.is_some_and(|t| now.saturating_sub(t) >= SETTLE_MS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_counts_once_it_stays_and_until_it_closes() {
        let mut l = List::default();
        assert!(!l.update(true, 1000));
        assert!(!l.update(true, 1100));
        assert!(!l.update(false, 1150), "a menu passing by");
        assert!(!l.update(true, 1300));
        assert!(l.update(true, 1500) && l.update(true, 9000));
        assert!(!l.update(false, 9008), "closed");
    }
}
