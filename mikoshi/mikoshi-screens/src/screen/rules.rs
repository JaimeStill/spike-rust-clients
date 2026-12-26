//! The dialog of tool rules: the context's own, each with the button that removes it, those it inherits by the context they
//! are on, the rule being written, and beside the button that adds it what that rule says.
//!
//! What is said and what is used stand in one list of [lines](Line), which the page is declared from and the body laid out
//! from, so that a tool hears them in the order an eye finds them.

use super::dialog::{Beside, Inside, Part};
use super::page::Leave;
use super::{Command, Id, Region, Screen};
use crate::Feed;
use mikoshi_domain::id::RuleId;
use mikoshi_state::command::{Command as Asked, Refusal};
use mikoshi_state::dialog::Dialog;
use mikoshi_state::focus::{Focus, InDialog};
use mikoshi_state::rules::{RuleRow, RuleWords, Ruled, by_default};
use native_components::glyph_button_size;
use native_interface::Control;
use native_interface::aria::Role;
use native_surface::{Job, Point, Rect};
use native_view::{Page, Ui};

/// What stands over the context's own rules, and where there is none.
const OWN: &str = "On this context";
const NO_OWN: &str = "No rules on this context.";
/// The same of those of the contexts above it.
const INHERITED: &str = "Inherited";
const NO_INHERITED: &str = "No rules are inherited from its ancestors.";
/// Which of several rules holds, as the service decides it.
const DECIDES: &str = "Any deny wins. Otherwise the nearest context with a rule for the call decides: there a rule on a \
    target comes before one on the whole tool, and then ask before allow.";
/// What stands over the form.
const NEW: &str = "New rule";
/// What is said while the rules are read.
const READING: &str = "Reading the rules\u{2026}";
/// What follows a rule that was removed since the dialog opened.
const REMOVED: &str = "removed";
/// How high the sheet is at most, in em. It is as high whatever it holds, since a second press comes late, and lands on
/// what stands there by then.
pub(super) const HIGH: f32 = 40.0;
/// How much room, in em, what becomes of a tool's calls without a rule takes beside the choice of the tool, on one line.
const DEFAULT: f32 = 20.0;
/// How many lines beside or over the button that adds are kept free for what is said there.
const KEPT: f32 = 2.0;

/// One thing in the dialog's body, from its top.
enum Line {
    /// Words, by the region that has them.
    Said(Region, Look),
    /// A rule, by its place among the context's own or the inherited ones.
    Rule(RuleId),
    /// A control of the state's.
    Control(InDialog),
}

/// How words look, and how far below what is over them they stand.
#[derive(Clone, Copy)]
enum Look {
    Heading,
    Group,
    Text,
    Note,
    Trouble,
}

/// What stands by the button that adds a rule, from its top.
#[derive(Default)]
pub(super) struct Foot {
    /// What became of the last change.
    news: Option<News>,
    /// What the button does.
    does: Option<Does>,
}

enum News {
    /// Why it wasn't done.
    Trouble(String),
    /// What was done.
    Done(String),
}

enum Does {
    /// It adds this, in parts of which names stand out.
    Adds(Vec<(String, bool)>),
    /// Why it can't be used, which a tool is told with it.
    Why(String),
}

impl Foot {
    /// What of it a tool is told as a region of its own, in order.
    pub(super) fn regions(&self) -> impl Iterator<Item = Region> {
        let news = self.news.as_ref().map(News::region);
        let does = matches!(self.does, Some(Does::Adds(_))).then_some(Region::Chosen);
        news.into_iter().chain(does)
    }

    /// What the button adds, while it can.
    pub(super) fn adds(&self) -> Option<String> {
        match self.does.as_ref()? {
            Does::Adds(said) => Some(said.iter().map(|(text, _)| text.as_str()).collect()),
            Does::Why(_) => None,
        }
    }
}

