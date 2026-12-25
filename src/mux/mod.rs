//! Multiplexing: a per-user `graphene --mux` [`server`] keeps the PTYs and the raw output
//! of their panes, so that closing or crashing a window never stops its programs.
//! Windows talk to it over a Unix socket with the [`protocol`]; the server keeps the
//! output of each pane in a [`journal`]. Each window reaches it through a [`client`]
//! connection, and leaves it its [`layout`] to be taken back once detached. `graphene ctl`
//! drives the windows through the server too ([`control`]).

pub mod client;
pub mod control;
pub mod journal;
pub mod layout;
pub mod protocol;
pub mod server;
