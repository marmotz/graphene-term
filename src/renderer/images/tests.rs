use super::*;

fn device() -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
            .ok()?;
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).ok()
}

fn quad(pixels: &Arc<Pixels>) -> ImageQuad {
    ImageQuad {
        position: [0.0, 0.0],
        size: [4.0, 4.0],
        uv: [0.0, 0.0, 1.0, 1.0],
        pixels: pixels.clone(),
    }
}

#[test]
fn textures_are_shared_by_quads_and_dropped_with_their_pixels() {
    let Some((device, queue)) = device() else {
        return;
    };
    let mut renderer = ImageRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm);
    let a = Pixels::new(2, 2, vec![255; 16]).unwrap();
    let b = Pixels::new(1, 1, vec![255; 4]).unwrap();
    let first = [quad(&a), quad(&a)];
    let second = [quad(&b)];
    renderer.prepare(&device, &queue, (8, 8), &[&first, &second]);
    assert_eq!(renderer.texture_count(), 2);
    assert_eq!(renderer.groups[0].len(), 1, "two quads of a, one batch");
    assert_eq!(renderer.groups[0][0].instances, 0..2);
    assert_eq!(renderer.groups[1][0].instances, 2..3);

    drop((first, second, b));
    renderer.prepare(&device, &queue, (8, 8), &[]);
    assert_eq!(renderer.texture_count(), 1, "b left every store");
    assert!(renderer.groups.is_empty());
    drop(a);
}
