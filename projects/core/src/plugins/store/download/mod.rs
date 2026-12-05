//! Getting the store's files: lists, packages, pictures and upstream files, each over
//! https to public addresses only and kept only when its size and SHA-256 check.

pub(super) mod fetch;
pub(super) mod picture;
pub(super) mod unpack;
pub(super) mod upstream;
