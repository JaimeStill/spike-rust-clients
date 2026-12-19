//! Temporary: which adapter a machine gives, and what Vello does on it.
#![allow(clippy::unwrap_used, clippy::print_stdout, reason = "a diagnosis")]

use imaging::Painter;
use imaging::record::Scene;
use imaging::render::ImageRenderer;
use imaging_vello::VelloRenderer;
use kurbo::Rect;

fn open(print: bool) -> (wgpu::Device, wgpu::Queue) {
    pollster::block_on(async {
        let instance = wgpu::Instance::default();
        if print {
            for adapter in instance.enumerate_adapters(wgpu::Backends::all()).await {
                println!("adapter: {:?}", adapter.get_info());
            }
        }
        let adapter = wgpu::util::initialize_adapter_from_env_or_default(&instance, None)
            .await
            .unwrap();
        if print {
            println!("chosen: {:?}", adapter.get_info());
        }
        adapter.request_device(&Default::default()).await.unwrap()
    })
}

/// `diag THREADS FRAMES`: each thread opens a device of its own and draws that many frames.
fn main() {
    let arg = |n: usize| {
        std::env::args()
            .nth(n)
            .map_or(1, |a| a.parse::<u32>().unwrap())
    };
    let (threads, frames) = (arg(1), arg(2));
    drop(open(true));
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(move || {
                let (device, queue) = open(false);
                let mut renderer = VelloRenderer::new(device, queue).unwrap();
                for frame in 0..frames {
                    let mut scene = Scene::new();
                    let edge = f64::from(frame % 400) + 10.0;
                    Painter::new(&mut scene)
                        .fill_rect(Rect::new(5.0, 5.0, edge, edge), peniko::Color::WHITE);
                    renderer.render_source(&mut &scene, 640, 480).unwrap();
                }
            });
        }
    });
    println!("done: {threads} threads, {frames} frames each");
}
