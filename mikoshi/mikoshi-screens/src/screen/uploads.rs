//! The upload dialog: what goes where, the place to drop files, those that wait for the person's word, and how each
//! upload stands. And what comes from the system's dialog for files, on its way back to the state.

use super::card::SAVES;
use super::dialog::{Inside, Part};
use super::page::Leave;
use super::{Command, Id, Region, Screen};
use crate::Feed;
use mikoshi_domain::items::size_in_words;
use mikoshi_state::command::{Command as Asked, Refusal};
use mikoshi_state::dialog::Dialog;
use mikoshi_state::focus::{Focus, InDialog, InView};
use mikoshi_state::handed::{Handed, Listed, ListedFile, ListedId, NotTaken};
use mikoshi_state::uploads::{Stage, Upload, UploadId};
use mikoshi_state::view::Playback;
use native_components::{flow, glyph_button_size, label_size, link_size, progress_height};
use native_surface::{Event, FileList, Files, Input, NoFiles, Point, Rect, Style, Wheel};
use native_view::{Page, Ui};
use std::path::PathBuf;

/// What the place to drop files says, before the button that asks for some.
pub(super) const DROP: &str = "Drop files here, or";
/// What is said over everything while files are over the window.
const HERE: &str = "Drop here. The files are listed first, and nothing is uploaded yet.";
/// What stands over what isn't taken.
const NOT_TAKEN: &str = "Not taken:";
/// How many of those are named.
const NAMED: usize = 10;
/// How much room a file's name needs beside its buttons, in em. Where there is less they stand under it.
const NAME: f32 = 14.0;

/// Whether an upload is of a kind.
type Is = fn(&Upload) -> bool;

/// What came from outside as the state takes it.
fn handed(files: &FileList, was_picked: bool) -> Handed {
    let refused = files.refused().iter();
    let refused = refused.map(|it| NotTaken::new(&it.name, it.why.to_string()));
    let (files, refused) = (files.paths().to_vec(), refused.collect());
    if was_picked {
        Handed::picked(files, refused)
    } else {
        Handed::dropped(files, refused)
    }
}

/// The command that takes files from outside. An ask that was taken back went with its dialog, and one that has opened
/// since may have asked anew, so its end is nobody's.
pub(super) fn take(files: &Files, _on: Option<&[Id]>) -> Option<Command> {
    match files {
        Files::Picked(Err(NoFiles::TakenBack)) => None,
        _ => Some(Command::Files(files.clone())),
    }
}

impl<F: Feed> Screen<F> {
    /// Ends saying what a drop does once the person does something with the pointer, its wheel, a key or a tool, which no drag
    /// lets them: a system may end one without a word.
    pub(super) fn end_over(&mut self, input: &Input) {
        let is_theirs = |it: &Event| {
            matches!(
                it,
                Event::Key(_)
                    | Event::Tab { .. }
                    | Event::Moved(_)
                    | Event::Down { .. }
                    | Event::Asked(..)
            )
        };
        let has_turned = input.wheel != Wheel::default();
        self.is_over &= !has_turned && !input.events.iter().any(is_theirs);
    }

    /// What a drop does with the files that are over the window: where they'd be listed, or why nothing takes them.
    pub(super) fn said_of_over(&self) -> Option<String> {
        let state = self.feed.state();
        // Whether files are taken doesn't rest on which.
        let one = Handed::dropped(Vec::new(), vec![NotTaken::new("", "")]);
        let check = self.is_over.then(|| state.check(&Asked::Take(one)));
        Some(match check? {
            Ok(()) => HERE.to_owned(),
            Err(why) => format!("Files can't be dropped here now. {why}"),
        })
    }

