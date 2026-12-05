//! Tools about the thread itself: its history and tasks, skills, the user's memory,
//! questions to the user, the images, blocks and diagrams shown to them, the Workshop's listings
//! found for them, the Workshop sources it proposes to the owner, and the sessions it
//! proposes to start.
//!
//! `display` holds the cards shown to the user, `history` the thread's own messages and
//! stored results, `memory` what is kept across conversations, `user` the questions and
//! proposals put to the user, `workshop` the Workshop's listings and sources, `tasks` the
//! board and the plan, `plan_edit` the pinned plans and `load_skill` the skill graph.

mod display;
mod history;
mod load_skill;
mod memory;
mod plan_edit;
mod tasks;
mod user;
mod workshop;

pub use display::{
    DisplayAudio, DisplayImage, DrawDiagram, Show, is_sound, picture_card, save_sound,
};
pub use history::ReadHistory;
pub use load_skill::LoadSkill;
pub(crate) use memory::project_folder;
pub use memory::{RecallTool, Remember};
pub use plan_edit::{
    PlanEdit, clear as clear_plan, current_name as current_plan_name, list as list_plans,
    read as read_plan, remove_old as remove_old_plans, save as save_plan,
};
pub use tasks::{GatesYes, Started, Tasks, TeamRunner};
pub(crate) use user::propose_session;
pub use user::{AskUser, ProposeSession, Question, SuggestNext};
pub use workshop::{AddWorkshopSource, SearchWorkshop, SuggestFromWorkshop};
