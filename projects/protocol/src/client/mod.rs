//! How a client talks to the core: the hello, the requests it makes, the responses, the events
//! and the status it draws from, and the slash commands it sends as messages.

mod attached;
mod command;
pub mod connect;
mod event;
mod frame;
mod hello;
mod request;
mod response;
mod secret;
mod status;

pub use attached::AttachedClient;
pub use command::{Answer, COMMANDS, Command, parse};
pub use event::Event;
pub use frame::{RequestFrame, ServerFrame};
pub use hello::{
    Busy, Claim, CoreInfo, Greeting, Hello, OLDEST_PROTOCOL, OwnerKind, PROTOCOL_VERSION, Proof,
    Refusal, Then, client_proof, core_proof, nonce_is_valid, proof_matches, token_key,
};
#[cfg(not(target_arch = "wasm32"))]
pub use hello::{nonce, try_nonce};
pub use request::{
    CatalogRequest, GitRequest, MAX_CONTROL, MAX_PICTURE_UPLOAD, MAX_TERMINAL_INPUT,
    MAX_TERMINAL_SIDE, MAX_TERMINALS, PluginRequest, ProjectRequest, ProviderTarget, Request,
    Saver, SettingsRequest, Switch, TerminalRequest, ThreadRequest, VoiceRequest, WorkRequest,
    is_control, wav,
};
pub use response::Response;
pub use secret::Secret;
pub use status::{MissingPlugin, PluginKind, SignIn, Status};
