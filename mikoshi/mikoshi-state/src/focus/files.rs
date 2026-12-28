//! What is kept, sent, and written: the settings, the uploads, an item's content, and what a session cites.

use mikoshi_domain::content::Preview;
use mikoshi_domain::items::size_in_words;
use mikoshi_domain::occurrence::Occurrence;

use super::{CitedPlace, Control, InDialog, InView, Offer};
use crate::command::{Command, Playing, Refusal};
use crate::dialog::Dialog;
use crate::handed::ListedFile;
use crate::kit::controls::{Key, Kind, OwnKey};
use crate::kit::load::Load;
use crate::location::Location;
use crate::settings::{self, CodeLines, Layout, Scheme, SetName, Setting, TextSize};
use crate::state::{Opens, State};
use crate::uploads::{Stage, Upload, UploadId};
use crate::view::{ItemView, Playback, Remainder};

/// The rows of the settings, each one value of a few, in the web client's order. The size of text is this client's
/// own, where a browser zooms.
const ROWS: [InDialog; 7] = [
    InDialog::Palette,
    InDialog::Scheme,
    InDialog::Space,
    InDialog::Letters,
    InDialog::CodeLines,
    InDialog::Layout,
    InDialog::TextSize,
];

impl InDialog {
    /// Whether it is a row of the settings, one value of a few.
    pub fn is_setting(&self) -> bool {
        ROWS.contains(self)
    }
}

/// How many letters of an answer the button that saves it says, to tell it from the others.
const NAMED: usize = 60;

impl State {
    /// How many uploads are under way.
    pub fn uploads_going(&self) -> usize {
        let going = self.uploads().iter();
        going.filter(|it| !it.is_over() && !it.is_stopped()).count()
    }

    /// The rows of the dialogs of this module.
    pub(super) fn file_controls(&self, dialog: &Dialog) -> Vec<InDialog> {
        match dialog {
            Dialog::Settings => {
                let last = [InDialog::Warnings, InDialog::Shortcuts];
                ROWS.into_iter().chain(last).collect()
            }
            Dialog::Citations { .. } => {
                let places = self.occurrences().into_iter();
                let row = |(handle, at): (&str, &Occurrence)| CitedPlace {
                    handle: handle.to_owned(),
                    at: at.clone(),
                };
                let rows = places.map(|it| InDialog::Occurrence(Box::new(row(it))));
                rows.collect()
            }
            Dialog::Answers { .. } => {
                let answers = self.answers().into_iter().map(|turn| turn.seq);
                let row = |seq| {
                    [
                        InDialog::AnswerName(seq),
                        InDialog::SavedAs(seq),
                        InDialog::Answer(seq),
                    ]
                };
                answers.flat_map(row).collect()
            }
            _ => Vec::new(),
        }
    }

    /// The rows of the upload dialog, which stand beneath its tree: the way to choose files, those that wait for the
    /// person's word, and the uploads.
    pub(super) fn upload_controls(&self, dialog: &Dialog) -> Vec<InDialog> {
        if !matches!(dialog, Dialog::Upload { .. }) {
            return Vec::new();
        }
        let rows = self.rows_of_files();
        let of = |file: &ListedFile| InDialog::LeaveOut(file.id());
        let row = |upload: &&Upload| {
            let id = upload.id();
            [
                InDialog::Uploaded(id),
                InDialog::Pause(id),
                InDialog::Cancel(id),
            ]
        };
        let mut controls = vec![
            InDialog::Choose,
            InDialog::ClearRefused,
            InDialog::LeaveAllOut,
        ];
        controls.extend(rows.files.iter().map(of));
        controls.push(InDialog::MoreFiles);
        controls.extend(rows.last.map(of));
        controls.extend(rows.uploads.iter().flat_map(row));
        controls.push(InDialog::MoreUploads);
        controls
    }

