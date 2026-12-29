//! The tree to choose a context from in a dialog, in a frame of its own that scrolls, and which one is chosen.

use super::names::rows_of;
use super::{Command, Id, Region, Screen};
use crate::Feed;
use mikoshi_state::dialog::Dialog;
use mikoshi_state::tree::TreeId;
use native_components::{Theme, Tree};
use native_surface::{Laid, Rect};
use native_view::{Page, Ui};
use std::ops::Range;
use std::rc::Rc;

/// What the tree is called, and what is said under it of what is chosen in it, as the web client has both.
const PARENT: (&str, &str) = ("New parent", "New parent: ");
const TARGET: (&str, &str) = ("Target context", INTO);
/// Which context the rule is about, that a sub-agent works over. The rule itself says it by the button.
const WITHIN: (&str, &str) = ("Contexts", "");
const ABOUT: (&str, &str) = ("Target context", "");
/// What stands before the context that files go into, over the tree and beside the button.
pub(super) const INTO: &str = "Into ";
/// How high its frame is, in em: at most, and of the window's height.
const MOST: f32 = 18.0;
const OF_WINDOW: f32 = 0.4;
/// The same at most where files are listed under it, which are what a person looks at then: about six rows, the web
/// client's least.
const OVER_FILES: f32 = 12.0;
/// How many lines what is chosen takes at most.
const CHOSEN_LINES: f32 = 2.0;

/// The tree of one dialog, which another dialog doesn't find as it was left.
pub(super) struct Choosing {
    dialog: u64,
    tree: Tree<Id>,
}

impl<F: Feed> Screen<F> {
    /// Has a tree of its own for each dialog that chooses in one.
    pub(super) fn follow_picker(&mut self) {
        let state = self.feed.state();
        let dialog = state.dialogs();
        if !self.has_tree() {
            self.choosing = None;
        } else if self.choosing.as_ref().is_none_or(|it| it.dialog != dialog) {
            let tree = Tree::new("targets");
            self.choosing = Some(Choosing { dialog, tree });
        }
    }

    /// Whether the open dialog has a tree to choose in now.
    pub(super) fn has_tree(&self) -> bool {
        let state = self.feed.state();
        state.dialog().is_some() && state.tree(TreeId::Target).is_some()
    }

    /// Declares the tree.
    pub(super) fn declare_picker<'a>(&'a self, page: &mut Page<'a, Id, Command>) {
        let rows = rows_of(self.feed.state(), TreeId::Target);
        if let (Some(choosing), Some(rows)) = (&self.choosing, rows) {
            let id = Id::Region(Region::Targets);
            choosing.tree.declare(page, (id, self.tree_said().0), rows);
        }
    }

    /// What the open dialog's tree is called, and what is said before which one is chosen in it.
    pub(super) fn tree_said(&self) -> (&'static str, &'static str) {
        match self.feed.state().dialog() {
            Some(Dialog::Upload { .. }) => TARGET,
            Some(Dialog::Rules { .. }) => ABOUT,
            Some(Dialog::LookWithin { .. }) => WITHIN,
            _ => PARENT,
        }
    }

    /// Whether the open dialog is one in which a choice in the tree is all there is to do, and closes it.
    pub(super) fn is_done_by_choice(&self) -> bool {
        matches!(self.feed.state().dialog(), Some(Dialog::LookWithin { .. }))
    }

    /// Which context is chosen, by the way down to it.
    pub(super) fn chosen_in_tree(&self) -> Option<String> {
        let state = self.feed.state();
        let dialog = state.dialog().filter(|_| !state.dialog_is_over());
        let Some(Dialog::MoveContext { to, .. } | Dialog::Upload { to, .. }) = dialog else {
            return None;
        };
        let chosen = to.chosen().map(|it| it.to_string());
        Some(chosen.unwrap_or_else(|| "none chosen".to_owned()))
    }

    /// The same as it is drawn beside the button that goes ahead, on two lines at most, however long the names are: it
    /// keeps the names nearest to what is chosen, and the beginning of a name that is longer still. A tool is told all of
    /// it, and so is a person by its row.
    pub(super) fn chosen_beside(&self, ui: &mut Ui<'_, Id>, width: f32) -> Option<Rc<Laid>> {
        let whole = self.chosen_in_tree()?;
        let state = self.feed.state();
        let (Dialog::MoveContext { to, .. } | Dialog::Upload { to, .. }) = state.dialog()? else {
            return None;
        };
        let names = to.chosen().map(|it| it.names).unwrap_or_default();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let most = self.beside_high();
        let shown = nearest(&whole, &names, |shown| {
            ui.backend.lay(self.chosen_drawn(shown, width)).height <= most
        });
        Some(ui.backend.lay(self.chosen_drawn(&shown, width)))
    }

    /// How high that is at the most, which is the room kept for it whatever is chosen, so that choosing moves no row of the
    /// tree.
    pub(super) fn beside_high(&self) -> f32 {
        let theme = &self.theme;
        let left = self.names_left().map(|_| theme.small(theme.muted).line);
        // To the pixel above, for what is laid out is rounded.
        (CHOSEN_LINES * theme.reading(theme.ink).line + left.unwrap_or_default()).ceil()
    }

    /// How high the tree's frame is, in a dialog that has this much room for it: never more, so that all of it can be in
    /// view, and with it the row that has the focus.
    pub(super) fn picker_height(&self, ui: &Ui<'_, Id>, room: f32) -> f32 {
        let theme = &self.theme;
        let state = self.feed.state();
        let is_over_files = matches!(state.dialog(), Some(Dialog::Upload { .. }));
        let most = if is_over_files { OVER_FILES } else { MOST };
        let most = (ui.window().height() * OF_WINDOW).min(theme.em(most));
        most.min(room).floor()
    }

    /// Shows the tree in its frame.
    pub(super) fn show_picker(&mut self, ui: &mut Ui<'_, Id>, theme: &Theme, rect: Rect) {
        let rows = rows_of(self.feed.state(), TreeId::Target);
        if let (Some(choosing), Some(rows)) = (&mut self.choosing, rows) {
            let inside = rect.inset(theme.width.thin, theme.space.xs3);
            ui.place(&Id::Region(Region::Targets), inside);
            ui.within(inside, |ui| choosing.tree.show(ui, theme, inside, &rows));
        }
        ui.backend
            .edge(rect, theme.radius.s, theme.width.thin, theme.rule);
    }
}

