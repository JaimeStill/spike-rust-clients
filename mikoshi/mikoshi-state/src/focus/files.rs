//! What is kept, sent, and written: the settings, the uploads, an item's content, and what a session cites.

use mikoshi_domain::content::Preview;

use super::{Control, InDialog, InView};
use crate::command::{Command, Pick, Task};
use crate::dialog::Dialog;
use crate::kit::load::Load;
use crate::kit::controls::Kind;
use crate::location::Location;
use crate::settings::{self, CodeLines, Scheme, SetName, Setting, TextSize};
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
                // Type is kept, and offered once fonts are read: nothing draws by it yet.
                InDialog::TextSize,
                InDialog::CodeLines,
                InDialog::Shortcuts,
                InDialog::Warnings,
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

    pub(super) fn setting_control(&self, dialog: &Dialog, control: InDialog) -> Option<Control> {
        if *dialog != Dialog::Settings {
            return None;
        }
        let chosen = self.settings();
        Some(match control {
            InDialog::Palette => {
                let offered = &self.offered().palettes;
                self.sets("Palette", offered, &chosen.palette, Setting::Palette)
            }
            InDialog::Scheme => {
                let options = Scheme::ALL.iter().map(|&it| (it.label(), it));
                self.choice("Scheme", options, chosen.scheme, Setting::Scheme)
            }
            InDialog::Space => {
                let offered = &self.offered().spaces;
                self.sets("Space", offered, &chosen.space, Setting::Space)
            }
            InDialog::Letters => {
                let offered = &self.offered().letters;
                self.sets("Type", offered, &chosen.letters, Setting::Letters)
            }
            InDialog::TextSize => {
                let options = TextSize::ALL.iter().map(|&it| (it.label(), it));
                self.choice("Text size", options, chosen.text_size, Setting::TextSize)
            }
            InDialog::CodeLines => {
                let options = CodeLines::ALL.iter().map(|&it| (it.label(), it));
                self.choice("Code lines", options, chosen.code_lines, Setting::CodeLines)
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
        Control {
            label: label.to_owned(),
            kind: Kind::Choice {
                chosen: options.iter().position(|(_, name)| name == chosen),
                options: options.iter().map(option).collect(),
            },
        }
    }

    fn choice<T: Copy + PartialEq>(
        &self,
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
        Control {
            label: label.to_owned(),
            kind: Kind::Choice {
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