    pub(super) fn setting_control(&self, dialog: &Dialog, control: InDialog) -> Option<Control> {
        if *dialog != Dialog::Settings {
            return None;
        }
        let chosen = self.settings();
        Some(match control {
            InDialog::Palette => {
                let offered = &self.offered().palettes;
                self.sets(control, "Color", offered, &chosen.palette, Setting::Palette)
            }
            InDialog::Scheme => {
                let options = Scheme::ALL.iter().map(|&it| (it.label(), it));
                self.choice(control, "Scheme", options, chosen.scheme, Setting::Scheme)
            }
            InDialog::Space => {
                let offered = &self.offered().spaces;
                self.sets(control, "Space", offered, &chosen.space, Setting::Space)
            }
            InDialog::Letters => {
                let offered = &self.offered().letters;
                self.sets(control, "Type", offered, &chosen.letters, Setting::Letters)
            }
            InDialog::TextSize => {
                let options = TextSize::ALL.iter().map(|&it| (it.label(), it));
                self.choice(
                    control,
                    "Text size",
                    options,
                    chosen.text_size,
                    Setting::TextSize,
                )
            }
            InDialog::CodeLines => {
                let options = CodeLines::ALL.iter().map(|&it| (it.label(), it));
                self.choice(
                    control,
                    "Code lines",
                    options,
                    chosen.code_lines,
                    Setting::CodeLines,
                )
            }
            InDialog::Layout => {
                let options = Layout::ALL.iter().map(|&it| (it.label(), it));
                self.choice(control, "Layout", options, chosen.layout, Setting::Layout)
            }
            InDialog::Shortcuts => {
                let label =
                    "Character-key shortcuts (combinations with Control, Alt, or Meta stay on)";
                Control {
                    label: label.to_owned(),
                    kind: Kind::Check {
                        checked: chosen.has_shortcuts,
                        toggle: self.offer(Command::Settings(settings::Command::Set(
                            Setting::Shortcuts(!chosen.has_shortcuts),
                        ))),
                    },
                }
            }
            InDialog::Warnings => {
                let palette = &chosen.palette;
                self.offered().warned.contains(palette).then_some(())?;
                Control {
                    label: format!("Warnings of {}", palette.as_str()),
                    kind: Kind::Inert,
                }
            }
            _ => return None,
        })
    }

    /// A choice of sets by name. One chosen that isn't offered, since its file is gone or was
    /// never there, shows last, as missing, so that the person sees what stands in for it.
    fn sets(
        &self,
        control: InDialog,
        label: &str,
        offered: &[(SetName, String)],
        chosen: &SetName,
        choose: impl Fn(SetName) -> Setting,
    ) -> Control {
        let mut options: Vec<(String, SetName)> = offered
            .iter()
            .map(|(name, label)| (label.clone(), name.clone()))
            .collect();
        if !offered.iter().any(|(name, _)| name == chosen) {
            let label = format!("{} (missing)", chosen.as_str());
            options.push((label, chosen.clone()));
        }
        let option = |(label, name): &(String, SetName)| {
            let command = Command::Settings(settings::Command::Set(choose(name.clone())));
            (label.clone(), self.offer(command))
        };
        let place = options.iter().position(|(_, name)| name == chosen);
        self.row(control, label, place, options.iter().map(option).collect())
    }

