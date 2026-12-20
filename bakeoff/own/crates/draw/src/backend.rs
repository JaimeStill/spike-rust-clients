//! The renderer: Vello, on the GPU.

use crate::{DrawError, Gpu};
use imaging::RgbaImage;
use imaging::record::Scene;
use imaging::render::ImageRenderer;
use imaging_vello::VelloRenderer;

/// Draws scenes into textures and images.
pub struct Backend(VelloRenderer);

impl Backend {
    /// What a texture must allow for [`Self::render`] to draw into it.
    pub const USAGES: wgpu::TextureUsages = wgpu::TextureUsages::STORAGE_BINDING;

    /// Compiles the renderer for a device.
    pub fn new(gpu: &Gpu) -> Result<Self, DrawError> {
        VelloRenderer::new(gpu.device.clone(), gpu.queue.clone())
            .map(Self)
            .map_err(fault)
    }

    /// Draws a scene over the whole of an `Rgba8Unorm` texture.
    pub fn render(&mut self, scene: &Scene, target: &wgpu::Texture) -> Result<(), DrawError> {
        let (width, height) = (target.width(), target.height());
        let native = self.0.encode_scene(scene, width, height).map_err(fault)?;
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        self.0
            .render_to_texture_view(&native, &view, width, height)
            .map_err(fault)
    }

    /// Draws a scene in memory.
    pub fn render_image(
        &mut self,
        mut scene: &Scene,
        width: u32,
        height: u32,
    ) -> Result<RgbaImage, DrawError> {
        self.0
            .render_source(&mut scene, width, height)
            .map_err(fault)
    }
}

fn fault(fault: impl std::fmt::Display) -> DrawError {
    DrawError::Render(fault.to_string())
}
