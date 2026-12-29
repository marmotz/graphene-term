use super::*;

fn device() -> Option<wgpu::Device> {
    let instance = wgpu::Instance::default();
    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
            .ok()?;
    let (device, _) =
        pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).ok()?;
    Some(device)
}

#[test]
fn takes_the_renderer_built_on_the_thread_or_builds_it() {
    let Some(device) = device() else {
        return;
    };
    let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);

    let started = Precompiled::start(&device, wgpu::TextureFormat::Rgba8Unorm);
    assert!(started.thread.is_some());
    drop(started.take());

    let without_thread = Precompiled {
        device: device.clone(),
        format: wgpu::TextureFormat::Rgba8Unorm,
        thread: None,
    };
    drop(without_thread.take());

    assert!(pollster::block_on(scope.pop()).is_none());
}
