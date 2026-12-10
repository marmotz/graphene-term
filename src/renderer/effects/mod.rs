//! Visual effects drawn by shaders over the frame: the cursor effect, painted over the
//! active pane, and the window effect, which reads the scene (see [`window`]). Built-in
//! effects and user files share the same WGSL contract (see [`shader`]).

mod pass;
mod shader;
mod state;
mod window;

pub use pass::{EffectFrame, EffectPass};
pub use shader::{ShaderEffect, ShaderError, builtin, compile, compile_window};
pub use state::{Animation, EffectClock};
pub use window::{SceneTextures, WindowDraw, WindowPass};
