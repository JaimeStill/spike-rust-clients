//! The pictures of videos, painted by the graphics card from their three planes.
//!
//! egui paints from one texture of red, green and blue. To make that from a video's planes for each picture costs three
//! times the processor, so the card does it, by a shader of our own among egui's painting.

use eframe::egui::{PaintCallback, PaintCallbackInfo, Rect};
use eframe::egui_wgpu::{Callback, CallbackResources, CallbackTrait, RenderState};
use eframe::wgpu;
use native_surface::Film;

/// The planes on the card of each video that was painted in the last frame or this one.
#[derive(Default)]
pub struct Films {
    card: Option<Card>,
    sets: Vec<Set>,
}

/// What paints them.
struct Card {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    /// Whether what is painted on takes light as it is, and not as a screen's bytes have it.
    is_linear: bool,
}

/// Three textures and what is said of them.
struct Set {
    film: Film,
    textures: [wgpu::Texture; 3],
    said: wgpu::Buffer,
    bound: wgpu::BindGroup,
    /// Whether this frame painted it.
    is_painted: bool,
}

/// How many bytes are said of a picture to the shader: seven rows of four numbers.
const SAID: usize = 7 * 16;

impl Films {
    /// Has the window's own card paint them. Without one they are painted as other pictures are.
    pub fn paint_by(&mut self, card: &RenderState) {
        *self = Self::on(&card.device, &card.queue, card.target_format);
    }

    /// None yet: textures are one card's, and go with it.
    fn on(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        Self {
            card: Some(Card::new(device, queue, format)),
            sets: Vec::new(),
        }
    }

    /// Lets go of what the last frame didn't paint.
    pub fn start_frame(&mut self) {
        self.sets
            .retain_mut(|set| std::mem::take(&mut set.is_painted));
    }

    /// What paints this in all of `place`. `None` where the card doesn't: there is none, or the picture or its place is larger
    /// than it takes.
    pub fn paint(&mut self, film: &Film, place: Rect, scale: f32) -> Option<PaintCallback> {
        let card = self.card.as_ref()?;
        let most = card.device.limits().max_texture_dimension_2d;
        let far = [place.min.x, place.min.y, place.max.x, place.max.y];
        // A place may begin before the window and end after it, by as much as the card takes.
        let is_near = far.iter().all(|it| (it * scale).abs() < most as f32);
        let is_small = (place.width().max(place.height()) * scale) < most as f32;
        if film.size.0.max(film.size.1) > most || !is_near || !is_small {
            return None;
        }
        let known = self.sets.iter().position(|set| set.film == *film);
        let at = known.unwrap_or_else(|| {
            // The textures of the picture before it, which this frame doesn't paint any more.
            let free = |set: &Set| !set.is_painted && set.film.size == film.size;
            let free = self.sets.iter().position(free);
            let at = free.unwrap_or_else(|| {
                self.sets.push(card.set(film));
                self.sets.len() - 1
            });
            self.sets[at].film = film.clone();
            card.send(&self.sets[at]);
            at
        });
        let set = &mut self.sets[at];
        set.is_painted = true;
        let paints = Paints {
            pipeline: card.pipeline.clone(),
            bound: set.bound.clone(),
        };
        Some(Callback::new_paint_callback(place, paints))
    }
}

