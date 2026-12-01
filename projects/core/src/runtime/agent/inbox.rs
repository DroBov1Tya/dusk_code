//! Client input as the thread sees it. What clients send is already stored as pending
//! messages; the channel only wakes the thread, and `send_now` and `cancel` stop the
//! running work.

use std::{future::Future, time::Duration};

use tokio::sync::mpsc;

/// What a client did.
pub enum Input {
    Sent,
    SentNow,
    Cancel,
    /// The app closes: the work stops where it stands and nothing records it as ended,
    /// so a restart finds the turn as a stopped process leaves it and offers to go on.
    Close,
    /// A child finished reporting; only a goal waiting on dependencies needs to wake.
    DependencyFinished,
}

/// Why running work was stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    Cancelled,
    Preempted,
    /// The app closes (`Input::Close`).
    Closing,
}

pub struct Inbox {
    inputs: mpsc::UnboundedReceiver<Input>,
    open: bool,
}

impl Inbox {
    pub fn new(inputs: mpsc::UnboundedReceiver<Input>) -> Self {
        Self { inputs, open: true }
    }

    /// Waits while idle for what woke the thread; `None` once every client has gone.
    pub async fn wait(&mut self) -> Option<Input> {
        let input = self.inputs.recv().await;
        self.open &= input.is_some();
        // Whatever else is already there has been sent too; one wake-up is enough, but a
        // stop among them still counts.
        let mut input = input?;
        while let Ok(next) = self.inputs.try_recv() {
            let stops = matches!(next, Input::Cancel | Input::Close);
            if stops && matches!(input, Input::Close) {
                continue;
            }
            if stops || matches!(input, Input::DependencyFinished) {
                input = next;
            }
        }
        Some(input)
    }

    /// Runs `work` while taking input: sent messages wait until the work is done,
    /// `send_now` and `cancel` stop it. Gone clients let the work finish.
    pub async fn race<T>(&mut self, work: impl Future<Output = T>) -> Result<T, Stop> {
        tokio::pin!(work);
        loop {
            tokio::select! {
                value = &mut work => return Ok(value),
                input = self.inputs.recv(), if self.open => match input {
                    Some(Input::Sent | Input::DependencyFinished) => {}
                    Some(Input::SentNow) => return Err(Stop::Preempted),
                    Some(Input::Cancel) => return Err(Stop::Cancelled),
                    Some(Input::Close) => return Err(Stop::Closing),
                    None => self.open = false,
                },
            }
        }
    }

    /// Sleeps for `duration` while taking input: `send_now` and `cancel` stop it, and a
    /// sent message ends it early, since the user may have fixed what it waits out; the
    /// caller tells whose message it was. Gone clients let it sleep on.
    pub async fn pause(&mut self, duration: Duration) -> Result<(), Stop> {
        let sleep = tokio::time::sleep(duration);
        tokio::pin!(sleep);
        loop {
            tokio::select! {
                () = &mut sleep => return Ok(()),
                input = self.inputs.recv(), if self.open => match input {
                    Some(Input::Sent) => return Ok(()),
                    Some(Input::DependencyFinished) => {}
                    Some(Input::SentNow) => return Err(Stop::Preempted),
                    Some(Input::Cancel) => return Err(Stop::Cancelled),
                    Some(Input::Close) => return Err(Stop::Closing),
                    None => self.open = false,
                },
            }
        }
    }
}
