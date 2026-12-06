//! A plugin's own interface: where its parts and buttons show in the window, the views it
//! draws with the host's widgets and the messages it trades with the core over its
//! process's stdio.

mod button;
mod place;
mod view;
mod wire;

pub use button::{Button, ButtonPlace, MAX_CONTEXT, PressContext, Pressed};
pub use place::{Opens, Part, Place};
pub use view::{
    ButtonIcon, ListItem, MAX_NODES, MAX_TEXT, RowLayout, Size, Tone, TouchPhase, UiEvent, Widget,
    check_view,
};
pub use wire::{FromPlugin, MAX_FRAME, MAX_LINE, ToPlugin};
