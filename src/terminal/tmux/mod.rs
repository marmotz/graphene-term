//! tmux control mode (`tmux -CC`): the protocol tmux writes instead of drawing its
//! screen, and the commands sent back. Checked against the sources of tmux 3.2a and 3.6.

mod command;
mod detect;
mod layout;
mod protocol;