    /// Takes files from outside, or tells why none came.
    pub(super) fn take_files(&mut self, files: Files) {
        self.is_over = matches!(files, Files::Over(_));
        let (files, was_picked) = match files {
            Files::Over(_) | Files::Left => return,
            Files::Dropped { files, .. } => (files, false),
            Files::Picked(files) => (files, true),
            Files::Placed(place) => return self.take_place(place),
        };
        match files {
            Ok(files) => self.ask(Asked::Take(handed(&files, was_picked))),
            // A person who closed the system's dialog wants nothing, and the ask has its answer. Refused, it was ended by
            // another context's being chosen.
            Err(NoFiles::Cancelled) if was_picked => {
                let _ = self
                    .feed
                    .run(Asked::Take(Handed::picked(Vec::new(), Vec::new())));
            }
            Err(NoFiles::Cancelled) => {}
            Err(why) => {
                let mut said = format!("{why}.");
                if let NoFiles::NoPicker(_) = why {
                    said.push_str(" Files can still be dropped here.");
                }
                // The open dialog says it where it asks for files, and covers nothing with it.
                let nothing = Asked::Take(Handed::nothing(said.clone(), was_picked));
                if self.feed.run(nothing).is_err() {
                    self.tell_once(&said);
                }
            }
        }
    }

    /// Saves what was asked for to the place that the person chose, or tells why it isn't saved.
    fn take_place(&mut self, place: Result<PathBuf, NoFiles>) {
        let Some(item) = self.placing.take() else {
            return;
        };
        let name = &item.name;
        let said = match place {
            Ok(to) => {
                let name = name.clone();
                let save = Asked::Save(item, to);
                if self.feed.state().check(&save) != Err(Refusal::NotThere) {
                    return self.ask(save);
                }
                // It was refused, or went, while the dialog was open, which says nothing of it.
                format!("{name} wasn't saved: it can't be read any more.")
            }
            // The program did it, and no person.
            Err(NoFiles::TakenBack) => return,
            Err(NoFiles::Cancelled) => format!("{name} wasn't saved: no place was chosen."),
            Err(NoFiles::NoPicker(remedy)) => format!(
                "{name} wasn't saved. This system names no folder for downloads, and has no dialog to choose a place in. {remedy}."
            ),
            Err(NoFiles::Failed(why)) => format!("{name} wasn't saved: {why}."),
            Err(_) => format!("{name} wasn't saved: no place came."),
        };
        self.tell_once(&said);
    }

    /// What has just come to the dialog, once: what isn't taken of it and the first file, the uploads that have just begun, or
    /// why nothing came. Why something
    /// failed goes before all of it, in any dialog that has it in its body. The focus stays where it is, and a tool is told in
    /// words.
    pub(super) fn just_came(&mut self, inside: &Inside) -> Option<Vec<Id>> {
        if std::mem::take(&mut self.has_trouble_come) && inside.words(Region::Trouble).is_some() {
            return Some(vec![Id::Region(Region::Trouble)]);
        }
        let came = self.came.take()?;
        if came.is_nothing {
            return Some(vec![Id::Region(Region::NoFiles)]);
        }
        let refused = came.is_refused.then_some(Region::NotTaken);
        let first = came.first.map(Region::Waiting);
        let begun = came.begun.map(|id| [Region::Tally, Region::Upload(id)]);
        let begun = begun.into_iter().flatten();
        let came = refused.into_iter().chain(first).chain(begun);
        let came = came.map(Id::Region);
        Some(came.collect())
    }

    /// How many listed files have a name that doesn't show, though the button sends those too.
    pub(super) fn names_left(&self) -> Option<String> {
        Some(match self.feed.state().rows_of_files().files_left {
            0 => return None,
            1 => "1 name doesn't show".to_owned(),
            left => format!("{left} names don't show"),
        })
    }

    /// Tells why something came to nothing, which only this attempt can show.
    pub(super) fn tell_once(&mut self, why: &str) {
        self.refused = None;
        self.refusal.tell(why.to_owned());
    }

    /// How an upload stands, with where it goes where that is another context than the one chosen now.
    fn standing_of(&self, upload: &Upload) -> String {
        let mut said = vec![upload.to_string()];
        if upload.is_over() {
            said.extend(upload.length().map(size_in_words));
        } else if let Some((sent, all)) = upload.sent() {
            said.push(format!("{} of {}", size_in_words(sent), size_in_words(all)));
        }
        said.extend(self.feed.state().goes_into(upload));
        said.join(" \u{b7} ")
    }

