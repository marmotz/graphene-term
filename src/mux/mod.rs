//! Multiplexing: a per-user `graphene --mux` server keeps the PTYs and the raw output of
//! their panes, so that closing or crashing a window never stops its programs. Windows
//! talk to it over a Unix socket with the [`protocol`]; the server keeps the output of
//! each pane in a [`journal`].

// The server and the remote backend that use the protocol land in later steps of the
// multiplexing feature.
#[allow(dead_code)]
pub mod journal;
#[allow(dead_code)]
pub mod protocol;
