//! The graphics device.

use crate::DrawError;

/// A graphics adapter, with the device and queue opened on it.
pub struct Gpu {
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

impl Gpu {
    /// Opens the device that can draw on the given surface.
    pub fn for_surface(
        instance: &wgpu::Instance,
        surface: &wgpu::Surface<'_>,
    ) -> Result<Self, DrawError> {
        Self::open(instance, Some(surface))
    }

    /// Opens any device.
    pub fn without_window() -> Result<Self, DrawError> {
        Self::open(&wgpu::Instance::default(), None)
    }

    fn open(
        instance: &wgpu::Instance,
        surface: Option<&wgpu::Surface<'_>>,
    ) -> Result<Self, DrawError> {
        pollster::block_on(async {
            let adapter = wgpu::util::initialize_adapter_from_env_or_default(instance, surface)
                .await
                .map_err(|fault| DrawError::NoAdapter(fault.to_string()))?;
            let (device, queue) = adapter
                .request_device(&wgpu::DeviceDescriptor {
                    required_features: adapter.features() & wgpu::Features::CLEAR_TEXTURE,
                    ..Default::default()
                })
                .await
                .map_err(|fault| DrawError::NoAdapter(fault.to_string()))?;
            Ok(Self {
                adapter,
                device,
                queue,
            })
        })
    }
}