    /// What a tool is told of an upload: its file, all of its name, and how it stands.
    pub(super) fn upload_said(&self, id: UploadId) -> String {
        let upload = self.feed.state().upload(id);
        upload.map_or(String::new(), |it| {
            format!("{}: {}", it.said(), self.standing_of(it))
        })
    }

    /// The name of a file that waits for the person's word, all of it, with its folder where that tells it from another.
    pub(super) fn waiting_said(&self, id: ListedId) -> String {
        let files = self
            .feed
            .state()
            .files_listed()
            .map_or(&[][..], Listed::files);
        let file = files.iter().find(|it| it.id() == id);
        file.map_or(String::new(), ListedFile::said)
    }

    /// How many uploads there are of each kind, where there are several.
    pub(super) fn tally(&self) -> Option<String> {
        let uploads = self.feed.state().uploads();
        if uploads.len() < 2 || self.feed.state().files_listed().is_none() {
            return None;
        }
        let kinds: [(&str, Is); 4] = [
            ("under way", |it| !it.is_over() && !it.is_stopped()),
            ("paused", |it| *it.stage() == Stage::Paused),
            ("failed", Upload::has_failed),
            ("done", |it| it.is_over() && !it.has_failed()),
        ];
        let said = kinds.into_iter().filter_map(|(kind, is_it)| {
            let count = uploads.iter().filter(|it| is_it(it)).count();
            (count > 0).then(|| format!("{count} {kind}"))
        });
        Some(said.collect::<Vec<_>>().join(", "))
    }

    /// Why the last ask for files, or the last drop, brought none.
    pub(super) fn no_files(&self) -> Option<&str> {
        match self.feed.state().dialog() {
            Some(Dialog::Upload { adding, .. }) => adding.no_files(),
            _ => None,
        }
    }

    /// What wasn't taken, what came last first, and why, a line each.
    pub(super) fn not_taken(&self) -> Option<String> {
        let (refused, more) = self.feed.state().files_listed()?.refused();
        if refused.is_empty() {
            return None;
        }
        let named = refused.iter().take(NAMED);
        let named = named.map(|it| format!("{}: {}.", it.name(), it.why()));
        let mut lines = vec![NOT_TAKEN.to_owned()];
        lines.extend(named);
        let more = more + refused.len().saturating_sub(NAMED);
        if more > 0 {
            lines.push(format!("and {more} more"));
        }
        Some(lines.join("\n"))
    }

