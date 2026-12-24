//! The open dialog, and the conditions and the tool rules in it.

use mikoshi_domain::filter::{Arity, FieldKind};
use mikoshi_domain::rules::{Effect, Rule};

use super::{Control, Focus, InDialog, InFilter, Offer, path_label};
use crate::command::{Change, Command, Field, FilterEdit, Kind, Refusal, RuleEdit};
use crate::dialog::Dialog;
use crate::filter::FilterDraft;
use crate::kit::controls::Kind as Does;
use crate::request::Ruled;
use crate::state::State;
use crate::tree::TreeId;

impl State {
    pub(super) fn dialog_controls(&self, rows: Vec<Focus>) -> Vec<Focus> {
        let Some(dialog) = self.dialog() else {
            return Vec::new();
        };
        let mut controls = vec![
            InDialog::Top,
            InDialog::Close,
            InDialog::Name,
            InDialog::Kind,
            InDialog::Reload,
        ];
        let mut controls: Vec<Focus> = controls.drain(..).map(Focus::Dialog).collect();
        controls.extend(rule_controls(dialog).into_iter().map(Focus::Dialog));
        controls.extend(self.file_controls(dialog).into_iter().map(Focus::Dialog));
        controls.extend(rows);
        controls.extend(self.upload_controls(dialog).into_iter().map(Focus::Dialog));
        let drafts = dialog.filter().map_or(&[][..], FilterDraft::drafts);
        let filter = drafts.iter().enumerate().flat_map(|(index, draft)| {
            let words = match draft.field().kind {
                FieldKind::Word(words) => words,
                _ => &[],
            };
            let words = words.iter().map(move |word| InFilter::Word(index, word));
            [
                InFilter::Field(index),
                InFilter::Op(index),
                InFilter::Value(index),
            ]
            .into_iter()
            .chain(words)
            .chain([InFilter::Remove(index)])
        });
        let filter = filter.chain([InFilter::Add]).map(InDialog::Filter);
        controls.extend(filter.chain([InDialog::Confirm]).map(Focus::Dialog));
        controls
    }

    pub(super) fn dialog_control(&self, dialog: &Dialog, control: InDialog) -> Option<Control> {
        if self.dialog_is_over() {
            let is_kept = self.dialog_is_kept()
                && match control {
                    InDialog::Name | InDialog::Kind => true,
                    InDialog::Filter(it) => !matches!(it, InFilter::Remove(_) | InFilter::Add),
                    _ => false,
                };
            if !is_kept && !matches!(control, InDialog::Top | InDialog::Close) {
                return None;
            }
        }
        Some(match control {
            InDialog::Top => Control {
                label: dialog.title().to_owned(),
                kind: Does::Inert,
            },
            InDialog::Close => self.button("Close", Command::Close),
            InDialog::Name => {
                dialog.text(Field::Name)?;
                Control {
                    label: "Name".to_owned(),
                    kind: Does::Field {
                        submit: self.confirm(dialog),
                    },
                }
            }
            InDialog::Kind => {
                let Dialog::CreateContext { kind, .. } = dialog else {
                    return None;
                };
                let options = [("Explicit", Kind::Explicit), ("Query", Kind::Query)];
                let option = |(label, kind): (&str, Kind)| {
                    (label.to_owned(), self.offer(Command::ChooseKind(kind)))
                };
                Control {
                    label: "Kind".to_owned(),
                    kind: Does::Choice {
                        keys: Vec::new(),
                        chosen: options.iter().position(|(_, option)| option == kind),
                        options: options.into_iter().map(option).collect(),
                    },
                }
            }
            InDialog::Reload | InDialog::Tool | InDialog::Effect | InDialog::RemoveRule(_) => {
                self.rule_control(dialog, control)?
            }
            InDialog::Row(key) => self.keyed_row(TreeId::Target, key)?,
            InDialog::Palette
            | InDialog::Scheme
            | InDialog::Space
            | InDialog::Letters
            | InDialog::TextSize
            | InDialog::CodeLines
            | InDialog::Shortcuts
            | InDialog::Warnings => self.setting_control(dialog, control)?,
            InDialog::Choose
            | InDialog::ClearRefused
            | InDialog::LeaveAllOut
            | InDialog::LeaveOut(_)
            | InDialog::MoreFiles
            | InDialog::MoreUploads => self.hand_control(dialog, control)?,
            InDialog::Pause(id) | InDialog::Cancel(id) | InDialog::Uploaded(id) => {
                self.upload_control(dialog, control, id)?
            }
            InDialog::Occurrence(_) | InDialog::Answer(_) => self.session_row(dialog, control)?,
            InDialog::Filter(control) => self.filter_control(dialog, control)?,
            InDialog::Confirm => Control {
                label: dialog.action()?,
                kind: Does::Button(self.confirm(dialog)),
            },
        })
    }

