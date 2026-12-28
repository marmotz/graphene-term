//! WGSL source of the effects: the common prefix, then the effect itself.

use std::borrow::Cow;

use super::state::{Animation, draws_cursor};
use super::{EffectPass, WindowPass};
use crate::config::BuiltinEffect;

/// Uniform, vertex shader and fragment entry point put before every effect.
const PREFIX: &str = include_str!("effect.wgsl");

/// What a window effect gets on top of [`PREFIX`]: the scene it reads.
const WINDOW_PREFIX: &str = concat!(include_str!("effect.wgsl"), include_str!("scene.wgsl"));

/// An effect of one of the two slots: built in, or written by the user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShaderEffect {
    Builtin(BuiltinEffect),
    /// The source of a user file, put after the common prefix.
    User(String),
}

impl ShaderEffect {
    /// The WGSL put after the common prefix.
    pub fn source(&self) -> &str {
        match self {
            Self::Builtin(effect) => builtin(*effect),
            Self::User(body) => body,
        }
    }

    /// Whether the effect draws the cursor itself: a user shader only adds to it.
    pub fn draws_cursor(&self) -> bool {
        matches!(self, Self::Builtin(effect) if draws_cursor(*effect))
    }

    /// The animation of the effect, `None` for an effect that is not delivered. A user
    /// shader is redrawn with the activity of the terminal only.
    pub fn animation(&self) -> Option<Animation> {
        match self {
            Self::Builtin(effect) => Animation::of(*effect),
            Self::User(_) => Some(Animation {
                on_move: None,
                on_blink: None,
            }),
        }
    }
}

/// Why an effect does not compile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShaderError {
    /// 1-based line in the source of the effect, `None` for an error of the whole
    /// shader, such as a missing `effect` function.
    pub line: Option<usize>,
    /// What is wrong, on one line.
    pub message: String,
    /// The full diagnostic, with the line numbers of the prefixed source.
    pub details: String,
}

/// Source of a built-in effect.
pub fn builtin(effect: BuiltinEffect) -> &'static str {
    match effect {
        BuiltinEffect::Glide => concat!(
            include_str!("builtin/shape.wgsl"),
            include_str!("builtin/glide.wgsl")
        ),
        BuiltinEffect::Fade => concat!(
            include_str!("builtin/shape.wgsl"),
            include_str!("builtin/fade.wgsl")
        ),
        BuiltinEffect::Crt => include_str!("builtin/crt.wgsl"),
    }
}

/// Pipeline of the cursor effect `body` into a `format` target.
pub fn compile(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    body: &str,
) -> Result<EffectPass, ShaderError> {
    build(device, PREFIX, body, |module| {
        EffectPass::new(device, format, module)
    })
}

/// Pipeline of the window effect `body` into a `format` target.
pub fn compile_window(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    body: &str,
) -> Result<WindowPass, ShaderError> {
    build(device, WINDOW_PREFIX, body, |module| {
        WindowPass::new(device, format, module)
    })
}

/// Builds with `pipeline` the module of `prefix` followed by `body`.
fn build<P>(
    device: &wgpu::Device,
    prefix: &str,
    body: &str,
    pipeline: impl FnOnce(&wgpu::ShaderModule) -> P,
) -> Result<P, ShaderError> {
    // Without a scope, an invalid shader would panic.
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("effect shader"),
        source: wgpu::ShaderSource::Wgsl(Cow::Owned(format!("{prefix}\n{body}"))),
    });
    let pass = pipeline(&module);
    let Some(error) = pollster::block_on(scope.pop()) else {
        return Ok(pass);
    };
    let details = match &error {
        wgpu::Error::Validation { description, .. } => description.clone(),
        other => other.to_string(),
    };
    let first = pollster::block_on(module.get_compilation_info())
        .messages
        .into_iter()
        .find(|message| message.message_type == wgpu::CompilationMessageType::Error);
    let (line, message) = match first {
        Some(first) => (
            first
                .location
                .and_then(|location| body_line(prefix, location.line_number as usize)),
            summary(&first.message),
        ),
        // An error of the pipeline, such as bindings the application does not give:
        // its cause is the last line of the diagnostic.
        None => (
            None,
            summary(details.trim_end().rsplit('\n').next().unwrap_or_default()),
        ),
    };
    Err(ShaderError {
        line,
        message,
        details,
    })
}

/// Line of the effect for the line `line` of its source after `prefix`, `None` in the
/// prefix.
fn body_line(prefix: &str, line: usize) -> Option<usize> {
    // The prefix, then the line break that follows it.
    let prefix = prefix.matches('\n').count() + 1;
    line.checked_sub(prefix).filter(|&line| line > 0)
}

/// The first line of a diagnostic, without the name of the internal shader: the rest
/// quotes the source with the wrong line numbers.
fn summary(message: &str) -> String {
    let line = message
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or_default();
    line.strip_prefix("Shader 'effect shader' parsing error: ")
        .or_else(|| line.strip_prefix("Shader validation error: "))
        .unwrap_or(line)
        .to_owned()
}

#[cfg(test)]
mod tests;