/// As much of a path as fits, said `whole` and by its names: it gives up its beginning, name by name, for its end is what
/// it is the path of. Where that name alone has no room it gives up its own end: its row in the tree has all of it. What it
/// gives has been found to fit, but for a lone ellipsis, where nothing does.
pub(super) fn nearest(whole: &str, names: &[&str], mut fits: impl FnMut(&str) -> bool) -> String {
    if fits(whole) {
        return whole.to_owned();
    }
    let from = |at: usize| format!("\u{2026}/{}", names[at..].join("/"));
    if let Some(found) = least(1..names.len(), from, &mut fits) {
        return found;
    }
    let last = names.last().copied().unwrap_or(whole);
    let ends: Vec<usize> = last.char_indices().map(|(at, _)| at).rev().collect();
    let cut = |less: usize| format!("{}\u{2026}", last[..ends[less]].trim_end());
    least(0..ends.len(), cut, fits).unwrap_or_else(|| "\u{2026}".to_owned())
}

/// What is said at the first of these places at which it fits, where more is given up at each. It looks by halves, for a path
/// can be deep and a name long. Should giving up more ever take more room, it finds a later place, and never what doesn't fit.
fn least(
    mut places: Range<usize>,
    said: impl Fn(usize) -> String,
    mut fits: impl FnMut(&str) -> bool,
) -> Option<String> {
    let mut found = None;
    while !places.is_empty() {
        let middle = places.start + places.len() / 2;
        let here = said(middle);
        if fits(&here) {
            found = Some(here);
            places.end = middle;
        } else {
            places.start = middle + 1;
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::nearest;

    /// A letter takes one, but an `i` nothing, and a `W` three: what is longer may be narrower.
    fn wide(shown: &str) -> usize {
        let each = |it| match it {
            'i' => 0,
            'W' => 3,
            _ => 1,
        };
        shown.chars().map(each).sum()
    }

    #[test]
    fn a_path_keeps_as_many_of_its_last_names_as_fit() {
        let names = ["share", "plans", "quiet", "harbor"];
        let whole = names.join("/");
        let shown = |most: usize| nearest(&whole, &names, |it| it.chars().count() <= most);
        assert_eq!(shown(24), whole);
        assert_eq!(shown(23), "\u{2026}/plans/quiet/harbor");
        assert_eq!(shown(19), "\u{2026}/quiet/harbor");
        assert_eq!(shown(8), "\u{2026}/harbor");
        assert_eq!(shown(7), "harbo\u{2026}");
        assert_eq!(shown(1), "\u{2026}");
        assert_eq!(shown(0), "\u{2026}", "nothing fits");
        assert_eq!(nearest("", &[], |_| false), "\u{2026}");
    }

    #[test]
    fn what_a_path_is_cut_to_fits_however_wide_its_letters_are() {
        let cases: [&[&str]; 3] = [
            &["iiii", "WWW", "ii", "WiWi"],
            &["\u{e9}t\u{e9}", "\u{6771}\u{4eac} W"],
            &["WWWWiiiiWWWW"],
        ];
        for names in cases {
            for most in 1..=wide(&names.join("/")) {
                let shown = nearest(&names.join("/"), names, |it| wide(it) <= most);
                assert!(wide(&shown) <= most, "{shown} in {most}");
            }
        }
    }
}
