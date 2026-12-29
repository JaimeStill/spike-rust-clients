//! What an action's dialog says: what it is about, with each name in it strong, what goes with a delete, and what is
//! chosen.

use super::Screen;
use super::picker::INTO;
use crate::Feed;
use mikoshi_state::dialog::Dialog;
use mikoshi_state::removal::Removal;
use native_surface::Job;

/// Words in a line, each with whether it is a name.
type Said = Vec<(String, bool)>;

impl<F: Feed> Screen<F> {
    fn said_of_subject(&self) -> Option<Said> {
        let plain = |text: &str| (text.to_owned(), false);
        let state = self.feed.state();
        // There is nothing to ask of what is gone, which the trouble names.
        Some(match state.dialog().filter(|_| !state.dialog_is_over())? {
            Dialog::CreateContext { parent, .. } => {
                vec![plain("Under "), (parent.to_string(), true)]
            }
            Dialog::RenameContext { context, .. } => {
                vec![plain("Rename "), (context.to_string(), true)]
            }
            Dialog::RenameChat { called, .. } => vec![plain("Rename "), (called.clone(), true)],
            Dialog::MoveContext { context, .. } => vec![
                plain("Move "),
                (context.to_string(), true),
                plain(" under the context chosen below."),
            ],
            Dialog::Rules { context, .. } => vec![
                plain("Rules on "),
                (context.to_string(), true),
                plain(", which hold in the contexts below it too."),
            ],
            Dialog::LookWithin { .. } => {
                vec![plain(
                    "You'll see the chats in it and in every context inside it.",
                )]
            }
            Dialog::Upload { .. } => vec![plain(INTO), (self.chosen_in_tree()?, true)],
            Dialog::Delete(removal) => {
                vec![plain("Delete "), (removal.name(), true), plain("?")]
            }
            _ => return None,
        })
    }

    /// What the open dialog is about, as a tool is told it.
    pub(super) fn subject(&self) -> Option<String> {
        let said = self.said_of_subject()?.into_iter();
        Some(said.map(|(text, _)| text).collect())
    }

    /// The same as it is drawn, in a place this wide.
    pub(super) fn subject_drawn(&self, width: f32) -> Option<Job> {
        Some(self.drawn(self.said_of_subject()?, width))
    }

    /// Which context is chosen in the dialog's tree, as it is drawn by this name, in a place this wide.
    pub(super) fn chosen_drawn(&self, name: &str, width: f32) -> Job {
        let said = vec![
            (self.tree_said().1.to_owned(), false),
            (name.to_owned(), true),
        ];
        let mut job = self.drawn(said, width);
        if let Some(left) = self.names_left() {
            let theme = &self.theme;
            job.push(&format!("\n{left}"), theme.small(theme.muted));
        }
        job
    }

    pub(super) fn drawn(&self, said: Said, width: f32) -> Job {
        let theme = &self.theme;
        let style = theme.reading(theme.ink);
        let mut job = Job::new("", style.clone());
        for (text, is_name) in said {
            let style = style.clone();
            let own = if is_name {
                style.weighing(theme.strong)
            } else {
                style
            };
            job.push(&text, own);
        }
        job.width = width;
        job
    }

    /// What goes with what the open dialog deletes, or loses it: a sentence, and under it a line for each context.
    pub(super) fn costs(&self) -> Option<String> {
        let state = self.feed.state();
        let removal = state.removal().filter(|_| !state.dialog_is_over())?;
        let mut said: Vec<String> = removal.costs().into_iter().collect();
        if !said.is_empty() {
            said.extend(losers(removal));
        }
        said.extend(removal.unsent().map(str::to_owned));
        (!said.is_empty()).then(|| said.join("\n"))
    }
}

/// A line for each context that loses the item, as far as they are named.
fn losers(removal: &Removal) -> Vec<String> {
    match removal.losers() {
        Some((named, more)) => {
            let more = (more > 0).then(|| format!("and {more} more"));
            let named = named.into_iter().map(|name| format!("\u{2022} {name}"));
            named.chain(more).collect()
        }
        // A context's delete names none.
        None if removal.is_of_item() => vec!["Reading their names\u{2026}".to_owned()],
        None => Vec::new(),
    }
}