    fn rule_control(&self, dialog: &Dialog, control: InDialog) -> Option<Control> {
        let Dialog::Rules {
            context,
            read,
            draft,
        } = dialog
        else {
            return None;
        };
        let choice = |label: &str, options: Vec<(String, RuleEdit)>, chosen: Option<usize>| {
            let options = options.into_iter();
            Control {
                label: label.to_owned(),
                kind: Does::Choice {
                    keys: Vec::new(),
                    chosen,
                    options: options
                        .map(|(label, edit)| (label, self.offer(Command::EditRule(edit))))
                        .collect(),
                },
            }
        };
        if control == InDialog::Reload {
            read.error()?;
            return Some(self.button("Try again", Command::Reload));
        }
        let ruled = read.shown()?;
        Some(match control {
            InDialog::Tool => {
                let names = ruled.tools.iter().flatten().map(|tool| &tool.name);
                let chosen = names
                    .clone()
                    .position(|name| Some(name.as_str()) == draft.tool());
                let options = names.map(|name| (name.clone(), RuleEdit::Tool(name.clone())));
                choice("Tool", options.collect(), chosen)
            }
            InDialog::Effect => {
                let options = Effect::ALL.map(|it| (it.as_str().to_owned(), RuleEdit::Effect(it)));
                let chosen = Effect::ALL.iter().position(|it| it == draft.effect());
                choice("Effect", options.into(), chosen)
            }
            InDialog::RemoveRule(id) => {
                let mut own = ruled.rules.own.iter().flatten();
                let rule = own.find(|rule| rule.id == id)?;
                let label = format!("Remove {}", rule_label(rule, ruled));
                self.button(label, Command::Change(Change::RemoveRule(context.id, id)))
            }
            _ => return None,
        })
    }

    pub(super) fn confirm(&self, dialog: &Dialog) -> Offer {
        if self.dialog_is_kept() {
            return Err(Refusal::CutOff);
        }
        self.offer(dialog.command(self.zone())?)
    }

    pub(super) fn filter_control(&self, dialog: &Dialog, control: InFilter) -> Option<Control> {
        let filter = dialog.filter()?;
        let edit = |edit| self.offer(Command::EditFilter(edit));
        let choice = |label: String, options: Vec<(&str, FilterEdit)>, chosen: &str| Control {
            label,
            kind: Does::Choice {
                keys: Vec::new(),
                chosen: options.iter().position(|(option, _)| *option == chosen),
                options: options
                    .into_iter()
                    .map(|(option, change)| (option.to_owned(), edit(change)))
                    .collect(),
            },
        };
        let draft = |index: usize| filter.drafts().get(index);
        let number = |index: usize| index + 1;
        Some(match control {
            InFilter::Field(index) => {
                let fields = filter
                    .purpose()
                    .fields()
                    .iter()
                    .map(|field| (field.name, FilterEdit::Field(index, field.name.to_owned())));
                let label = format!("Field, condition {}", number(index));
                choice(label, fields.collect(), draft(index)?.field().name)
            }
            InFilter::Op(index) => {
                let draft = draft(index)?;
                let ops = draft.field().ops.iter();
                let ops = ops.map(|op| (op.as_str(), FilterEdit::Op(index, *op)));
                let label = format!("Operator, condition {}", number(index));
                choice(label, ops.collect(), draft.op().as_str())
            }
            InFilter::Value(index) => {
                let draft = draft(index)?;
                let what = match draft.op().arity() {
                    Arity::List => "Values, comma-separated",
                    _ => "Value",
                };
                let label = format!("{what}, condition {}", number(index));
                match (draft.field().kind, draft.op().arity()) {
                    (_, Arity::None) | (FieldKind::Word(_), Arity::List) => return None,
                    (FieldKind::Word(words), Arity::One) => {
                        let words = words.iter();
                        let words =
                            words.map(|word| (*word, FilterEdit::Word(index, (*word).to_owned())));
                        choice(label, words.collect(), draft.text())
                    }
                    _ => Control {
                        label,
                        kind: Does::Field {
                            submit: self.confirm(dialog),
                        },
                    },
                }
            }
            InFilter::Word(index, word) => {
                let draft = draft(index)?;
                let is_list = draft.op().arity() == Arity::List;
                match draft.field().kind {
                    FieldKind::Word(words) if is_list && words.contains(&word) => Control {
                        label: format!("{word}, condition {}", number(index)),
                        kind: Does::Check {
                            checked: draft.has(word),
                            toggle: edit(FilterEdit::Toggle(index, word.to_owned())),
                        },
                    },
                    _ => return None,
                }
            }
            InFilter::Remove(index) => {
                draft(index)?;
                Control {
                    label: format!("Remove condition {}", number(index)),
                    kind: Does::Button(edit(FilterEdit::Remove(index))),
                }
            }
            InFilter::Add => Control {
                label: "Add condition".to_owned(),
                kind: Does::Button(edit(FilterEdit::Add)),
            },
        })
    }
}

fn rule_controls(dialog: &Dialog) -> Vec<InDialog> {
    let Dialog::Rules { read, .. } = dialog else {
        return Vec::new();
    };
    let own = read.shown().map(|ruled| &ruled.rules.own);
    let own = own.into_iter().flatten().flatten();
    let own = own.map(|rule| InDialog::RemoveRule(rule.id));
    own.chain([InDialog::Tool, InDialog::Effect]).collect()
}

/// What a rule says, such as `allow start_subagent when target is share/psyops`.
pub fn rule_label(rule: &Rule, ruled: &Ruled) -> String {
    let what = format!("{} {}", rule.effect.as_str(), rule.tool);
    let Some(argument) = &rule.argument else {
        return what;
    };
    let shown = |value: &String| {
        let mut paths = ruled.paths.iter();
        let path =
            paths.find(|(id, _)| rule.targets().any(|it| it == *id) && id.to_string() == *value);
        path.map_or(value.clone(), |(_, path)| path_label(path))
    };
    let values: Vec<String> = rule.values.iter().map(shown).collect();
    format!("{what} when {argument} is {}", values.join(" or "))
}
