//! What is kept, sent, and written: the settings, the uploads, an item's content, and what a session cites.

use mikoshi_domain::content::Preview;

use super::{Control, InDialog, InView};
use crate::command::{Command, Pick, Task};
use crate::dialog::Dialog;
use crate::kit::load::Load;
use crate::kit::router::Role;
use crate::location::Location;
use crate::preferences::{CodeLines, Letters, Palette, Preference, Scheme, Space};
use crate::state::{State, beginning};
use crate::uploads::{Stage, UploadId};
use crate::view::ItemView;

impl State {
    pub(super) fn upload_button(&self) -> Control {
        let going = self.uploads().iter();
        let going = going.filter(|it| !it.is_over() && !it.is_stopped());
        let label = match going.count() {
            0 => "Upload".to_owned(),
            count => format!("Upload, {count} under way"),
        };
        self.button(label, Command::Begin(Task::Upload))
    }

    /// The rows of the dialogs of this module.
    pub(super) fn file_controls(&self, dialog: &Dialog) -> Vec<InDialog> {
        match dialog {
            Dialog::Settings => vec![
                InDialog::Palette,
                InDialog::Scheme,
                InDialog::Space,
                InDialog::Letters,
                InDialog::CodeLines,
                InDialog::Shortcuts,
            ],
            Dialog::Upload { .. } => {
                let ids = self.uploads().iter().map(|upload| upload.id());
                let row = |id| {
                    [
                        InDialog::Uploaded(id),
                        InDialog::Pause(id),
                        InDialog::Cancel(id),
                    ]
                };
                ids.flat_map(row).collect()
            }
            Dialog::Citations { .. } => {
                let count = self.occurrences().len();
                (0..count).map(InDialog::Occurrence).collect()
            }
            Dialog::Answers => {
                let answers = self.answers().into_iter();
                answers.map(|turn| InDialog::Answer(turn.seq)).collect()
            }
            _ => Vec::new(),
        }
    }

    pub(super) fn preference_control(&self, dialog: &Dialog, control: InDialog) -> Option<Control> {
        if *dialog != Dialog::Settings {
            return None;
        }
        let chosen = self.preferences();
        Some(match control {
            InDialog::Palette => {
                let options = Palette::ALL.iter().map(|&it| (it.label(), it));
                self.choice("Palette", options, chosen.palette, Preference::Palette)
            }
            InDialog::Scheme => {
                let options = Scheme::ALL.iter().map(|&it| (it.label(), it));
                self.choice("Scheme", options, chosen.scheme, Preference::Scheme)
            }
            InDialog::Space => {
                let options = Space::ALL.iter().map(|&it| (it.label(), it));
                self.choice("Space", options, chosen.space, Preference::Space)
            }
            InDialog::Letters => {
                let options = Letters::ALL.iter().map(|&it| (it.label(), it));
                self.choice("Type", options, chosen.letters, Preference::Letters)
            }
            InDialog::CodeLines => {
                let options = CodeLines::ALL.iter().map(|&it| (it.label(), it));
                self.choice(
                    "Code lines",
                    options,
                    chosen.code_lines,
                    Preference::CodeLines,
                )
            }
            InDialog::Shortcuts => {
                let label =
                    "Character-key shortcuts (combinations with Control, Alt, or Meta stay on)";
                Control {
                    label: label.to_owned(),
                    role: Role::Check {
                        checked: chosen.has_shortcuts,
                        toggle: self.offer(Command::Prefer(Preference::Shortcuts(
                            !chosen.has_shortcuts,
                        ))),
                    },
                }
            }
            _ => return None,
        })
    }

    fn choice<T: Copy + PartialEq>(
        &self,
        label: &str,
        options: impl Iterator<Item = (&'static str, T)>,
        chosen: T,
        prefer: impl Fn(T) -> Preference,
    ) -> Control {
        let options: Vec<(&str, T)> = options.collect();
        let option = |(label, it): &(&str, T)| {
            let command = Command::Prefer(prefer(*it));
            ((*label).to_owned(), self.offer(command))
        };
        Control {
            label: label.to_owned(),
            role: Role::Choice {
                chosen: options.iter().position(|(_, it)| *it == chosen),
                options: options.iter().map(option).collect(),
            },
        }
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
        let name = upload.name();
        Some(match control {
            InDialog::Uploaded(_) => {
                upload.item()?;
                self.link(name, upload.place())
            }
            InDialog::Pause(_) => match upload.stage() {
                Stage::Waiting | Stage::Going => {
                    self.button(format!("Pause {name}"), Command::Pause(id))
                }
                Stage::Paused => self.button(format!("Go on with {name}"), Command::GoOn(id)),
                Stage::Failed(_) => self.button(format!("Try {name} again"), Command::GoOn(id)),
                _ => return None,
            },
            InDialog::Cancel(_) if upload.is_over() => {
                self.button(format!("Clear {name}"), Command::Clear(id))
            }
            InDialog::Cancel(_) => self.button(format!("Cancel {name}"), Command::Cancel(id)),
            _ => return None,
        })
    }

    pub(super) fn content_control(&self, view: &ItemView, control: &InView) -> Option<Control> {
        let item = &view.detail().shown()?.item;
        Some(match control {
            InView::Save if self.saves().iter().any(|save| save.item().id == item.id) => {
                self.button("Stop saving", Command::StopSaving(item.id))
            }
            InView::Save => {
                let pick = Pick::Place(Box::new(item.clone()));
                self.button("Save to disk", Command::Pick(pick))
            }
            InView::Stages => {
                view.stages()?;
                self.button("Stages", Command::ToggleStages)
            }
            InView::Fetch => match view.content()?.shown() {
                Load::Failed(_) => self.button("Read the content again", Command::Fetch),
                Load::Ready(Preview::Large(_)) => self.button("Load the content", Command::Fetch),
                _ => return None,
            },
            _ => return None,
        })
    }

    pub(super) fn session_row(&self, dialog: &Dialog, control: InDialog) -> Option<Control> {
        Some(match (dialog, control) {
            (Dialog::Citations { names, .. }, InDialog::Occurrence(index)) => {
                let (handle, at) = self.occurrences().into_iter().nth(index)?;
                let name = names.items.iter().find(|(item, _)| *item == at.item);
                let name = name.map_or_else(|| at.item.to_string(), |(_, name)| name.clone());
                let (source, span) = (at.source.as_str(), at.span);
                let label = format!(
                    "{handle}: {name}, {source}, bytes {}\u{2013}{}",
                    span.start, span.end
                );
                let (context, item) = (self.selected(), at.item);
                self.link(label, Location::Item { context, item })
            }
            (Dialog::Answers, InDialog::Answer(seq)) => {
                let turn = self.answers().into_iter().find(|turn| turn.seq == seq)?;
                let label = format!("Save answer {seq}: {}", beginning(turn));
                self.button(label, Command::Begin(Task::SaveAnswer(seq)))
            }
            _ => return None,
        })
    }
}
