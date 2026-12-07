//! The panels about projects and their folders with the core: /projects (`projects`), git
//! on the diff (`git`) and /files (`browse`). Which saved
//! project this folder belongs to (`here`) is asked by all of them.

pub mod browse;
pub mod git;
pub mod projects;

pub use projects::here;
