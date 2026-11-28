//! Multiplexing: a per-user `graphene --mux` [`server`] keeps the PTYs and the raw output
//! of their panes, so that closing or crashing a window never stops its programs.
//! Windows talk to it over a Unix socket with the [`protocol`]; the server keeps the
//! output of each pane in a [`journal`]. Each window reaches it through a [`client`]
//! connection.

pub mod client;
pub mod journal;
pub mod protocol;
pub mod server;
