//! The panels about projects and their folders: /projects with its form (`projects`),
//! /diff with its git actions (`git`), /files and its viewer (`files`), and the schedule
//! form with the away report (`schedule_editor`).

mod files;
mod git;
mod projects;
mod schedule_editor;

pub use files::{FilesAction, FilesTab, FilesView, Viewer};
pub use git::{GitAction, GitAsk, GitBar, GitLine, GitProject};
pub use projects::{FormField, ProjectAction, ProjectForm, ProjectRow, ProjectsView};
pub use schedule_editor::{AwayView, Field, NO_PROJECT, ScheduleEditor};
