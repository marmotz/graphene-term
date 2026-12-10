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

    /// Whether every frame is painted, not only those of an animation: what a user
    /// shader shows is unknown.
    pub fn paints_at_rest(&self) -> bool {
        self.draws_cursor() || matches!(self, Self::User(_))
    }

    /// The animation of the effect, `None` for an effect that is not delivered. A user
    /// shader is redrawn with the activity of the terminal only.
    pub fn animation(&self) -> Option<Animation> {
        match self {
            Self::Builtin(effect) => Animation::of(*effect),
            Self::User(_) => Some(Animation {
                on_move: None,
                on_key: None,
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
        BuiltinEffect::Trail => include_str!("builtin/trail.wgsl"),
        BuiltinEffect::Glide => concat!(
            include_str!("builtin/shape.wgsl"),
            include_str!("builtin/glide.wgsl")
        ),
        BuiltinEffect::Fade => concat!(
            include_str!("builtin/shape.wgsl"),
            include_str!("builtin/fade.wgsl")
        ),
        BuiltinEffect::Laser => concat!(
            include_str!("builtin/noise.wgsl"),
            include_str!("builtin/laser.wgsl")
        ),
        BuiltinEffect::Lightning => concat!(
            include_str!("builtin/noise.wgsl"),
            include_str!("builtin/lightning.wgsl")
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
mod tests {
    use super::*;

    fn compile_body(body: &str) -> Option<Result<(), ShaderError>> {
        let instance = wgpu::Instance::default();
        let adapter = pollster::block_on(instance.request_adapter(&Default::default()));
        let Ok(adapter) = adapter else {
            eprintln!("no GPU adapter available, skipped");
            return None;
        };
        let (device, _) = pollster::block_on(adapter.request_device(&Default::default())).ok()?;
        Some(compile(&device, wgpu::TextureFormat::Rgba8Unorm, body).map(drop))
    }

    const VALID: &str = "fn effect(uv: vec2<f32>) -> vec4<f32> {\n    return fx.cursor_color;\n}\n";

    #[test]
    fn a_valid_effect_compiles() {
        let Some(result) = compile_body(VALID) else {
            return;
        };
        assert_eq!(result, Ok(()));
    }

    #[test]
    fn an_error_is_reported_with_the_line_of_the_user_file() {
        let body = "// Glow.\nfn effect(uv: vec2<f32>) -> vec4<f32> {\n    return unknown;\n}\n";
        let Some(result) = compile_body(body) else {
            return;
        };
        let error = result.unwrap_err();
        assert_eq!(error.line, Some(3), "{error:?}");
        assert_eq!(
            error.message,
            "no definition in scope for identifier: `unknown`"
        );
        assert!(!error.message.contains('\n'), "{error:?}");
    }

    #[test]
    fn a_broken_contract_is_an_error() {
        for body in [
            "",
            "fn other() {}\n",
            "fn effect(uv: vec2<f32>) -> f32 {\n    return 1.0;\n}\n",
            "@group(0) @binding(3) var picture: texture_2d<f32>;\n\
             fn effect(uv: vec2<f32>) -> vec4<f32> {\n    return textureLoad(picture, vec2<i32>(0), 0);\n}\n",
        ] {
            let Some(result) = compile_body(body) else {
                return;
            };
            let error = result.expect_err(body);
            assert!(!error.message.is_empty(), "{body}");
        }
    }

    #[test]
    fn the_example_of_the_guide_compiles() {
        let guide = include_str!("../../../docs/en/effects.md");
        let example = guide.split("```wgsl\n").nth(1).unwrap();
        let example = example.split("```").next().unwrap();
        let Some(result) = compile_body(example) else {
            return;
        };
        assert_eq!(result, Ok(()));
    }

    #[test]
    fn a_window_effect_reads_the_scene_and_reports_its_lines() {
        let instance = wgpu::Instance::default();
        let adapter = pollster::block_on(instance.request_adapter(&Default::default()));
        let Ok(adapter) = adapter else {
            eprintln!("no GPU adapter available, skipped");
            return;
        };
        let (device, _) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let compile =
            |body: &str| compile_window(&device, wgpu::TextureFormat::Rgba8Unorm, body).map(drop);
        assert_eq!(
            compile("fn effect(uv: vec2<f32>) -> vec4<f32> {\n    return sample_scene(uv);\n}\n"),
            Ok(())
        );
        assert_eq!(compile(builtin(BuiltinEffect::Crt)), Ok(()));
        let guide = include_str!("../../../docs/en/effects.md");
        let example = guide.split("```wgsl\n").nth(2).unwrap();
        assert_eq!(compile(example.split("```").next().unwrap()), Ok(()));
        let error = compile(
            "// Broken.\nfn effect(uv: vec2<f32>) -> vec4<f32> {\n    return unknown;\n}\n",
        )
        .unwrap_err();
        assert_eq!(error.line, Some(3), "{error:?}");
    }

    #[test]
    fn lines_of_the_prefix_have_no_line() {
        let prefix = PREFIX.matches('\n').count() + 1;
        assert_eq!(body_line(PREFIX, prefix), None);
        assert_eq!(body_line(PREFIX, 1), None);
        assert_eq!(body_line(PREFIX, prefix + 4), Some(4));
    }
}
