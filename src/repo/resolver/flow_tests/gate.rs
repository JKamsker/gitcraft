//! A stand-in agent that works until the test lets it end: no test depends on how long it
//! sleeps, nor on how fast the machine is.
use super::*;

/// The file a stand-in from [`Gate::stand_in`] waits for, next to the repository.
pub(super) struct Gate(PathBuf);

impl Gate {
    pub fn beside(repo: &Repo) -> Self {
        let gate = repo.path().with_extension("agent-may-end");
        // One left behind by a run that was killed.
        let _ = std::fs::remove_file(&gate);
        Self(gate)
    }

    /// [`stand_in`], once the gate is open. It gives up on its own after about ten minutes,
    /// longer than any wait of these tests, so a failed one leaves nothing running for good.
    pub fn stand_in(&self) -> CommandLine {
        let gate = self.0.display();
        let quoted = crate::remote::sh_quote(&gate.to_string());
        after(
            &format!(
                "i=0; while [ ! -e {quoted} ] && [ $i -lt 6000 ]; do i=$((i+1)); sleep 0.1; done; "
            ),
            &format!(
                "(for /L %i in (1,1,600) do @if not exist \"{gate}\" ping -n 2 127.0.0.1 >NUL) & "
            ),
        )
    }

    pub fn open(&self) -> Result<(), String> {
        std::fs::write(&self.0, b"").map_err(|e| e.to_string())
    }
}

impl Drop for Gate {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}
