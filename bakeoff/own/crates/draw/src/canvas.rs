//! A window's surface, and the frames presented on it.

use crate::DrawError;
use crate::backend::Backend;
use crate::gpu::Gpu;
use imaging::record::Scene;
use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use std::fmt::Debug;
use std::time::{Duration, Instant};
use wgpu::util::TextureBlitter;

/// A window to draw on.
pub struct Canvas {
    gpu: Gpu,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    picture: wgpu::Texture,
    blitter: TextureBlitter,
    backend: Backend,
}

impl Canvas {
    /// Opens the GPU for a window of the given size in pixels.
    ///
    /// # Errors
    ///
    /// When no adapter can draw on the window.
    pub fn new<W>(window: W, width: u32, height: u32) -> Result<Self, DrawError>
    where
        W: HasWindowHandle + HasDisplayHandle + Debug + Clone + Send + Sync + 'static,
    {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::from_env().unwrap_or_default(),
            flags: wgpu::InstanceFlags::from_build_config().with_env(),
            backend_options: wgpu::BackendOptions::from_env_or_default(),
            memory_budget_thresholds: wgpu::MemoryBudgetThresholds::default(),
            display: Some(Box::new(window.clone())),
        });
        let surface = instance
            .create_surface(window)
            .map_err(|fault| DrawError::Surface(fault.to_string()))?;
        let gpu = Gpu::for_surface(&instance, &surface)?;
        let capabilities = surface.get_capabilities(&gpu.adapter);
        // The scene's colors are encoded already, so the surface must not encode them again.
        let format = capabilities
            .formats
            .into_iter()
            .find(|format| !format.is_srgb())
            .ok_or_else(|| DrawError::Surface("it takes no 8-bit format".to_owned()))?;
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: width.max(1),
            height: height.max(1),
            present_mode: wgpu::PresentMode::AutoVsync,
            desired_maximum_frame_latency: 2,
            alpha_mode: wgpu::CompositeAlphaMode::Auto,
            view_formats: Vec::new(),
            color_space: wgpu::SurfaceColorSpace::Auto,
        };
        surface.configure(&gpu.device, &config);
        Ok(Self {
            picture: picture(&gpu.device, &config),
            blitter: TextureBlitter::new(&gpu.device, format),
            backend: Backend::new(&gpu)?,
            gpu,
            surface,
            config,
        })
    }

    /// The adapter's name, driver, and interface.
    pub fn adapter(&self) -> String {
        let info = self.gpu.adapter.get_info();
        format!("{} ({}, {})", info.name, info.backend, info.driver)
    }

    /// Takes the window's new size in pixels.
    pub fn resize(&mut self, width: u32, height: u32) {
        if width > 0 && height > 0 && (width, height) != (self.config.width, self.config.height) {
            (self.config.width, self.config.height) = (width, height);
            self.surface.configure(&self.gpu.device, &self.config);
            self.picture = picture(&self.gpu.device, &self.config);
        }
    }

    /// Draws a scene and presents it, calling `before_present` just before. Returns how long the
    /// drawing took, without the wait for the window, or `None` where a hidden window had no room
    /// for a frame.
    ///
    /// # Errors
    ///
    /// When the surface is lost, or the renderer refuses the scene.
    pub fn present(
        &mut self,
        scene: &Scene,
        before_present: impl FnOnce(),
    ) -> Result<Option<Duration>, DrawError> {
        let Some(frame) = self.acquire()? else {
            return Ok(None);
        };
        let started = Instant::now();
        self.backend.render(scene, &self.picture)?;
        let view = wgpu::TextureViewDescriptor::default();
        let mut encoder = self.gpu.device.create_command_encoder(&Default::default());
        self.blitter.copy(
            &self.gpu.device,
            &mut encoder,
            &self.picture.create_view(&view),
            &frame.texture.create_view(&view),
        );
        self.gpu.queue.submit([encoder.finish()]);
        let took = started.elapsed();
        before_present();
        self.gpu.queue.present(frame);
        Ok(Some(took))
    }

    fn acquire(&self) -> Result<Option<wgpu::SurfaceTexture>, DrawError> {
        use wgpu::CurrentSurfaceTexture::{Occluded, Suboptimal, Success, Timeout};
        match self.surface.get_current_texture() {
            Success(frame) | Suboptimal(frame) => return Ok(Some(frame)),
            Timeout | Occluded => return Ok(None),
            _ => self.surface.configure(&self.gpu.device, &self.config),
        }
        match self.surface.get_current_texture() {
            Success(frame) | Suboptimal(frame) => Ok(Some(frame)),
            Timeout | Occluded => Ok(None),
            fault => Err(DrawError::Surface(format!("{fault:?}"))),
        }
    }
}

/// The texture the renderer draws into: a window's own textures don't allow what it needs.
fn picture(device: &wgpu::Device, config: &wgpu::SurfaceConfiguration) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("picture"),
        size: wgpu::Extent3d {
            width: config.width,
            height: config.height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        usage: Backend::USAGES | wgpu::TextureUsages::TEXTURE_BINDING,
        format: wgpu::TextureFormat::Rgba8Unorm,
        view_formats: &[],
    })
}
