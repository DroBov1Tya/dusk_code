//! Tools for working on the window itself, built only with their cargo feature and never
//! shipped: `screenshot` (`--features screenshot`) drives the window from a script and saves
//! pictures of its pages; `plugins` are the made-up plugin parts it photographs, `store`
//! the made-up listings of the Workshop, `goal` a chat with a standing goal, `diagrams` a chat of diagrams, `team` a made-up team on the shown chat `team_sizes` teams of other sizes `sources` a chat's sources, `keys` a chat with made-up keys and `archive` a made-up
//! archive, `graph` a made-up project graph.

mod archive;
mod chat;
pub mod graph;
mod plugins;
pub mod screenshot;
mod store;
mod team;

use chat::{blocks, diagrams, goal, keys, polish, sources};
use team::team_sizes;
