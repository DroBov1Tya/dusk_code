//! What a client may ask and see: each request checked against its scope before any
//! handler runs, the events of open threads given only to the clients they concern,
//! and a failed request's error cut to what that client may read.

pub(super) mod admit;
pub(super) mod publish;
pub(super) mod shown;
