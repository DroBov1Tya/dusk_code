//! Speech: the endpoints that turn recordings into text and text into sound, and the
//! models that can run on this machine.

mod endpoint;
mod models;

pub use endpoint::{
    MAX_RECORDING_BYTES, MAX_SPEECH_CHARS, STT_KEY, TTS_KEY, VoiceEndpoint, VoiceSettings,
};
pub use models::{LocalState, SpeechKind, VoiceModel, VoiceModels};
