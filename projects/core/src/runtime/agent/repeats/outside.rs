//! Steps spent outside the project. A model that leaves its task drifts to tools that
//! reach beyond the project: the screen, or an MCP server's app, browser or device. Each
//! such call shows something new, a fresh screenshot or page, so the progress rule never
//! sees the drift. Steps in a row whose calls all reach outside are counted; at `NOTE_AT`,
//! and every `NOTE_AT` steps after, the model is asked whether they still serve the
//! user's request. A note only: a task about the screen or a device goes on.

use dusk_protocol::thread::RepeatRung;

/// Steps in a row outside the project before the model is asked about them.
pub(super) const NOTE_AT: u32 = 8;

#[derive(Default)]
pub struct Outside {
    /// A step is running.
    started: bool,
    /// The running step called a tool that works in the project.
    inside: bool,
    /// The running step called a tool that reaches outside it.
    outside: bool,
    /// Finished steps in a row whose calls all reached outside the project.
    run: u32,
    /// The count the next note waits for.
    next_at: u32,
}

impl Outside {
    /// A step starts: the one before is counted.
    pub fn step(&mut self) {
        if self.started {
            match (self.outside, self.inside) {
                (true, false) => self.run = self.run.saturating_add(1),
                (_, true) => {
                    self.run = 0;
                    self.next_at = 0;
                }
                (false, false) => {}
            }
        }
        self.started = true;
        self.inside = false;
        self.outside = false;
    }

    /// Notes a finished call; the rung, count and note when the steps before all reached
    /// outside the project and so has the step so far. Given once per mark.
    pub fn note(&mut self, outside: bool) -> Option<(RepeatRung, u32, String)> {
        if !outside {
            self.inside = true;
            return None;
        }
        self.outside = true;
        let at = match self.next_at {
            0 => NOTE_AT,
            at => at,
        };
        if self.inside || self.run < at {
            return None;
        }
        self.next_at = self.run.saturating_add(NOTE_AT);
        Some((RepeatRung::OffProject, self.run, note(self.run)))
    }
}

fn note(count: u32) -> String {
    format!(
        "[your last {count} steps used only tools that reach beyond the project: the screen \
         or an MCP server's app, browser or device. If the user's request is about them, go \
         on. If not, go back to the request and check it in the project with its own \
         commands, or stop and say what blocks you.]"
    )
}