impl Card {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue, on: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("films.wgsl"));
        let texture = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("film"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(SAID as u64),
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                texture(2),
                texture(3),
                texture(4),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("film"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("film"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("corner"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..wgpu::PrimitiveState::default()
            },
            depth_stencil: None,
            // As `window::open` has the window: one sample, and no depth.
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("color"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(on.into())],
            }),
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("film"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..wgpu::SamplerDescriptor::default()
        });
        Self {
            device: device.clone(),
            queue: queue.clone(),
            pipeline,
            layout,
            sampler,
            is_linear: on.is_srgb(),
        }
    }

    /// New textures of its size, with nothing in them yet.
    fn set(&self, film: &Film) -> Set {
        let half = film.half();
        let textures = [film.size, half, half].map(|(width, height)| {
            self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("film"),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::R8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            })
        });
        let said = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("film"),
            size: SAID as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let views = textures
            .each_ref()
            .map(|it| it.create_view(&wgpu::TextureViewDescriptor::default()));
        let [light, blue, red] = &views;
        let entry = |binding, resource| wgpu::BindGroupEntry { binding, resource };
        let bound = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("film"),
            layout: &self.layout,
            entries: &[
                entry(0, said.as_entire_binding()),
                entry(1, wgpu::BindingResource::Sampler(&self.sampler)),
                entry(2, wgpu::BindingResource::TextureView(light)),
                entry(3, wgpu::BindingResource::TextureView(blue)),
                entry(4, wgpu::BindingResource::TextureView(red)),
            ],
        });
        Set {
            film: film.clone(),
            textures,
            said,
            bound,
            is_painted: false,
        }
    }

    /// Sends the set's picture to its textures, and how it is to be read.
    fn send(&self, set: &Set) {
        for (texture, plane) in set.textures.iter().zip(set.film.planes()) {
            let layout = wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(texture.width()),
                rows_per_image: None,
            };
            self.queue
                .write_texture(texture.as_image_copy(), plane, layout, texture.size());
        }
        self.queue
            .write_buffer(&set.said, 0, &said(&set.film, self.is_linear));
    }
}

/// What the shader is told: the rows that make its colors, and where each corner of the place is in the picture as it was sent.
fn said(film: &Film, is_linear: bool) -> Vec<u8> {
    let corners = [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)].map(|corner| {
        let (x, y) = film.turn.sent(corner);
        [x, y, f32::from(u8::from(is_linear)), 0.0]
    });
    let rows = film.colors.rows().into_iter().chain(corners);
    rows.flatten().flat_map(f32::to_ne_bytes).collect()
}

/// One picture, in its turn among what egui paints.
struct Paints {
    pipeline: wgpu::RenderPipeline,
    bound: wgpu::BindGroup,
}

impl CallbackTrait for Paints {
    fn paint(
        &self,
        info: PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        _: &CallbackResources,
    ) {
        // Not egui's own viewport, which it cuts at the window's edges: a picture half scrolled away would be squeezed.
        let place = info.viewport * info.pixels_per_point;
        pass.set_viewport(
            place.min.x,
            place.min.y,
            place.width(),
            place.height(),
            0.0,
            1.0,
        );
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bound, &[]);
        pass.draw(0..4, 0..1);
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "a test fails where one does")]
mod tests {
    use std::sync::Arc;

    use eframe::egui::pos2;
    use native_surface::{Colors, Turn};

    use super::*;

    /// The side of what is painted on.
    const SIDE: u32 = 64;
    /// The side of a patch of one color.
    const PATCH: u32 = 8;

    /// What a future gives that never waits, as wgpu's own don't outside a browser.
    fn done<T>(future: impl Future<Output = T>) -> T {
        let mut context = std::task::Context::from_waker(std::task::Waker::noop());
        let mut future = std::pin::pin!(future);
        loop {
            if let std::task::Poll::Ready(it) = future.as_mut().poll(&mut context) {
                return it;
            }
        }
    }

    /// Films on whatever card the machine has, one of software among them. On Linux that is Mesa's.
    fn films(on: wgpu::TextureFormat) -> Films {
        let instance = wgpu::Instance::default();
        let adapter = done(instance.request_adapter(&wgpu::RequestAdapterOptions::default()));
        let adapter =
            adapter.expect("no graphics card: Mesa's lavapipe is one, mesa-vulkan-drivers");
        let (device, queue) =
            done(adapter.request_device(&wgpu::DeviceDescriptor::default())).unwrap();
        Films::on(&device, &queue, on)
    }

