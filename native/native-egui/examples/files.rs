//! Files from outside, by a drop and by picking, beside a field to paste into: a small program on `native-frame` alone,
//! which `mise run look:files` drives in a compositor of its own. It says on its output what it is told, with the number
//! of the frame, so that a dialog that holds the frames up is seen.
//! `cargo run -p native-egui --example files`

use native_catalog::Resolving;
use native_egui::Options;
use native_frame::App;
use native_interface::aria::Role;
use native_interface::{Control, Kind};
use native_surface::{
    Backend, Color, Dialog, Family, Field, Files, Generic, Input, Job, NoFiles, Point, Rect, Style,
    Weight,
};
use native_view::{Page, Pressing, Ui};

/// Names of the controls.
const DRAFT: u8 = 0;
const PICK: u8 = 1;
const BRIEF: u8 = 2;
const ZONE: u8 = 3;

const INK: Color = Color::new(20, 20, 20);
const STYLE: Style = Style {
    size: 15.0,
    line: 22.0,
    color: INK,
    family: Family::Generic(Generic::SansSerif),
    weight: Weight::NORMAL,
    italic: false,
    underline: false,
    strikethrough: false,
};

#[derive(Default)]
struct Sample {
    draft: String,
    frames: u64,
    time: f64,
    /// When the ask is taken back, where it is a brief one.
    until: Option<f64>,
    /// Whether files are over the zone.
    is_over: bool,
    /// What came last, a line each.
    lines: Vec<String>,
    /// Why nothing can be picked here.
    refused: Option<String>,
}

#[derive(Clone)]
enum Act {
    Write(String),
    Pick,
    PickBriefly,
    Nothing,
    Take(Files, bool),
}

impl Sample {
    fn say(&self, what: &str) {
        println!("told [frame {}]: {what}", self.frames);
    }

    fn take(&mut self, files: Files, is_on_zone: bool) {
        self.is_over = matches!(files, Files::Over(_)) && is_on_zone;
        if let Files::Over(at) = &files {
            return self.say(&format!("over {at:?}, on the zone: {is_on_zone}"));
        }
        self.say(&format!("{files:?}, on the zone: {is_on_zone}"));
        self.lines.clear();
        if let Files::Picked(_) = &files {
            self.until = None;
        }
        match files {
            Files::Dropped {
                files: Ok(list), ..
            }
            | Files::Picked(Ok(list)) => {
                let came = list.paths().iter().map(|it| it.display().to_string());
                let refused = list.refused().iter();
                self.lines.extend(came);
                self.lines
                    .extend(refused.map(|it| format!("{}: {}", it.name, it.why)));
            }
            Files::Dropped {
                files: Err(why), ..
            }
            | Files::Picked(Err(why)) => {
                if let NoFiles::NoPicker(_) = why {
                    self.refused = Some(why.to_string());
                }
                self.lines.push(why.to_string());
            }
            // It asks for none.
            Files::Over(_) | Files::Left | Files::Placed(_) => {}
        }
    }
}

impl App for Sample {
    type Id = u8;
    type Command = Act;

    fn begin(&mut self, input: &Input, _pressing: Pressing, backend: &mut dyn Backend) {
        self.frames += 1;
        if backend.is_picking() {
            backend.wake();
            if self.frames.is_multiple_of(10) {
                println!("frame {}", self.frames);
            }
        }
        self.time = input.time;
        if self.until.take_if(|until| *until <= input.time).is_some() {
            self.say("takes the ask back");
            backend.pick(None);
        }
    }

    fn page(&self) -> Page<'_, u8, Act> {
        let mut page = Page::default();
        let (submit, urgent) = (Act::Nothing, Act::Nothing);
        page.add(DRAFT, Control::new("Draft", Kind::Area { submit, urgent }));
        let refused = self.refused.clone();
        page.add(
            PICK,
            Control {
                refused,
                ..Control::button("Add files", Act::Pick)
            },
        );
        let brief = Control::button("Ask for 2 s", Act::PickBriefly);
        page.add(BRIEF, brief);
        page.add(ZONE, Control::inert("Drop files here", Role::Group));
        page.write = Some(|_, text| Some(Act::Write(text)));
        page.files = Some(|files, on| {
            let is_on_zone = on.is_none_or(|on| on.contains(&ZONE));
            Some(Act::Take(files.clone(), is_on_zone))
        });
        page.title = "files".to_owned();
        page
    }

    fn run(&mut self, act: Act, backend: &mut dyn Backend) {
        match act {
            Act::Write(text) => {
                self.say(&format!("the field says {text:?}"));
                self.draft = text;
            }
            Act::Pick => {
                self.say("asks for files");
                backend.pick(Some(Dialog::files("Add files")));
            }
            Act::PickBriefly => {
                self.until = Some(self.time + 2.0);
                self.run(Act::Pick, backend);
            }
            Act::Nothing => {}
            Act::Take(files, is_on_zone) => self.take(files, is_on_zone),
        }
    }

    fn show(&mut self, ui: &mut Ui<'_, u8>) {
        let window = ui.window();
        ui.backend.fill(window, 0.0, Color::new(250, 250, 250));
        for (id, words, left) in [(PICK, "Add files", 10.0), (BRIEF, "Ask for 2 s", 120.0)] {
            let place = Rect::sized(Point::new(left, 10.0), 100.0, 30.0);
            ui.backend.edge(place, 4.0, 1.0, INK);
            let laid = ui.words(words, STYLE);
            ui.backend.text(Point::new(left + 10.0, 14.0), &laid, None);
            ui.place(&id, place);
        }
        let mut draft = self.draft.clone();
        let field = Field {
            text: &mut draft,
            rect: Rect::new(10.0, 50.0, window.right - 10.0, 110.0),
            style: STYLE,
            marks: (Color::new(180, 200, 255), INK),
            lines: true,
            is_short: false,
        };
        ui.backend.edge(field.rect, 4.0, 1.0, INK);
        ui.edit(&DRAFT, field);
        let zone = Rect::new(10.0, 120.0, window.right - 10.0, window.bottom - 10.0);
        if self.is_over {
            ui.backend.fill(zone, 4.0, Color::new(210, 230, 255));
        }
        ui.backend.edge(zone, 4.0, 1.0, INK);
        ui.place(&ZONE, zone);
        let words = if self.lines.is_empty() {
            "Drop files here".to_owned()
        } else {
            self.lines.join("\n")
        };
        let mut job = Job::new(words, STYLE);
        job.width = zone.width() - 20.0;
        let laid = ui.backend.lay(job);
        ui.within(zone, |ui| {
            ui.backend.text(Point::new(20.0, 130.0), &laid, None);
        });
    }
}

fn main() {
    let options = Options {
        title: "files",
        size: (640.0, 480.0),
        is_still: true,
        fonts: Resolving::start("files", Vec::new(), Vec::new()),
    };
    let ended = native_egui::open(options, |_, _| Sample::default());
    match ended {
        Ok(_) => println!("ended"),
        Err(why) => panic!("{why}"),
    }
}
