//! egui's renderer, built on a thread while the rest of the window starts: with a cold
//! shader cache, compiling its pipeline takes about 40 ms, which would otherwise be
//! added to the first frame.

use std::thread::JoinHandle;

/// egui's renderer being built.
pub struct Precompiled {
    device: wgpu::Device,
    format: wgpu::TextureFormat,
    /// `None` when no thread could be started.
    thread: Option<JoinHandle<egui_wgpu::Renderer>>,
}

impl Precompiled {
    /// Starts building the renderer drawing into textures of `format` on `device`.
    pub fn start(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let thread_device = device.clone();
        let thread = std::thread::Builder::new()
            .name("egui-pipeline".into())
            .spawn(move || build(&thread_device, format))
            .map_err(|error| log::debug!("cannot compile egui's shader ahead: {error}"))
            .ok();
        Self {
            device: device.clone(),
            format,
            thread,
        }
    }

    /// The renderer, waiting for it if it is still being built. Built here when the
    /// thread did not start or did not finish.
    pub fn take(self) -> egui_wgpu::Renderer {
        self.thread
            // The panic of the thread is already reported; building again shows whether
            // it was specific to it.
            .and_then(|thread| thread.join().ok())
            .unwrap_or_else(|| build(&self.device, self.format))
    }
}

/// Builds egui's renderer, compiling its shader.
pub fn build(device: &wgpu::Device, format: wgpu::TextureFormat) -> egui_wgpu::Renderer {
    egui_wgpu::Renderer::new(device, format, egui_wgpu::RendererOptions::default())
}

#[cfg(test)]
mod tests;
