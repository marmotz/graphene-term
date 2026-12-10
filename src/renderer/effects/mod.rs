//! Visual effects drawn by shaders over the frame: the cursor effect, painted over the
//! active pane. Built-in effects and, later, user files share the same WGSL contract
//! (see [`shader`]).

mod pass;
mod shader;
mod state;

pub use pass::{EffectFrame, EffectPass};
pub use shader::builtin;
pub use state::{Animation, EffectClock, draws_cursor};
