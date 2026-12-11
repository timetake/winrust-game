//! Moving the selection through a grid of tiles, and keeping it on screen.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Left,
    Right,
    Up,
    Down,
}

/// The new selected index. Left/right run along the whole list (wrapping rows); up/down keep the column and stop at the
/// edges; down from the last full row lands on the last tile.
pub fn step(sel: usize, len: usize, cols: usize, dir: Dir) -> usize {
    if len == 0 {
        return 0;
    }
    let cols = cols.max(1);
    match dir {
        Dir::Left => sel.saturating_sub(1),
        Dir::Right => (sel + 1).min(len - 1),
        Dir::Up => {
            if sel >= cols {
                sel - cols
            } else {
                sel
            }
        }
        Dir::Down => {
            if sel + cols < len {
                sel + cols
            } else if sel / cols < (len - 1) / cols {
                len - 1
            } else {
                sel
            }
        }
    }
}

/// The first visible row so that the selected row shows, moving as little as possible.
pub fn scroll(first: usize, sel: usize, cols: usize, rows_visible: usize) -> usize {
    let row = sel / cols.max(1);
    let rows_visible = rows_visible.max(1);
    if row < first {
        row
    } else if row >= first + rows_visible {
        row + 1 - rows_visible
    } else {
        first
    }
}

/// Held-direction repeat: first move at once, then after `delay_ms`, then every `rate_ms`.
pub struct Repeat {
    held: Option<Dir>,
    since: u64,
    last: u64,
}

impl Default for Repeat {
    fn default() -> Self {
        Self::new()
    }
}

impl Repeat {
    pub const fn new() -> Self {
        Repeat { held: None, since: 0, last: 0 }
    }

    /// Feed the direction held now (None: released) at time `now_ms`; returns a move to make.
    pub fn feed(&mut self, dir: Option<Dir>, now_ms: u64, delay_ms: u64, rate_ms: u64) -> Option<Dir> {
        if dir != self.held {
            self.held = dir;
            self.since = now_ms;
            self.last = now_ms;
            return dir;
        }
        let d = dir?;
        if now_ms - self.since >= delay_ms && now_ms - self.last >= rate_ms {
            self.last = now_ms;
            return Some(d);
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Dir::*;

    #[test]
    fn grid_steps() {
        // 7 tiles, 3 columns: rows [0 1 2] [3 4 5] [6]
        assert_eq!(step(0, 7, 3, Left), 0);
        assert_eq!(step(2, 7, 3, Right), 3);
        assert_eq!(step(6, 7, 3, Right), 6);
        assert_eq!(step(1, 7, 3, Up), 1);
        assert_eq!(step(4, 7, 3, Up), 1);
        assert_eq!(step(1, 7, 3, Down), 4);
        assert_eq!(step(5, 7, 3, Down), 6);
        assert_eq!(step(6, 7, 3, Down), 6);
        assert_eq!(step(0, 0, 3, Down), 0);
    }

    #[test]
    fn scroll_follows_selection() {
        assert_eq!(scroll(0, 7, 3, 2), 1);
        assert_eq!(scroll(2, 1, 3, 2), 0);
        assert_eq!(scroll(1, 4, 3, 2), 1);
    }

    #[test]
    fn repeat_timing() {
        let mut r = Repeat::new();
        assert_eq!(r.feed(Some(Down), 0, 400, 120), Some(Down));
        assert_eq!(r.feed(Some(Down), 100, 400, 120), None);
        assert_eq!(r.feed(Some(Down), 400, 400, 120), Some(Down));
        assert_eq!(r.feed(Some(Down), 450, 400, 120), None);
        assert_eq!(r.feed(Some(Down), 520, 400, 120), Some(Down));
        assert_eq!(r.feed(None, 530, 400, 120), None);
        assert_eq!(r.feed(Some(Up), 540, 400, 120), Some(Up));
    }
}
