//! The tests that run in the app, where the thing itself is used: a second of the
//! microphone, read on a thread of its own as dictation reads it.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use dusk_protocol::system::PermissionKind;
use gpui_kit::*;
use parking_lot::Mutex;
use rodio::{Source, microphone::MicrophoneBuilder};

use super::Tested;
use crate::workspace::Workspace;

/// How long the microphone is listened to.
const LISTEN: Duration = Duration::from_secs(1);
/// A microphone that has given nothing by then gives nothing.
const GIVE_UP: Duration = Duration::from_secs(4);
const LOOK: Duration = Duration::from_millis(200);

/// Opens the microphone, as dictation would, and keeps the loudest sample of a second.
/// Opening it is also what makes the system ask the first time.
fn loudest() -> Result<f32, String> {
    let said = |error: &dyn std::fmt::Display| format!("cannot open the microphone: {error}");
    let microphone = MicrophoneBuilder::new()
        .default_device()
        .map_err(|error| said(&error))?
        .default_config()
        .map_err(|error| said(&error))?
        .open_stream()
        .map_err(|error| said(&error))?;
    let samples = microphone.sample_rate().get() as usize * microphone.channels().get() as usize;
    let until = Instant::now() + LISTEN;
    let mut peak = 0f32;
    for sample in microphone.take(samples) {
        peak = peak.max(sample.abs());
        if Instant::now() >= until {
            break;
        }
    }
    Ok(peak.min(1.))
}

pub(super) fn microphone(ws: &mut Workspace, cx: &mut Context<Workspace>) {
    let heard = Arc::new(Mutex::new(None));
    let tell = Arc::clone(&heard);
    let started = std::thread::Builder::new()
        .name("microphone-test".into())
        .spawn(move || {
            let result = loudest();
            *tell.lock() = Some(result);
        });
    if let Err(error) = started {
        let failed = Tested::Failed(format!("cannot start the microphone: {error}"));
        ws.permissions
            .set_tested(PermissionKind::Microphone, failed);
        return;
    }
    let since = Instant::now();
    cx.spawn(async move |ws, cx| {
        loop {
            cx.background_executor().timer(LOOK).await;
            let result = heard.lock().take();
            let tested = match result {
                Some(Ok(level)) => Tested::Level(level),
                Some(Err(error)) => Tested::Failed(error),
                None if since.elapsed() < GIVE_UP => continue,
                None => Tested::Failed("the microphone gave no sound".into()),
            };
            let _ = ws.update(cx, |ws, cx| {
                ws.permissions
                    .set_tested(PermissionKind::Microphone, tested);
                cx.notify();
            });
            break;
        }
    })
    .detach();
}
