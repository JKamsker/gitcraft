//! How long an ended child's pipes may stay open before something it started is blamed.
use super::*;

/// The most one tick can use up. Ticks are [`POLL`] apart, or a little more where timers are
/// coarse; a longer gap means the shared I/O loop was busy elsewhere (starting or reaping
/// other children), so nobody was reading these pipes meanwhile.
const TICK_AT_MOST: Duration = POLL.saturating_mul(2);

/// How many ticks a read or a hold-up can put the end of the window off. More than the ended child itself
/// can have left in its two pipes (64 KiB each, read 8 KiB at a time, and their ends): what
/// still comes after that is a descendant's.
const PUT_OFF_AT_MOST: u32 = 32;

/// Counts only the time the I/O loop was there to read the pipes. By the wall clock, a loop
/// held up for longer than the window would find it over with the output still unread, and
/// blame a descendant that never existed.
pub(super) struct DrainWindow {
    limit: Duration,
    watched: Duration,
    last: Instant,
    reads: usize,
    put_off: u32,
}

impl DrainWindow {
    /// Opened when the child is seen to have ended, after `reads` reads of its pipes.
    pub fn new(limit: Duration, now: Instant, reads: usize) -> Self {
        Self {
            limit,
            watched: Duration::ZERO,
            last: now,
            reads,
            put_off: 0,
        }
    }

    /// Whether the window is over, after `reads` reads of the pipes. One since the last tick
    /// puts that off: the read after it was only just asked for. So does a hold-up: what came
    /// in meanwhile is still to be read.
    pub fn over(&mut self, now: Instant, reads: usize) -> bool {
        let gap = now.saturating_duration_since(self.last);
        self.watched += gap.min(TICK_AT_MOST);
        self.last = now;
        let progress = std::mem::replace(&mut self.reads, reads) != reads;
        if self.watched < self.limit {
            return false;
        }
        if (progress || gap > TICK_AT_MOST) && self.put_off < PUT_OFF_AT_MOST {
            self.put_off += 1;
            return false;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regular_ticks_without_output_use_the_window_up() {
        let start = Instant::now();
        let mut window = DrainWindow::new(POLL * 5, start, 3);
        let over: Vec<bool> = (1..=5).map(|n| window.over(start + POLL * n, 3)).collect();
        assert_eq!(over, [false, false, false, false, true]);
    }

    #[test]
    fn a_held_up_loop_uses_up_one_tick_not_the_window() {
        let start = Instant::now();
        let mut window = DrainWindow::new(Duration::from_secs(1), start, 0);
        assert!(!window.over(start + Duration::from_secs(30), 0));
        assert!(!window.over(start + Duration::from_secs(60), 0));

        // Right at the end of the window too: what closed meanwhile is read first.
        let mut window = DrainWindow::new(POLL * 2, start, 0);
        assert!(!window.over(start + POLL, 0));
        assert!(!window.over(start + Duration::from_secs(30), 0));
        assert!(window.over(start + Duration::from_secs(30) + POLL, 0));
    }

    #[test]
    fn output_still_being_read_puts_the_end_off_but_a_flood_does_not_forever() {
        let start = Instant::now();
        let mut window = DrainWindow::new(POLL, start, 0);
        assert!(!window.over(start + POLL, 1));
        assert!(window.over(start + POLL * 2, 1));

        let mut window = DrainWindow::new(POLL, start, 0);
        let ended = (1..1000_u32).find(|n| window.over(start + POLL * *n, *n as usize));
        assert_eq!(ended, Some(PUT_OFF_AT_MOST + 1));
    }
}
