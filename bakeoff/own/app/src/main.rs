//! Proves that the window and the GPU work.
use imaging::Painter;
use own_shell::{Event, Options};

fn main() {
    let options = Options {
        title: "own".into(),
        width: 1280.0,
        height: 720.0,
    };
    let done = own_shell::run(
        options,
        |window| {
            let (w, h) = window.size();
            let canvas = own_draw::Canvas::new(window.surface(), w, h)?;
            println!("adapter {}", canvas.adapter());
            Ok::<_, own_draw::DrawError>(canvas)
        },
        |canvas, window, event| {
            match event {
                Event::Draw => {
                    let mut scene = own_draw::Scene::new();
                    let (w, h) = window.size();
                    canvas.resize(w, h);
                    let mut p = Painter::new(&mut scene);
                    p.fill_rect(
                        kurbo::Rect::new(0., 0., w.into(), h.into()),
                        peniko::Color::WHITE,
                    );
                    p.fill(
                        kurbo::Circle::new((200., 200.), 90.),
                        peniko::Color::from_rgb8(40, 90, 200),
                    )
                    .draw();
                    canvas.present(&scene, || window.before_present())?;
                }
                Event::Resized { .. } => window.request_draw(),
                Event::CloseRequested => window.close(),
                other => println!("{other:?}"),
            }
            Ok(())
        },
    );
    if let Err(fault) = done {
        eprintln!("bakeoff-own: {fault}");
        std::process::exit(1);
    }
}
