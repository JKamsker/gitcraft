//! Notices that a child has ended, soon after it did.
use super::*;

/// What is known of a child's end, and when to look for it next.
#[derive(Default)]
pub(super) struct Ended {
    pub status: Option<ExitStatus>,
    pub at: Option<Instant>,
    /// How long what it started may keep its pipes open.
    pub drain: Option<DrainWindow>,
    again_in: Duration,
}

impl Ended {
    pub fn look(
        &mut self,
        child: &mut gitcraft_os::OwnedChild,
        pipes: &mut pipe_io::Pipes,
        drain_for: Duration,
    ) -> Result<(), String> {
        if self.status.is_some() {
            return Ok(());
        }
        self.status = child
            .observe()
            .map_err(|e| format!("could not observe process: {e}"))?;
        if self.status.is_some() {
            let now = Instant::now();
            self.at = Some(now);
            // An early reader ended: a child need not consume all of its input.
            pipes.input = None;
            self.drain = Some(DrainWindow::new(drain_for, now, pipes.reads));
        }
        Ok(())
    }

    /// [`Self::look`] between two ticks. The end stops the whole group, and the tick is the
    /// moment a hook's `setsid` job, which closes the output first, has to leave it. So the
    /// end counts already only when nothing is left that needs the moment: because the command
    /// is known to leave nothing ([`Options::leaves_nothing`]), or because nothing but it was
    /// found in the group.
    pub fn look_early(
        &mut self,
        child: &mut gitcraft_os::OwnedChild,
        pipes: &mut pipe_io::Pipes,
        options: &Options,
    ) -> Result<(), String> {
        if options.leaves_nothing || child.left_nothing() {
            self.look(child, pipes, options.drain_for)?;
        }
        Ok(())
    }

    /// Waits until a child whose output has closed is worth another look. It is most likely
    /// ending right then, so the first look is at once and the ones after it further and
    /// further apart. A child that only closed its output is left to the regular ticks, which
    /// come first once the wait has grown to [`POLL`].
    pub async fn worth_a_look(&mut self) {
        if !self.again_in.is_zero() {
            tokio::time::sleep(self.again_in).await;
        }
        self.again_in = next_wait(self.again_in);
    }
}

fn next_wait(wait: Duration) -> Duration {
    (wait * 2).clamp(Duration::from_millis(1), POLL)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looks_get_further_apart_up_to_a_tick() {
        let waits: Vec<u128> = std::iter::successors(Some(Duration::ZERO), |w| Some(next_wait(*w)))
            .take(9)
            .map(|w| w.as_millis())
            .collect();
        assert_eq!(waits, [0, 1, 2, 4, 8, 16, 20, 20, 20]);
    }
}