    /// What a button says whose name has that of a file or an answer in it, which stands beside it.
    pub(super) fn short(&self, id: &Id) -> Option<&'static str> {
        let state = self.feed.state();
        let control = match id {
            // The item's name stands over its pages, and over the card.
            Id::View(InView::Save) if self.pdf().is_some() || self.has_card() => {
                return Some(if self.is_saving() { SAVES[1] } else { SAVES[0] });
            }
            Id::View(InView::OpenCopy) => return self.opens(),
            Id::View(InView::Play) if self.playback() == Some(Playback::Unasked) => {
                return Some("Play");
            }
            Id::Dialog(control) => control,
            _ => return None,
        };
        Some(match control {
            InDialog::Pause(id) => match state.upload(*id)?.stage() {
                Stage::Paused => "Go on",
                Stage::Failed(_) => "Try again",
                _ => "Pause",
            },
            InDialog::Cancel(id) if state.upload(*id)?.is_over() => "Clear",
            InDialog::Cancel(_) => "Cancel",
            InDialog::ClearRefused => "Clear",
            InDialog::Answer(seq) => self.saves_answer(*seq),
            _ => return None,
        })
    }

    /// Declares what is beneath the tree of contexts, in the state's order: each row says of its file what a person sees of
    /// it, before what can be done with it.
    pub(super) fn declare_uploads(
        &self,
        page: &mut Page<'_, Id, Command>,
        controls: &[Focus],
        leave: Leave<'_>,
    ) {
        let mut last = None;
        let mut has_listing = false;
        for at in controls {
            let is_listing = matches!(
                at,
                Focus::Dialog(InDialog::LeaveAllOut | InDialog::LeaveOut(_))
            );
            if is_listing && !std::mem::replace(&mut has_listing, true) {
                self.declare_said(page, [(Region::Listing, true)]);
            }
            let row = match at {
                Focus::Dialog(InDialog::Choose) => Some(Region::Drop),
                Focus::Dialog(InDialog::LeaveOut(file)) => Some(Region::Waiting(*file)),
                Focus::Dialog(
                    InDialog::Uploaded(id) | InDialog::Pause(id) | InDialog::Cancel(id),
                ) => Some(Region::Upload(*id)),
                _ => None,
            };
            if let Some(row) = row.filter(|row| last != Some(*row)) {
                let is_first =
                    matches!(row, Region::Upload(_)) && !matches!(last, Some(Region::Upload(_)));
                self.declare_said(page, [(Region::Tally, is_first && self.tally().is_some())]);
                self.declare_said(page, [(row, true)]);
                last = Some(row);
            }
            self.declare_control(page, at, leave);
            if *at == Focus::Dialog(InDialog::Choose) {
                let said = [
                    (Region::NoFiles, self.no_files().is_some()),
                    (Region::NotTaken, self.not_taken().is_some()),
                ];
                self.declare_said(page, said);
            }
        }
    }

    /// Lays out the dialog.
    pub(super) fn upload(&self, ui: &mut Ui<'_, Id>, (width, room): (f32, f32)) -> Inside {
        let theme = &self.theme;
        let gap = theme.space.xs;
        let mut inside = Inside::default();
        if let Some(subject) = self.subject_drawn(width) {
            inside.say(Region::Subject, ui.backend.lay(subject), gap);
        }
        let place = Rect::sized(
            Point::new(0.0, inside.next(gap)),
            width,
            self.picker_height(ui, room),
        );
        inside.add(place, Part::Picker);
        if let Some(trouble) = ui.control(&Id::Region(Region::Trouble)) {
            let words = self.lines(ui, &trouble.name, theme.reading(theme.danger.ink), width);
            inside.say(Region::Trouble, words, gap);
        }
        self.drop_place(ui, &mut inside, width);
        if let Some(said) = self.not_taken() {
            let words = self.lines(ui, &said, theme.small(theme.danger.ink), width);
            inside.say(Region::NotTaken, words, gap);
            let clear = Id::Dialog(InDialog::ClearRefused);
            let size = label_size(ui, theme, self.short(&clear).unwrap_or_default());
            let at = Point::new(0.0, inside.next(theme.space.xs3));
            inside.put(clear, Rect::sized(at, size.0, size.1));
        }
        let rows = self.feed.state().rows_of_files();
        if !rows.files.is_empty() {
            // Else the first would read as one more that isn't taken.
            inside.grow(inside.next(theme.space.xs));
        }
        self.listed_over(ui, &mut inside, width);
        for file in rows.files {
            self.waiting(ui, &mut inside, file, width);
        }
        let more = |control| {
            let id = Id::Dialog(control);
            ui.control(&id).map(|_| id)
        };
        let (files, uploads) = (more(InDialog::MoreFiles), more(InDialog::MoreUploads));
        if let Some(more) = files {
            self.flown(ui, &mut inside, &[more], width);
        }
        if let Some(last) = rows.last {
            self.waiting(ui, &mut inside, last, width);
        }
        if let Some(tally) = self.tally() {
            let words = self.lines(ui, &tally, theme.reading(theme.ink), width);
            inside.say(Region::Tally, words, theme.space.s);
        }
        for upload in rows.uploads {
            self.upload_row(ui, &mut inside, upload, width);
        }
        if let Some(more) = uploads {
            self.flown(ui, &mut inside, &[more], width);
        }
        inside
    }

    /// The place to drop files, which has the button that asks for some, and why that can't.
    fn drop_place(&self, ui: &mut Ui<'_, Id>, inside: &mut Inside, width: f32) {
        let theme = &self.theme;
        let (pad, gap) = (theme.space.s, theme.space.xs2);
        let across = width - 2.0 * pad;
        let choose = Id::Dialog(InDialog::Choose);
        let words = self.lines(ui, DROP, theme.reading(theme.ink), across);
        let sizes = [
            (words.width.ceil(), words.height),
            self.size(ui, &choose, across),
        ];
        let top = inside.next(theme.space.xs);
        let body = Rect::new(pad, top + pad, width - pad, top + pad);
        let (places, mut bottom) = flow(body, (gap, gap), sizes);
        let why = ui.control(&choose).and_then(|it| it.refused.as_ref());
        let why = why.map(|why| self.lines(ui, why, theme.small(theme.muted), across));
        let at = Point::new(pad, bottom + gap);
        if let Some(why) = &why {
            bottom = at.y + why.height;
        }
        if let Some(none) = self.no_files() {
            let words = self.lines(ui, none, theme.small(theme.danger.ink), across);
            let at = Point::new(pad, bottom + gap);
            bottom = at.y + words.height;
            let place = Rect::sized(at, words.width.ceil(), words.height);
            inside.add(place, Part::Words(Region::NoFiles, words));
        }
        let around = Rect::new(0.0, top, width, bottom + pad);
        inside.add(around, Part::Edge);
        if let [said, button] = places[..] {
            // In the middle, as the web client's are, together or each on its own line.
            let spare = |right: f32| ((body.right - right) / 2.0).max(0.0).round();
            let is_beside = button.left > said.left;
            let of_button = spare(button.right);
            let of_said = if is_beside {
                of_button
            } else {
                spare(said.right)
            };
            let (said, button) = (said.moved(of_said, 0.0), button.moved(of_button, 0.0));
            inside.add(said, Part::Words(Region::Drop, words));
            inside.put(choose, button);
        }
        if let Some(why) = why {
            // The button is told with it.
            inside.add(
                Rect::sized(at, why.width.ceil(), why.height),
                Part::Said(why),
            );
        }
    }

    /// How many files are listed, over them, and the button that takes them all off the list, beside that or beneath.
    fn listed_over(&self, ui: &mut Ui<'_, Id>, inside: &mut Inside, width: f32) {
        let Some(said) = self.feed.state().listing_said() else {
            return;
        };
        let theme = &self.theme;
        let all = Id::Dialog(InDialog::LeaveAllOut);
        let button = ui.control(&all).map(|_| self.size(ui, &all, width));
        let wide = button.map_or(0.0, |(wide, _)| wide + theme.space.xs);
        let is_beside = width - wide >= theme.em(NAME);
        let across = if is_beside { width - wide } else { width };
        let words = self.lines(ui, &said, theme.small(theme.muted), across);
        let top = inside.next(theme.space.xs);
        let high = button.map_or(0.0, |(_, high)| high);
        let down = if is_beside {
            ((high - words.height) / 2.0).round().max(0.0)
        } else {
            0.0
        };
        let at = Point::new(0.0, top + down);
        let place = Rect::sized(at, words.width.ceil(), words.height);
        inside.add(place, Part::Words(Region::Listing, words));
        if let Some((wide, high)) = button {
            let at = if is_beside {
                Point::new(width - wide, top)
            } else {
                Point::new(0.0, inside.next(theme.space.xs3))
            };
            inside.put(all, Rect::sized(at, wide, high));
        }
    }

    /// The folder a file is in, beneath its name, where another is called the same.
    fn folder(&self, ui: &mut Ui<'_, Id>, inside: &mut Inside, folder: Option<&str>, width: f32) {
        if let Some(folder) = folder {
            let style = self.theme.small(self.theme.muted);
            let words = self.lines(ui, &format!("in {folder}"), style, width);
            let at = Point::new(0.0, inside.next(0.0));
            let place = Rect::sized(at, words.width.ceil(), words.height);
            inside.add(place, Part::Said(words));
        }
    }

    /// A file that waits for the person's word, and the button that takes it off the list. Its name shows whole, on as many
    /// lines as it needs: a name that is cut hides its end, and with it what kind of file it is.
    fn waiting(&self, ui: &mut Ui<'_, Id>, inside: &mut Inside, file: &ListedFile, width: f32) {
        let theme = &self.theme;
        let style = theme.reading(theme.ink);
        let line = style.line;
        let (wide, high) = glyph_button_size(ui, theme, None);
        let top = inside.next(theme.space.xs3);
        let first = high.max(line);
        let across = (width - wide - theme.space.xs).max(1.0);
        let words = self.lines(ui, file.name(), style, across);
        let at = Point::new(0.0, top + ((first - line) / 2.0).round());
        let place = Rect::sized(at, words.width.ceil(), words.height);
        inside.add(place, Part::Words(Region::Waiting(file.id()), words));
        self.folder(ui, inside, file.folder(), across);
        let at = Point::new(width - wide, top + ((first - high) / 2.0).round());
        let id = Id::Dialog(InDialog::LeaveOut(file.id()));
        inside.put(id, Rect::sized(at, wide, high));
    }

    /// An upload: its file's name, whole too, what can be done with it beside that or beneath, how far it is, and how it stands.
    fn upload_row(&self, ui: &mut Ui<'_, Id>, inside: &mut Inside, upload: &Upload, width: f32) {
        let theme = &self.theme;
        let gap = theme.space.xs2;
        let of = |control| Id::Dialog(control);
        let id = upload.id();
        let region = Region::Upload(id);
        let mut buttons = Vec::new();
        for button in [of(InDialog::Pause(id)), of(InDialog::Cancel(id))] {
            if let Some(said) = self
                .short(&button)
                .filter(|_| ui.control(&button).is_some())
            {
                buttons.push((button, label_size(ui, theme, said)));
            }
        }
        let wide: f32 = buttons.iter().map(|(_, size)| size.0 + gap).sum();
        let high = buttons.iter().map(|(_, size)| size.1).fold(0.0, f32::max);
        let is_beside = width - wide >= theme.em(NAME);
        let across = if is_beside { width - wide } else { width }.max(1.0);

        let top = inside.next(theme.space.s);
        let link = of(InDialog::Uploaded(id));
        let is_link = ui.control(&link).is_some();
        let line = theme.reading(theme.ink).line;
        let name = self.lines(ui, upload.name(), theme.reading(theme.ink), across);
        let named = if is_link {
            link_size(ui, theme, &link, across)
        } else {
            (name.width.ceil(), name.height)
        };
        let row = if is_beside {
            named.1.max(high)
        } else {
            named.1
        };
        // Beside a name of several lines the buttons stand at its first.
        let down = if is_beside {
            ((high.max(line) - line) / 2.0).round()
        } else {
            0.0
        };
        let place = Rect::sized(Point::new(0.0, top + down), named.0, named.1);
        if is_link {
            inside.put(link, place);
        } else {
            inside.add(place, Part::Words(region, name));
        }
        inside.grow(top + row);
        if is_beside {
            let mut left = width - wide + gap;
            for (button, (wide, high)) in &buttons {
                inside.put(
                    button.clone(),
                    Rect::sized(Point::new(left, top), *wide, *high),
                );
                left += wide + gap;
            }
        }
        self.folder(ui, inside, upload.folder(), across);
        if let Some((sent, all)) = upload.sent().filter(|_| !upload.is_over()) {
            let at = Point::new(0.0, inside.next(theme.space.xs3));
            let bar = Rect::sized(at, width, progress_height(theme));
            inside.add(bar, Part::Progress(sent, all));
        }
        let words = self.lines(
            ui,
            &self.standing_of(upload),
            self.standing_style(upload),
            width,
        );
        let at = Point::new(0.0, inside.next(theme.space.xs3));
        let place = Rect::sized(at, words.width.ceil(), words.height);
        let part = if is_link {
            Part::Words(region, words)
        } else {
            // The row's line has the region, which a tool is told with this in it.
            Part::Said(words)
        };
        inside.add(place, part);
        if !is_beside {
            let start = inside.next(theme.space.xs3);
            let body = Rect::new(0.0, start, width, start);
            let (places, _) = flow(body, (gap, gap), buttons.iter().map(|it| it.1));
            for ((button, _), place) in buttons.into_iter().zip(places) {
                inside.put(button, place);
            }
        }
    }

    fn standing_style(&self, upload: &Upload) -> Style {
        let theme = &self.theme;
        theme.small(match upload.stage() {
            Stage::Failed(_) | Stage::Homeless(_) => theme.danger.ink,
            Stage::Done { .. } => theme.success.ink,
            _ => theme.muted,
        })
    }
}
