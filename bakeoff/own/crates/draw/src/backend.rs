//! The renderer: Vello's, on the processor. The GPU only shows what it drew.

use crate::{DrawError, Gpu};
use imaging::RgbaImage;
use imaging::record::Scene;
use imaging_vello_cpu::VelloCpuRenderer;

/// Draws scenes into textures and images.
pub struct Backend {
    renderer: VelloCpuRenderer,
    queue: wgpu::Queue,
    image: RgbaImage,
}

impl Backend {
    /// What a texture must allow for [`Self::render`] to draw into it.
    pub const USAGES: wgpu::TextureUsages = wgpu::TextureUsages::COPY_DST;

    /// Readies the renderer for a device.
    pub fn new(gpu: &Gpu) -> Result<Self, DrawError> {
        Ok(Self {
            renderer: VelloCpuRenderer::new(1, 1),
            queue: gpu.queue.clone(),
            image: RgbaImage::new(1, 1),
        })
    }

    /// Draws a scene over the whole of an `Rgba8Unorm` texture.
    pub fn render(&mut self, scene: &Scene, target: &wgpu::Texture) -> Result<(), DrawError> {
        let (width, height) = (target.width(), target.height());
        let (w, h) = (side(width)?, side(height)?);
        self.renderer
            .render_scene_into(scene, w, h, &mut self.image)
            .map_err(fault)?;
        self.queue.write_texture(
            target.as_image_copy(),
            &self.image.data,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: None,
            },
            target.size(),
        );
        Ok(())
    }

    /// Draws a scene in memory.
    pub fn render_image(
        &mut self,
        scene: &Scene,
        width: u32,
        height: u32,
    ) -> Result<RgbaImage, DrawError> {
        self.renderer
            .render_scene(scene, side(width)?, side(height)?)
            .map_err(fault)
    }
}

/// A length this renderer can draw: its own limit is far past any display's.
fn side(length: u32) -> Result<u16, DrawError> {
    u16::try_from(length).map_err(fault)
}

fn fault(fault: impl std::fmt::Display) -> DrawError {
    DrawError::Render(fault.to_string())
}
