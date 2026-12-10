//! WGSL source of the effects: the common prefix, then the effect itself.

use std::borrow::Cow;

use crate::config::BuiltinEffect;

/// Uniform, vertex shader and fragment entry point put before every effect.
const PREFIX: &str = include_str!("effect.wgsl");

/// Source of a built-in cursor effect, `None` for an effect that is not one.
pub fn builtin(effect: BuiltinEffect) -> Option<&'static str> {
    match effect {
        BuiltinEffect::Trail => Some(include_str!("builtin/trail.wgsl")),
        BuiltinEffect::Glide => Some(concat!(
            include_str!("builtin/shape.wgsl"),
            include_str!("builtin/glide.wgsl")
        )),
        BuiltinEffect::Fade => Some(concat!(
            include_str!("builtin/shape.wgsl"),
            include_str!("builtin/fade.wgsl")
        )),
        _ => None,
    }
}

/// Shader module of the effect `body`, after the common prefix.
pub fn module(device: &wgpu::Device, body: &str) -> wgpu::ShaderModule {
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("effect shader"),
        source: wgpu::ShaderSource::Wgsl(Cow::Owned(format!("{PREFIX}\n{body}"))),
    })
}