    fn choice<T: Copy + PartialEq>(
        &self,
        control: InDialog,
        label: &str,
        options: impl Iterator<Item = (&'static str, T)>,
        chosen: T,
        choose: impl Fn(T) -> Setting,
    ) -> Control {
        let options: Vec<(&str, T)> = options.collect();
        let option = |(label, it): &(&str, T)| {
            let command = Command::Settings(settings::Command::Set(choose(*it)));
            ((*label).to_owned(), self.offer(command))
        };
        let place = options.iter().position(|(_, it)| *it == chosen);
        self.row(control, label, place, options.iter().map(option).collect())
    }

    /// A row of the settings: a radio group whose Left and Right choose, and which has the keys of the web client's
    /// rows besides: Up and Down go to the row before and after, where a radio group's would choose, and H, J, K and L
    /// stand for the arrows. They stop at the first row and the last.
    fn row(
        &self,
        control: InDialog,
        label: &str,
        chosen: Option<usize>,
        options: Vec<(String, Offer)>,
    ) -> Control {
        let at = ROWS.iter().position(|it| *it == control).unwrap_or(0);
        let before = self.offer(Command::GoToSetting(ROWS[at.saturating_sub(1)].clone()));
        let after = self.offer(Command::GoToSetting(
            ROWS[(at + 1).min(ROWS.len() - 1)].clone(),
        ));
        let keys = vec![
            (Key::Up, OwnKey::Sends(before)),
            (Key::Down, OwnKey::Sends(after)),
            (Key::Char('k'), OwnKey::Is(Key::Up)),
            (Key::Char('j'), OwnKey::Is(Key::Down)),
            (Key::Char('h'), OwnKey::Is(Key::Left)),
            (Key::Char('l'), OwnKey::Is(Key::Right)),
        ];
        Control {
            label: label.to_owned(),
            kind: Kind::Choice {
                chosen,
                options,
                keys,
            },
        }
    }

    /// Whether `control` is a row of the settings, and they are open.
    pub(crate) fn check_setting(&self, control: InDialog) -> Result<(), Refusal> {
        let is_there = self.dialog() == Some(&Dialog::Settings) && control.is_setting();
        is_there.then_some(()).ok_or(Refusal::NotThere)
    }

    pub(super) fn upload_control(
        &self,
        dialog: &Dialog,
        control: InDialog,
        id: UploadId,
    ) -> Option<Control> {
        let Dialog::Upload { .. } = dialog else {
            return None;
        };
        let upload = self.upload(id)?;
        let name = &upload.said();
        Some(match control {
            InDialog::Uploaded(_) => {
                upload.item()?;
                self.link(upload.name(), upload.place())
            }
            InDialog::Pause(_) => match upload.stage() {
                Stage::Waiting | Stage::Going => {
                    self.button(format!("Pause {name}"), Command::Pause(id))
                }
                Stage::Paused => self.button(format!("Go on with {name}"), Command::GoOn(id)),
                Stage::Failed(_) => {
                    self.button(format!("Try again with {name}"), Command::GoOn(id))
                }
                _ => return None,
            },
            InDialog::Cancel(_) if upload.is_over() => {
                self.button(format!("Clear {name}"), Command::Clear(id))
            }
            InDialog::Cancel(_) => self.button(format!("Cancel {name}"), Command::Cancel(id)),
            _ => return None,
        })
    }

    /// The button that shows more of a list, of which so many are left.
    fn more(&self, left: usize, what: &str, command: Command) -> Option<Control> {
        let more = left.min(crate::handed::ROWS);
        let label = if more == left {
            format!("Show {left} more {what}")
        } else {
            format!("Show {more} more of {left} {what}")
        };
        (left > 0).then(|| self.button(label, command))
    }

    pub(super) fn hand_control(&self, dialog: &Dialog, control: InDialog) -> Option<Control> {
        let Dialog::Upload { adding, .. } = dialog else {
            return None;
        };
        let listed = adding.listed();
        Some(match control {
            InDialog::Choose => Control {
                label: "Choose files".to_owned(),
                kind: Kind::Button(dialog.pick().and_then(|pick| self.offer(pick))),
            },
            InDialog::LeaveOut(id) => {
                let file = listed.files().iter().find(|it| it.id() == id)?;
                self.button(format!("Leave out {}", file.said()), Command::LeaveOut(id))
            }
            // One has a button of its own for it.
            InDialog::LeaveAllOut if listed.files().len() < 2 => return None,
            InDialog::LeaveAllOut => self.button("Leave all out", Command::LeaveAllOut),
            InDialog::ClearRefused if listed.refused().0.is_empty() => return None,
            InDialog::ClearRefused => self.button("Clear what wasn't taken", Command::ClearRefused),
            InDialog::MoreFiles => self.more(
                self.rows_of_files().files_left,
                "files",
                Command::ShowMoreFiles,
            )?,
            InDialog::MoreUploads => self.more(
                self.rows_of_files().uploads_left,
                "uploads",
                Command::ShowMoreUploads,
            )?,
            _ => return None,
        })
    }

    pub(super) fn content_control(&self, view: &ItemView, control: &InView) -> Option<Control> {
        let item = &view.detail().shown()?.item;
        if control == &InView::SaveBelow && !view.content()?.has_no_more() {
            return None;
        }
        Some(match control {
            InView::Save | InView::SaveBelow
                if self.saves().iter().any(|save| save.item().id == item.id) =>
            {
                self.button("Stop saving", Command::StopSaving(item.id))
            }
            InView::Save | InView::SaveBelow => {
                let saves = self.saving(item);
                self.button(format!("Download {}", item.name), saves)
            }
            InView::OpenCopy if !self.may_be_opened(item) => return None,
            InView::OpenCopy => {
                let open = Command::OpenCopy(item.id);
                match self.opens(item.id) {
                    Opens::Stops => self.button("Stop opening", Command::StopOpening(item.id)),
                    // Under a name of its own, so that the second press of a double click, which the system may have answered
                    // before, doesn't open it twice.
                    Opens::Again => self.button(format!("Open again: {}", item.name), open),
                    Opens::First => self.button(format!("Open a copy of {}", item.name), open),
                }
            }
            InView::Play => match view.content()?.playback()? {
                Playback::Unasked => {
                    let play = Command::Recording(Playing::Play);
                    self.button(format!("Play {}", item.name), play)
                }
                Playback::Coming(_) => self.button("Stop", Command::StopFetching),
                Playback::Lost => self.button("Try again", Command::Fetch),
                Playback::Open => return None,
            },
            InView::TryPage => {
                let page = self.pdf()?.sight().read?;
                let command = Command::TryPage(page);
                self.check_uncovered(&command).ok()?;
                self.button("Try again", command)
            }
            InView::Stages => {
                view.stages()?;
                let is_open = view.shows_stages();
                let label = if is_open {
                    "Hide the stages"
                } else {
                    "Show the stages"
                };
                self.button(label, Command::ShowStages(!is_open))
            }
            InView::Fetch | InView::FetchBelow if let Some(rest) = view.content()?.rest() => {
                match rest {
                    Remainder::Reading => self.button("Stop reading", Command::StopFetching),
                    Remainder::Unasked | Remainder::Failed(_) | Remainder::LetGo => {
                        let all = size_in_words(item.size);
                        self.button(format!("Show all of it ({all})"), Command::Fetch)
                    }
                }
            }
            // The card has its own.
            InView::Fetch if view.content()?.has_card() => return None,
            InView::Fetch => match view.content()?.shown() {
                Load::Failed(..) => self.button("Read the content again", Command::Fetch),
                Load::Ready(Preview::Large(_)) => self.button("Load the content", Command::Fetch),
                _ => return None,
            },
            _ => return None,
        })
    }

    pub(super) fn session_row(&self, dialog: &Dialog, control: InDialog) -> Option<Control> {
        Some(match (dialog, control) {
            (Dialog::Citations { names, .. }, InDialog::Occurrence(cited)) => {
                let mut places = self.occurrences().into_iter();
                let (_, at) =
                    places.find(|(handle, at)| *handle == cited.handle && **at == cited.at)?;
                let name = names.items.iter().find(|(item, _)| *item == at.item);
                let name = name.map_or_else(|| at.item.to_string(), |(_, name)| name.clone());
                let (context, item) = (self.selected(), at.item);
                self.link(name, Location::Item { context, item })
            }
            (Dialog::Answers { .. }, control) => self.answer_control(control)?,
            _ => return None,
        })
    }

    /// A control of an answer in their dialog: the field for its name until it is saved, then the link to what it was saved
    /// as in that place, and the button beside them, which stays for the press of a double click that comes late.
    fn answer_control(&self, control: InDialog) -> Option<Control> {
        let (InDialog::AnswerName(seq) | InDialog::SavedAs(seq) | InDialog::Answer(seq)) = control
        else {
            return None;
        };
        let turn = self.answers().into_iter().find(|turn| turn.seq == seq)?;
        let saved = self.saved_answer(seq);
        let save = self.save_answer(seq)?;
        Some(match (control, saved) {
            (InDialog::AnswerName(_), None) => Control {
                label: format!("Analysis name for answer {seq}"),
                kind: Kind::Field {
                    submit: self.offer(save),
                },
            },
            (InDialog::SavedAs(_), Some(saved)) => {
                let (context, item) = (self.selected(), saved.item);
                self.link(saved.name.clone(), Location::Item { context, item })
            }
            (InDialog::Answer(_), saved) => {
                let label = match saved {
                    Some(_) => format!("Saved: answer {seq}"),
                    None => format!("Save as analysis: answer {seq}, {}", turn.beginning(NAMED)),
                };
                self.button(label, save)
            }
            _ => return None,
        })
    }
}
