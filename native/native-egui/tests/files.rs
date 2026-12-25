//! Files dropped by way of winit, as X11, Windows and macOS have it: told without a place, and looked at on a real disk.

use eframe::egui::{DroppedFile, HoveredFile};
use native_egui::testing::{Shown as _, Window, open};
use native_frame::App;
use native_surface::{Backend, Files, Unfit};
use native_view::{Page, Ui};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Notes what it is told of files.
#[derive(Default)]
struct Sheet(Vec<Files>);

impl App for Sheet {
    type Id = u8;
    type Command = Files;

    fn page(&self) -> Page<'_, u8, Files> {
        let mut page = Page::default();
        page.files = Some(|files, _| Some(files.clone()));
        page
    }

    fn run(&mut self, files: Files, _backend: &mut dyn Backend) {
        self.0.push(files);
    }

    fn show(&mut self, _ui: &mut Ui<'_, u8>) {}
}

/// As egui-winit has a dropped file.
#[derive(Debug)]
struct Dropped(PathBuf);

impl DroppedFile for Dropped {
    fn path(&self) -> &Path {
        &self.0
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        Err("nothing reads a file here".to_owned())
    }
}

fn told(window: &mut Window<Sheet>) -> Vec<Files> {
    window.run_steps(2);
    std::mem::take(&mut window.app().0)
}

#[test]
fn files_dropped_by_winit_are_told_and_looked_at() {
    let top = Path::new(env!("CARGO_TARGET_TMPDIR")).join("dropped");
    _ = fs::remove_dir_all(&top);
    fs::create_dir_all(top.join("folder")).unwrap();
    let names = ["a b.txt", "日本.txt", "folder", "gone"].map(|name| top.join(name));
    for name in &names[..2] {
        fs::write(name, "x").unwrap();
    }

    let mut window = open((200.0, 100.0), Sheet::default());
    let over = |window: &mut Window<Sheet>, is_over: bool| {
        let files = if is_over {
            vec![HoveredFile::default()]
        } else {
            Vec::new()
        };
        window.input_mut().hovered_files = files;
    };
    over(&mut window, true);
    assert_eq!(told(&mut window), [Files::Over(None)], "told once");
    over(&mut window, false);
    assert_eq!(told(&mut window), [Files::Left]);
    over(&mut window, true);
    assert_eq!(told(&mut window), [Files::Over(None)]);

    // As they are dropped, they are over it no more.
    over(&mut window, false);
    for name in &names {
        let file = Arc::new(Dropped(name.clone()));
        window.input_mut().dropped_files.push(file);
    }
    // Far longer than a disk takes, whatever else the machine does.
    let end = Instant::now() + Duration::from_secs(20);
    let came = loop {
        let told = told(&mut window);
        if !told.is_empty() || Instant::now() > end {
            break told;
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    let [
        Files::Dropped {
            files: Ok(list),
            at: None,
        },
    ] = &came[..]
    else {
        panic!("{came:?}");
    };
    assert_eq!(list.paths(), &names[..2]);
    let refused: Vec<_> = list.refused().iter().map(|it| it.why).collect();
    assert_eq!(refused, [Unfit::Folder, Unfit::Gone]);
    assert_eq!(told(&mut window), [], "told once");
    fs::remove_dir_all(&top).unwrap();
}
