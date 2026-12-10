//! Visual effects drawn by shaders over the frame: the cursor effect, painted over the
//! active pane. Built-in effects and user files share the same WGSL contract
//! (see [`shader`]).

mod pass;
mod shader;
mod state;

pub use pass::{EffectFrame, EffectPass};
pub use shader::{CursorEffect, ShaderError, builtin, compile};
pub use state::{Animation, EffectClock};