impl News {
    fn region(&self) -> Region {
        match self {
            Self::Trouble(_) => Region::Trouble,
            Self::Done(_) => Region::LastRule,
        }
    }
}

impl<F: Feed> Screen<F> {
    /// Whether the open dialog is that of the rules of a context that is still there.
    pub(super) fn has_rules(&self) -> bool {
        let state = self.feed.state();
        matches!(state.dialog(), Some(Dialog::Rules { .. })) && !state.dialog_is_over()
    }

    fn ruled(&self) -> Option<&Ruled> {
        match self.feed.state().dialog()? {
            Dialog::Rules { read, .. } => read.shown(),
            _ => None,
        }
    }

    fn rows_of_rules(&self) -> Vec<RuleRow<'_>> {
        let dialog = self.feed.state().dialog();
        dialog.and_then(Dialog::rule_rows).unwrap_or_default()
    }

    fn lines_of_rules(&self) -> Vec<Line> {
        use Line::{Control, Rule, Said};
        let mut lines = vec![Said(Region::Subject, Look::Text)];
        // Over what was read before too, where that shows on.
        let is_failed = self.unruled().is_some();
        if is_failed {
            lines.push(Said(Region::Unruled, Look::Trouble));
            lines.push(Control(InDialog::Reload));
        }
        let Some(ruled) = self.ruled() else {
            if !is_failed {
                lines.push(Said(Region::ReadingRules, Look::Note));
            }
            return lines;
        };
        lines.push(Said(Region::OwnRules, Look::Heading));
        let own = self.rows_of_rules();
        if own.is_empty() {
            lines.push(Said(Region::NoOwnRules, Look::Note));
        }
        let mut unread = (0..).map(|at| Said(Region::UnreadRule(at), Look::Trouble));
        for row in own {
            match row.rule {
                Ok(rule) => {
                    lines.push(Rule(rule.id));
                    lines.push(Control(InDialog::RemoveRule(rule.id)));
                }
                Err(_) => lines.extend(unread.next()),
            }
        }
        lines.push(Said(Region::InheritedRules, Look::Heading));
        if ruled.rules.inherited.is_empty() {
            lines.push(Said(Region::NoInheritedRules, Look::Note));
        }
        for group in ruled.groups() {
            lines.push(Said(Region::RulesFrom(group.context), Look::Group));
            lines.extend(group.rules.iter().map(|rule| Rule(rule.id)));
        }
        let inherited = ruled.rules.inherited.iter();
        for _ in inherited.filter(|it| it.is_err()) {
            lines.extend(unread.next());
        }
        lines.push(Said(Region::Decides, Look::Note));
        lines.push(Said(Region::NewRule, Look::Heading));
        lines.push(Control(InDialog::Tool));
        lines.push(Control(InDialog::Effect));
        lines
    }

    /// Why the rules can't be read, or can't be read again where those that were read stand beneath it.
    fn unruled(&self) -> Option<String> {
        match self.feed.state().dialog()? {
            Dialog::Rules { read, .. } => {
                let error = read.error()?;
                let again = if read.shown().is_some() { " again" } else { "" };
                Some(format!("Couldn't read the rules{again}. {error}"))
            }
            _ => None,
        }
    }

    /// A rule in words, and whether it was removed since the dialog opened.
    fn rule(&self, id: RuleId) -> Option<(RuleWords, bool)> {
        let ruled = self.ruled()?;
        let own = self.rows_of_rules().into_iter();
        let mut own = own.filter_map(|row| Some((row.rule.ok()?, row.is_gone)));
        let mut inherited = ruled.rules.inherited.iter().flatten();
        let own = own.find(|(rule, _)| rule.id == id);
        let (rule, is_gone) = own.or_else(|| Some((inherited.find(|it| it.id == id)?, false)))?;
        Some((ruled.words(rule), is_gone))
    }

    /// Why an entry of the lists can't be read, by its place among those: the context's own first.
    fn unread_rule(&self, at: usize) -> Option<String> {
        let own = self.rows_of_rules().into_iter();
        let own = own.filter_map(|row| row.rule.err().map(ToString::to_string));
        let inherited = self.ruled()?.rules.inherited.iter();
        let inherited = inherited.filter_map(|it| it.as_ref().err().map(ToString::to_string));
        own.chain(inherited).nth(at)
    }

    /// What becomes of the chosen tool's calls where no rule is about them.
    pub(super) fn tool_default(&self) -> Option<String> {
        let tool = self.feed.state().dialog()?.tool()?;
        Some(by_default(&tool.default))
    }

    /// Whether this is the button that adds the rule while something is still to be chosen in it. It goes to that then, which
    /// can be out of view, as a browser's button of a form that isn't filled in does.
    pub(super) fn goes_to_missing(&self, at: &Focus) -> bool {
        *at == Focus::Dialog(InDialog::Confirm)
            && self.feed.state().check(&Asked::GoToMissing).is_ok()
    }

    /// What a region of this dialog says, and what it is.
    pub(super) fn region_of_rules(&self, region: Region) -> Control<Command> {
        let text = |text: &str| (text.to_owned(), Role::Text);
        let (said, role) = match region {
            Region::OwnRules => (OWN.to_owned(), Role::Heading),
            Region::InheritedRules => (INHERITED.to_owned(), Role::Heading),
            Region::NewRule => (NEW.to_owned(), Role::Heading),
            Region::NoOwnRules => text(NO_OWN),
            Region::NoInheritedRules => text(NO_INHERITED),
            Region::Decides => text(DECIDES),
            Region::LastRule => {
                // It is told as it is done, so this is no status.
                let done = self.feed.state().dialog().and_then(Dialog::rule_done);
                text(done.unwrap_or_default())
            }
            Region::ReadingRules => (READING.to_owned(), Role::Status),
            Region::Unruled => (self.unruled().unwrap_or_default(), Role::Alert),
            Region::UnreadRule(at) => text(&self.unread_rule(at).unwrap_or_default()),
            Region::RulesFrom(context) => {
                let groups = self.ruled().map(Ruled::groups).unwrap_or_default();
                let group = groups.into_iter().find(|it| it.context == context);
                text(&group.map_or(String::new(), |it| format!("From {}", it.name)))
            }
            Region::Rule(id) => match self.rule(id) {
                Some((words, true)) => text(&format!("{words}, {REMOVED}")),
                Some((words, false)) => text(&words.to_string()),
                None => text(""),
            },
            _ => text(""),
        };
        Control::inert(said, role)
    }

    /// Declares what the body holds, the controls by the state's own order.
    pub(super) fn declare_rules<'a>(
        &'a self,
        page: &mut Page<'a, Id, Command>,
        controls: &[Focus],
        leave: Leave<'_>,
    ) {
        for line in self.lines_of_rules() {
            match line {
                Line::Said(region, _) => self.declare_said(page, [(region, true)]),
                Line::Rule(id) => self.declare_said(page, [(Region::Rule(id), true)]),
                Line::Control(control) => {
                    self.declare_control(page, &Focus::Dialog(control), leave);
                }
            }
        }
        if controls
            .iter()
            .any(|it| matches!(it, Focus::Dialog(InDialog::Row(_))))
        {
            self.declare_picker(page);
        }
    }

    /// Lays out the body, in a place this wide, with this much room for what has a frame of its own.
    pub(super) fn rules(&self, ui: &mut Ui<'_, Id>, (width, room): (f32, f32)) -> Inside {
        let theme = &self.theme;
        let mut inside = Inside::default();
        for line in self.lines_of_rules() {
            match line {
                Line::Said(Region::Subject, _) => {
                    if let Some(subject) = self.subject_drawn(width) {
                        inside.say(Region::Subject, ui.backend.lay(subject), 0.0);
                    }
                }
                Line::Said(region, look) => {
                    let said = self.region_of_rules(region).name;
                    let (style, gap) = match look {
                        Look::Heading => (theme.title(theme.size.l), theme.space.s),
                        Look::Group => (theme.notes(), theme.space.xs2),
                        Look::Text => (theme.reading(theme.ink), theme.space.xs),
                        Look::Note => (theme.small(theme.muted), theme.space.xs2),
                        Look::Trouble => (theme.small(theme.danger.ink), theme.space.xs2),
                    };
                    let words = self.lines(ui, &said, style, width);
                    inside.say(region, words, gap);
                }
                Line::Rule(id) => self.rule_row(ui, &mut inside, id, width),
                // The rule's row has it.
                Line::Control(InDialog::RemoveRule(_)) => {}
                Line::Control(InDialog::Tool) => self.tool(ui, &mut inside, width),
                Line::Control(control) => {
                    self.flown(ui, &mut inside, &[Id::Dialog(control)], width);
                }
            }
        }
        if self.has_tree() {
            let words = self.lines(ui, self.tree_said().0, theme.notes(), width);
            let at = Point::new(0.0, inside.next(theme.space.xs));
            let place = Rect::sized(at, words.width.ceil(), words.height);
            inside.add(place, Part::Said(words));
            let at = Point::new(0.0, inside.next(theme.space.xs3));
            let high = self.picker_height(ui, room);
            inside.add(Rect::sized(at, width, high), Part::Picker);
        }
        inside
    }

    /// The choice of a tool, and what becomes of its calls when no rule decides: beside it, or under it where there is no
    /// room.
    fn tool(&self, ui: &mut Ui<'_, Id>, inside: &mut Inside, width: f32) {
        let theme = &self.theme;
        let id = Id::Dialog(InDialog::Tool);
        let (wide, high) = self.size(ui, &id, width);
        let place = Rect::sized(Point::new(0.0, inside.next(theme.space.xs)), wide, high);
        inside.put(id, place);
        let said = self.tool_default().unwrap_or_default();
        let style = theme.small(theme.muted);
        let line = style.line;
        let left = place.right + theme.space.xs;
        let words = if width - left >= theme.em(DEFAULT) {
            let words = self.lines(ui, &said, style, width - left);
            let top = (place.center().y - words.height / 2.0).max(place.top);
            (Point::new(left, top.round()), words)
        } else {
            // Its line is there before a tool is chosen: what is under it is about to be pressed.
            let top = inside.next(theme.space.xs3);
            inside.grow(top + line);
            (Point::new(0.0, top), self.lines(ui, &said, style, width))
        };
        let (at, words) = words;
        let place = Rect::sized(at, words.width.ceil(), words.height);
        inside.add(place, Part::Said(words));
    }

    /// A rule, and beside one of the context's own the button that removes it. The row is as high as once it is removed, so
    /// that none under it moves then.
    fn rule_row(&self, ui: &mut Ui<'_, Id>, inside: &mut Inside, id: RuleId, width: f32) {
        let theme = &self.theme;
        let Some((words, is_gone)) = self.rule(id) else {
            return;
        };
        let button = Id::Dialog(InDialog::RemoveRule(id));
        let size = ui
            .control(&button)
            .map(|_| glyph_button_size(ui, theme, None));
        let inset = theme.space.xs;
        let taken = size.map_or(0.0, |(wide, _)| wide + theme.space.xs);
        let across = (width - inset - taken).max(1.0);
        let mut lay = |is_gone| ui.backend.lay(self.rule_drawn(&words, is_gone, across));
        let laid = lay(is_gone);
        let most = if size.is_some() {
            laid.height.max(lay(!is_gone).height)
        } else {
            laid.height
        };
        let line = theme.reading(theme.ink).line;
        let high = size.map_or(0.0, |(_, high)| high);
        let down = ((high.max(line) - line) / 2.0).round();
        let top = inside.next(theme.space.xs3);
        let place = Rect::sized(
            Point::new(inset, top + down),
            laid.width.ceil(),
            laid.height,
        );
        inside.add(place, Part::Words(Region::Rule(id), laid));
        inside.grow(top + (down + most).max(high));
        if let Some((wide, high)) = size {
            let at = Point::new(width - wide, top);
            inside.put(button, Rect::sized(at, wide, high));
        }
    }

    fn rule_drawn(&self, words: &RuleWords, is_gone: bool, width: f32) -> Job {
        let theme = &self.theme;
        let (ink, muted) = if is_gone {
            (theme.muted, theme.muted)
        } else {
            (theme.ink, theme.muted)
        };
        let style = theme.reading(ink);
        let mut job = Job::new("", style.clone());
        job.push(&words.effect, style.clone().weighing(theme.strong));
        job.push(" ", style.clone());
        job.push(&words.tool, theme.code(ink));
        if let Some((argument, values)) = &words.only {
            job.push(&format!(" when {argument} is "), theme.reading(muted));
            job.push(values, style);
        }
        if is_gone {
            job.push(&format!(" \u{b7} {REMOVED}"), theme.reading(muted));
        }
        job.width = width;
        job
    }

    /// What stands by the button that adds: what became of the last change, and under it what the button does or why it
    /// can't.
    pub(super) fn foot_of_rules(&self) -> Foot {
        if !self.has_rules() {
            return Foot::default();
        }
        let state = self.feed.state();
        let done = || state.dialog().and_then(Dialog::rule_done);
        let trouble = state.trouble().map(News::Trouble);
        Foot {
            news: trouble.or_else(|| Some(News::Done(done()?.to_owned()))),
            does: self.confirm_does(),
        }
    }

    fn confirm_does(&self) -> Option<Does> {
        let state = self.feed.state();
        let dialog = state.dialog()?;
        if state.is_read_only() {
            // Else it would ask for what can't be chosen.
            return Some(Does::Why(Refusal::ReadOnly.to_string()));
        }
        let confirm = state.control(&Focus::Dialog(InDialog::Confirm))?;
        let offer = confirm.kind.click()?;
        let words = match (offer, dialog.rule_written()) {
            (Ok(_) | Err(Refusal::Busy), Some(words)) => words,
            (Err(why), _) => return Some(Does::Why(why.to_string())),
            (Ok(_), None) => return None,
        };
        let plain = |text: &str| (text.to_owned(), false);
        let name = |text: String| (text, true);
        let on = dialog.subject()?.to_string();
        let mut said = vec![
            plain("Adds "),
            name(words.to_string()),
            plain(" on "),
            name(on),
        ];
        if let Some(outdone) = dialog.rule_outdone() {
            said.push(plain(". It changes nothing while "));
            said.push(match outdone.on {
                Some(above) => name(above),
                None => plain("this context"),
            });
            said.extend([plain(" has "), name(outdone.rule.to_string()), plain(".")]);
        }
        Some(Does::Adds(said))
    }

    /// The same as it is drawn, line under line in a place this wide.
    pub(super) fn foot_drawn(&self, ui: &mut Ui<'_, Id>, width: f32) -> Beside {
        let theme = &self.theme;
        let words = |text: String, ink| Job::new(text, theme.reading(ink));
        let foot = self.foot_of_rules();
        let news = foot.news.map(|news| {
            let region = Some(news.region());
            match news {
                News::Trouble(why) => (region, words(why, theme.danger.ink)),
                News::Done(done) => (region, words(done, theme.ink)),
            }
        });
        let does = foot.does.map(|does| match does {
            Does::Adds(said) => (Some(Region::Chosen), self.drawn(said, width)),
            Does::Why(why) => (None, words(why, theme.muted)),
        });
        let lines = news.into_iter().chain(does);
        let lines = lines.map(|(region, job)| (region, ui.backend.lay(Job { width, ..job })));
        Beside {
            lines: lines.collect(),
            gap: theme.space.xs3,
            least: KEPT * theme.reading(theme.ink).line,
        }
    }
}
