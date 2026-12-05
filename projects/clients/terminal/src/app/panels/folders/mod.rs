//! The panels about projects and their folders: /projects with its form (`projects`),
//! /diff with its git actions (`git`), /files and its viewer (`files`), the schedule form
//! with the away report (`schedule_editor`), and the project graph (`graph`).

mod files;
mod git;
pub mod graph;
mod projects;
mod schedule_editor;

pub use files::{FilesAction, FilesTab, FilesView, Viewer};
pub use git::{GitAction, GitAsk, GitBar, GitLine, GitProject};
pub use graph::{FileFocus, FileRow, GraphAction, GraphLevel, GraphRow, GraphView, UsersFocus};
pub use projects::{FormField, ProjectAction, ProjectForm, ProjectRow, ProjectsView};
pub use schedule_editor::{AwayView, Field, ScheduleEditor};
