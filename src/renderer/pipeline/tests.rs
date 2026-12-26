use super::*;

fn device() -> Option<(wgpu::Device, wgpu::Queue)> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter =
        pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
            .ok()?;
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).ok()
}

#[test]
fn instance_buffer_skips_unchanged_uploads_and_grows() {
    let Some((device, queue)) = device() else {
        eprintln!("no GPU adapter available, skipped");
        return;
    };
    let mut buffer = InstanceBuffer::<[f32; 2]>::new(&device, "test instances", 2);
    assert!(!buffer.write(&device, &queue, &[]), "nothing to upload yet");
    assert!(buffer.write(&device, &queue, &[[1.0, 2.0]]));
    assert!(!buffer.write(&device, &queue, &[[1.0, 2.0]]));
    assert!(buffer.write(&device, &queue, &[[1.0, 3.0]]));
    assert!(buffer.write(&device, &queue, &[[1.0, 3.0], [4.0, 5.0], [6.0, 7.0]]));
    assert_eq!(buffer.capacity, 4);
    assert!(!buffer.write(&device, &queue, &[[1.0, 3.0], [4.0, 5.0], [6.0, 7.0]]));
    assert!(
        buffer.write(&device, &queue, &[]),
        "the empty set is a change"
    );
}

#[test]
fn screen_uniform_is_written_once_per_size() {
    let Some((device, queue)) = device() else {
        eprintln!("no GPU adapter available, skipped");
        return;
    };
    let mut uniform = ScreenUniform::new(&device, "test uniforms");
    assert!(uniform.write(&queue, (10, 20)));
    assert!(!uniform.write(&queue, (10, 20)));
    assert!(uniform.write(&queue, (10, 21)));
}

#[test]
fn uniform_entry_is_a_vertex_uniform_buffer_at_its_binding() {
    let entry = uniform_entry(3);
    assert_eq!(entry.binding, 3);
    assert_eq!(entry.visibility, wgpu::ShaderStages::VERTEX);
    assert!(matches!(
        entry.ty,
        wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        }
    ));
    assert_eq!(entry.count, None);
}