    /// Paints it on black, and gives the pixels.
    fn painted(
        films: &mut Films,
        film: &Film,
        place: Rect,
        on: wgpu::TextureFormat,
    ) -> Vec<[u8; 4]> {
        films.start_frame();
        films.paint(film, place, 1.0).unwrap();
        let set = films.sets.iter().find(|it| it.is_painted).unwrap();
        let card = films.card.as_ref().unwrap();
        let size = wgpu::Extent3d {
            width: SIDE,
            height: SIDE,
            depth_or_array_layers: 1,
        };
        let target = card.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: on,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let read = card.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(4 * SIDE * SIDE),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = card
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..wgpu::RenderPassDescriptor::default()
        });
        let paints = Paints {
            pipeline: card.pipeline.clone(),
            bound: set.bound.clone(),
        };
        let info = PaintCallbackInfo {
            viewport: place,
            clip_rect: place,
            pixels_per_point: 1.0,
            screen_size_px: [SIDE, SIDE],
        };
        let mut pass = pass.forget_lifetime();
        paints.paint(info, &mut pass, &CallbackResources::default());
        drop(pass);
        encoder.copy_texture_to_buffer(
            target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &read,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(4 * SIDE),
                    rows_per_image: None,
                },
            },
            size,
        );
        card.queue.submit([encoder.finish()]);
        read.slice(..)
            .map_async(wgpu::MapMode::Read, |it| it.unwrap());
        card.device
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
        let bytes = read.slice(..).get_mapped_range().unwrap().to_vec();
        bytes.as_chunks::<4>().0.to_vec()
    }

    /// Patches of many colors, as wide as what is painted on and half as high.
    fn patches(turn: Turn, colors: Colors) -> Film {
        let plane = |side: u32, wide: u32, high: u32, step: u32| {
            let at = move |it: u32| {
                let (x, y) = (it % wide / side, it / wide / side);
                u8::try_from(20 + (x * step + y * 37) % 210).unwrap()
            };
            (0..wide * high).map(at)
        };
        let light = plane(PATCH, SIDE, SIDE / 2, 29);
        let blue = plane(PATCH / 2, SIDE / 2, SIDE / 4, 53);
        let red = plane(PATCH / 2, SIDE / 2, SIDE / 4, 71);
        Film {
            size: (SIDE, SIDE / 2),
            turn,
            colors,
            pixels: Arc::new(light.chain(blue).chain(red).collect::<Vec<u8>>()),
        }
    }

    fn colors(is_full: bool) -> Colors {
        Colors {
            red: if is_full { 0.299 } else { 0.2126 },
            blue: if is_full { 0.114 } else { 0.0722 },
            is_full,
        }
    }

    /// The same as [`Film::level`], whose numbers are tested, in the middle of each patch.
    fn is_as_the_level(film: &Film, on: wgpu::TextureFormat, light: impl Fn(u8) -> u8) {
        let mut films = films(on);
        let level = film.level(film.shown());
        let (wide, high) = level.size;
        let place = Rect::from_min_max(pos2(0.0, 0.0), pos2(wide as f32, high as f32));
        let came = painted(&mut films, film, place, on);
        for y in (PATCH / 2..high).step_by(PATCH as usize) {
            for x in (PATCH / 2..wide).step_by(PATCH as usize) {
                let own = came[(y * SIDE + x) as usize];
                let at = 4 * (y * wide + x) as usize;
                let expected = &level.pixels[at..at + 4];
                let is_near = |(own, it): (&u8, &u8)| own.abs_diff(light(*it)) <= 1;
                assert!(
                    own[..3].iter().zip(expected).all(is_near) && own[3] == 255,
                    "{own:?} for {expected:?} at {x} {y} of {film:?} {:?}",
                    film.turn
                );
            }
        }
    }

    #[test]
    fn the_card_paints_the_same_colors_in_the_same_places() {
        for is_full in [false, true] {
            for quarters in 0..4 {
                for is_mirrored in [false, true] {
                    let turn = Turn {
                        quarters,
                        is_mirrored,
                    };
                    let film = patches(turn, colors(is_full));
                    is_as_the_level(&film, wgpu::TextureFormat::Rgba8Unorm, |it| it);
                }
            }
        }
        // On what takes light as it is, the bytes of a screen are still the same, since it makes them of it.
        let film = patches(Turn::default(), colors(false));
        is_as_the_level(&film, wgpu::TextureFormat::Rgba8UnormSrgb, |it| it);
    }

    #[test]
    fn a_picture_that_is_half_outside_shows_its_other_half_as_large() {
        let on = wgpu::TextureFormat::Rgba8Unorm;
        let film = patches(Turn::default(), colors(true));
        let mut films = films(on);
        let place = |x: f32, y: f32| {
            Rect::from_min_max(pos2(x, y), pos2(x + SIDE as f32, y + SIDE as f32 / 2.0))
        };
        let whole = painted(&mut films, &film, place(0.0, 0.0), on);
        let moved = painted(&mut films, &film, place(-16.0, -8.0), on);
        for y in 0..SIDE / 2 - 8 {
            for x in 0..SIDE - 16 {
                let at = |x: u32, y: u32| (y * SIDE + x) as usize;
                assert_eq!(moved[at(x, y)], whole[at(x + 16, y + 8)], "{x} {y}");
            }
        }
    }

    #[test]
    fn the_next_picture_takes_the_textures_of_the_one_before_and_another_size_its_own() {
        let mut films = films(wgpu::TextureFormat::Rgba8Unorm);
        let place = Rect::from_min_max(pos2(0.0, 0.0), pos2(9.0, 9.0));
        let new = || patches(Turn::default(), colors(true));
        let small = Film {
            size: (2, 2),
            pixels: Arc::new(vec![7; 6]),
            ..new()
        };
        let mut show = |all: &[&Film]| {
            films.start_frame();
            for film in all {
                assert!(films.paint(film, place, 1.0).is_some());
            }
            let sets = films.sets.iter().map(|set| set.textures[0].clone());
            sets.collect::<Vec<_>>()
        };
        let (one, two, three) = (new(), new(), new());
        let first = show(&[&one]);
        assert_eq!(show(&[&one]), first, "the same picture");
        assert_eq!(show(&[&two]), first, "the next one");
        // Two at once, and each has its own.
        let both = show(&[&two, &three]);
        assert_eq!((both.len(), &both[0]), (2, &first[0]));
        // Another size in the middle, and the old textures go.
        assert_eq!(show(&[&small]).len(), 3);
        let small = show(&[&small]);
        assert_eq!(small.len(), 1);
        assert!(!both.contains(&small[0]));
        // The player goes.
        show(&[]);
        assert!(show(&[]).is_empty());
    }

    #[test]
    fn what_the_card_doesnt_take_is_left_to_the_other_way() {
        let film = patches(Turn::default(), colors(true));
        let place = |side: f32| Rect::from_min_max(pos2(0.0, 0.0), pos2(side, side));
        assert!(Films::default().paint(&film, place(9.0), 1.0).is_none());
        let mut films = films(wgpu::TextureFormat::Rgba8Unorm);
        let most = films
            .card
            .as_ref()
            .unwrap()
            .device
            .limits()
            .max_texture_dimension_2d;
        // Its own size as a place is taken; a longer one isn't, nor one as far away.
        let side = most as f32;
        let across = |from: f32, to: f32| Rect::from_min_max(pos2(from, 0.0), pos2(to, 9.0));
        assert!(
            films
                .paint(&film, across(-0.6 * side, 0.6 * side), 1.0)
                .is_none()
        );
        assert!(
            films
                .paint(&film, across(1.1 * side, 1.2 * side), 1.0)
                .is_none()
        );
        assert!(films.paint(&film, across(0.0, 9.0), side).is_none());
        let long = Film {
            size: (most + 1, 1),
            pixels: Arc::new(vec![0; most as usize * 2 + 3]),
            ..film
        };
        assert!(films.paint(&long, place(9.0), 1.0).is_none());
        assert!(films.sets.is_empty());
    }
}
