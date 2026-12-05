//! What the agent shows the user in the chat: sound and image cards, diagrams and
//! structured blocks.

mod display_audio;
mod display_image;
mod draw_diagram;
mod show;

pub use display_audio::{DisplayAudio, is_sound, save_sound};
pub use display_image::{DisplayImage, picture_card};
pub use draw_diagram::DrawDiagram;
pub use show::Show;
