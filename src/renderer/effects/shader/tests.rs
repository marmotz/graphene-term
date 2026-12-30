use std::sync::OnceLock;

use super::*;

/// One device for all the tests, `None` without GPU. Error scopes are per thread, so the
/// tests share it safely.
fn device() -> Option<&'static wgpu::Device> {
    static DEVICE: OnceLock<Option<wgpu::Device>> = OnceLock::new();
    DEVICE
        .get_or_init(|| {
            let instance = wgpu::Instance::default();
            let adapter = pollster::block_on(instance.request_adapter(&Default::default()));
            let Ok(adapter) = adapter else {
                eprintln!("no GPU adapter available, skipped");
                return None;
            };
            let (device, _) = pollster::block_on(adapter.request_device(&Default::default()))
                .expect("a device of the adapter");
            Some(device)
        })
        .as_ref()
}

fn compile_body(body: &str) -> Option<Result<(), ShaderError>> {
    let device = device()?;
    Some(compile(device, wgpu::TextureFormat::Rgba8Unorm, body).map(drop))
}

const VALID: &str = "fn effect(uv: vec2<f32>) -> vec4<f32> {\n    return fx.cursor_color;\n}\n";

#[test]
fn valid_effects_compile() {
    let guide = include_str!("../../../../docs/en/effects.md");
    let example = guide.split("```wgsl\n").nth(1).unwrap();
    let example = example.split("```").next().unwrap();
    for body in [VALID, example] {
        let Some(result) = compile_body(body) else {
            return;
        };
        assert_eq!(result, Ok(()), "{body}");
    }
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
fn a_window_effect_reads_the_scene_and_reports_its_lines() {
    let Some(device) = device() else {
        return;
    };
    let compile =
        |body: &str| compile_window(device, wgpu::TextureFormat::Rgba8Unorm, body).map(drop);
    assert_eq!(
        compile("fn effect(uv: vec2<f32>) -> vec4<f32> {\n    return sample_scene(uv);\n}\n"),
        Ok(())
    );
    assert_eq!(compile(builtin(BuiltinEffect::Crt)), Ok(()));
    let guide = include_str!("../../../../docs/en/effects.md");
    let example = guide.split("```wgsl\n").nth(2).unwrap();
    assert_eq!(compile(example.split("```").next().unwrap()), Ok(()));
    let error =
        compile("// Broken.\nfn effect(uv: vec2<f32>) -> vec4<f32> {\n    return unknown;\n}\n")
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
