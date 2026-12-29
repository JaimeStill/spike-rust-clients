//! Each control as a person sees it, by its role, and how much room it takes.

use super::answers::ANALYSIS_NAME;
use super::decisions::decides;
use super::dialog::is_row;
use super::filter::{is_in_filter, is_operator, label_of, removes};
use super::names::field_of;
use super::signals::JOBS;
use super::{Id, Screen};
use crate::Feed;
use mikoshi_domain::chat::Session;
use mikoshi_state::command::Field;
use mikoshi_state::focus::{
    AGAIN, Bound, FIND_CHAT, Focus, InDetails, InDialog, InHeader, InView, SESSION_AGAIN,
    STOP_READING, TRYING, show_all,
};
use mikoshi_state::numbers::CallNumber;
use mikoshi_state::state::State;
use mikoshi_state::view::Playback;
use native_components::glyph::octicons;
use native_components::{
    Content, Kind, Label, Prompt, Theme, button_filling, button_saying, button_within, check,
    check_size, choice, choice_height, field, field_height, glyph_button, glyph_button_size,
    label_size_within, named_height, select, select_height, select_size, select_width, slider,
    stepper, stepper_height, stepper_inline, tabs, tabs_size,
};
use native_interface::Kind as Does;
use native_surface::{Job, Point, Rect, Segment, Style};
use native_view::Ui;
use std::borrow::Cow;

/// Shows how many there are of what a button is about over its corner, as the web client does, where there are any.
pub(super) fn count(ui: &mut Ui<'_, Id>, theme: &Theme, count: usize, button: Rect) {
    if count == 0 {
        return;
    }
    let size = theme.size.xs;
    let line = (size * theme.leading.ui).round();
    let style = Style {
        size,
        line,
        ..theme.words(theme.accent.on)
    };
    let words = ui.words(&count.to_string(), style);
    let wide = (words.width + 2.0 * theme.space.xs3).max(line).ceil();
    let corner = Point::new(button.right - wide, button.top);
    let corner = corner.moved((wide / 4.0).round(), -(line / 4.0).round());
    let pill = Rect::sized(corner, wide, line);
    ui.backend.fill(pill, line / 2.0, theme.accent.solid);
    let at = Point::new(pill.center().x - words.width / 2.0, pill.top);
    ui.backend.text(at, &words, None);
}

/// What a select says while nothing is chosen in it, as while a session's place names an agent that isn't there.
fn unchosen(id: &Id) -> &'static str {
    match id {
        Id::Dialog(InDialog::Tool) => "Choose a tool",
        _ => "Choose an agent",
    }
}

/// How wide a condition's operator is at least, in em, so that the values line up.
const OPERATOR: f32 = 5.0;
/// From what width, in em, the choice of agent has its name beside it, though the agent's name is cut for that.
const NAMED: f32 = 16.0;

/// Where the name of a select stands. A condition's row has its number, and the selects say what they are by what they hold,
/// as in the web client. In a narrow place the choice of agent has the room of its name, unless both fit.
fn label_at(ui: &mut Ui<'_, Id>, theme: &Theme, id: &Id, width: f32) -> Label {
    match id {
        _ if is_in_filter(id) => Label::Hidden,
        Id::View(InView::Agent) if width < theme.em(NAMED) => {
            let whole = (f32::INFINITY, Label::Beside, unchosen(id));
            // A place that was moved is as wide as before but for a rounding.
            if select_size(ui, theme, id, whole).0 <= width + 0.5 {
                Label::Beside
            } else {
                Label::Hidden
            }
        }
        _ => Label::Beside,
    }
}

/// Whether a choice is the tabs of an item's details, and whether a button closes those.
fn is_tabs(id: &Id) -> bool {
    *id == Id::Details(InDetails::Tabs)
}

fn closes_details(id: &Id) -> bool {
    *id == Id::Details(InDetails::Close)
}

/// What was written so far to go with a denial.
fn note(state: &State, call: CallNumber) -> String {
    let chat = state.shown_chat();
    chat.map(|chat| chat.chosen(call).note).unwrap_or_default()
}

/// How wide and high a field is for a number: for this one, or for three digits.
pub(super) fn number_size(ui: &mut Ui<'_, Id>, theme: &Theme, number: &str) -> (f32, f32) {
    let digits = ui.words(number, theme.control(theme.ink)).width;
    let digit = ui.words("0", theme.control(theme.ink)).width;
    let around = 2.0 * (theme.space.xs2 + theme.width.thin) + 2.0;
    let wide = digits.max(3.0 * digit) + around;
    (wide.ceil(), field_height(theme, 1, false))
}

impl<F: Feed> Screen<F> {
    /// How wide and high a control is, where there is room for one this wide: a name that has none on a line takes more of
    /// them. Who asks says how much room there is, so that it is drawn as high as it was measured.
    ///
    /// Three give the whole row, though something stands beside the control: the search's filters, an item's retry, and the
    /// buttons by the message. Each name is a word or two and takes its line; one that filled the row would lie over what is
    /// beside it.
    pub(super) fn size(&self, ui: &mut Ui<'_, Id>, id: &Id, width: f32) -> (f32, f32) {
        let theme = &self.theme;
        let Some(control) = ui.control(id) else {
            return (0.0, 0.0);
        };
        if let Some(names) = self.names_of_again(id) {
            // As large as whatever it may say, so that nothing moves as it tries.
            let [one, two] = names.map(|it| label_size_within(ui, theme, &*it, width));
            return (one.0.max(two.0), one.1.max(two.1));
        }
        match control.kind {
            Does::Check { .. } => check_size(ui, theme, label_of(id, &control.name), width),
            Does::Choice { .. } if is_tabs(id) => tabs_size(ui, theme, id),
            Does::Button(()) if closes_details(id) => glyph_button_size(ui, theme, None),
            Does::Choice { .. } if is_row(id) => (width, stepper_height(ui, theme, id, width)),
            Does::Choice { .. } => (width, choice_height(ui, theme, id, width)),
            Does::Select { .. } => {
                let label = label_at(ui, theme, id, width);
                if *id == Id::View(InView::Job) {
                    let wide = theme.em(JOBS).min(width);
                    return (wide, select_height(ui, theme, id, (wide, label)));
                }
                if *id == Id::View(InView::Agent) {
                    // As wide as this one's name, and how it stands beside it, or beneath.
                    return select_size(ui, theme, id, (width, label, unchosen(id)));
                }
                let least = if is_operator(id) { OPERATOR } else { 0.0 };
                let wide = select_width(ui, theme, id, (width, label));
                let wide = wide.max(theme.em(least)).min(width);
                (wide, select_height(ui, theme, id, (wide, label)))
            }
            // It says in itself what it is.
            Does::Field { .. } if field_of(id) == Some(Field::Chats) => {
                (width, field_height(theme, 1, false))
            }
            Does::Field { .. } | Does::Area { .. } | Does::Lines => {
                let name = (control.name.as_str(), width);
                (width, named_height(ui, theme, name, 1))
            }
            Does::Inert if *id == Id::Dialog(InDialog::Warnings) => {
                // Set in from its ring, which goes round it.
                let pad = theme.space.xs;
                let about = control.about.as_deref();
                let mut job = Job::new(about.unwrap_or_default(), self.running());
                job.width = (width - 2.0 * pad).max(1.0);
                (width, ui.backend.lay(job).height.ceil() + 2.0 * pad)
            }
            Does::Inert => {
                let words = ui.words(&control.name, self.heading());
                (words.width.ceil(), words.height)
            }
            _ => label_size_within(ui, theme, self.content(id, &control.name), width),
        }
    }

    /// What a dialog says in running text, such as the warnings of a palette.
    fn running(&self) -> Style {
        Style {
            color: self.theme.ink,
            ..self.theme.notes()
        }
    }

    /// Whether a control deletes something at once.
    fn destroys(&self, id: &Id) -> bool {
        *id == Id::Dialog(InDialog::Confirm) && self.feed.state().removal().is_some()
    }

    /// Whether it is the first thing to do with a file that has a card: to play it, or else to have it.
    fn is_first(&self, id: &Id) -> bool {
        match id {
            Id::View(InView::Play) => !matches!(self.playback(), Some(Playback::Coming(_))),
            _ => false,
        }
    }

    /// The icon before a button's words.
    fn icon_of(&self, id: &Id) -> Option<&'static [Segment]> {
        match id {
            _ if self.destroys(id) => Some(octicons::TRASH),
            Id::View(InView::Play) if self.playback() == Some(Playback::Unasked) => {
                Some(octicons::PLAY)
            }
            _ => None,
        }
    }

    /// What a button shows: its name, or fewer words where what stands beside it says the rest, after an icon where it deletes
    /// something, plays a recording, or hands a file over.
    pub(super) fn content<'a>(&self, id: &Id, name: &'a str) -> Content<'a> {
        Content {
            icon: self.icon_of(id),
            words: Some(self.short(id).unwrap_or(name)),
            key: None,
        }
    }

    pub(super) fn heading(&self) -> Style {
        self.theme.heading(self.theme.size.l, self.theme.ink)
    }

    /// All that the button may say that reads again what couldn't be read, or the rest of a text, where `id` is that button.
    fn names_of_again(&self, id: &Id) -> Option<[Cow<'static, str>; 2]> {
        match id {
            Id::View(InView::Reload) if self.feed.state().shown_chat().is_some() => {
                Some([SESSION_AGAIN, TRYING].map(Cow::from))
            }
            Id::View(InView::Reload) | Id::Dialog(InDialog::Reload) => {
                Some([AGAIN, TRYING].map(Cow::from))
            }
            Id::View(InView::Fetch | InView::FetchBelow) => {
                self.item()?.content()?.rest()?;
                let all = show_all(self.detail()?.item.size);
                Some([all.into(), STOP_READING.into()])
            }
            _ => None,
        }
    }

    /// Shows a control by what it is to a person.
    pub(super) fn put(&self, ui: &mut Ui<'_, Id>, id: &Id, rect: Rect) {
        let theme = self.theme.clone();
        let Some(control) = ui.control(id) else {
            return;
        };
        let at = |_, _| rect.corner();
        match control.kind {
            Does::Button(()) if matches!(id, Id::Dialog(InDialog::RemoveRule(_))) => {
                glyph_button(ui, &theme, id, (octicons::TRASH, None), rect);
            }
            Does::Button(()) if matches!(id, Id::Larger | Id::Smaller) => {
                let sign = if *id == Id::Larger {
                    octicons::PLUS
                } else {
                    octicons::DASH
                };
                glyph_button(ui, &theme, id, (sign, None), rect);
            }
            Does::Button(()) if self.names_of_again(id).is_some() => {
                let content = (id, control.name.as_str());
                button_filling(ui, &theme, Kind::Plain, content, rect);
            }
            Does::Button(()) if removes(id) || closes_details(id) => {
                glyph_button(ui, &theme, id, (octicons::X, None), rect);
            }
            Does::Button(()) => {
                // Send looks as any other button, as the web's does.
                let goes_on = *id == Id::Dialog(InDialog::Confirm)
                    && !self.goes_to_missing(&Focus::Dialog(InDialog::Confirm));
                if decides(id).is_some() {
                    return self.show_deciding(ui, &theme, (id, control), rect);
                }
                let kind = if self.destroys(id) {
                    Kind::Danger
                } else if goes_on || self.is_first(id) {
                    Kind::Primary
                } else {
                    Kind::Plain
                };
                let content = self.content(id, &control.name);
                button_saying(ui, &theme, kind, (id, content), rect.width(), at);
            }
            Does::Link(()) => drop(button_within(ui, &theme, Kind::Link, id, rect.width(), at)),
            Does::Check { .. } => {
                check(ui, &theme, id, (rect, label_of(id, &control.name)));
            }
            Does::Slider(_) => slider(ui, &theme, id, (rect, false)),
            Does::Choice { .. } if is_tabs(id) => tabs(ui, &theme, id, rect),
            Does::Choice { .. } if is_row(id) => stepper(ui, &theme, id, rect),
            Does::Choice { .. } if *id == Id::View(InView::PageSize) => {
                stepper_inline(ui, &theme, id, rect);
            }
            Does::Field { .. }
                if control.refused.is_some() && field_of(id) == Some(Field::Page) =>
            {
                self.only_page(ui, id, rect);
            }
            Does::Choice { .. } => choice(ui, &theme, id, rect),
            Does::Menu { .. } => self.actions.show_menu(ui, &theme, id, rect),
            Does::Select { .. } => {
                let label = label_at(ui, &theme, id, rect.width());
                select(ui, &theme, id, (rect, label, unchosen(id)));
            }
            Does::Field { .. } | Does::Area { .. } | Does::Lines => self.edit(ui, id, rect),
            Does::Inert | Does::Row { .. } => {
                let is_said = *id == Id::Dialog(InDialog::Warnings);
                let style = if is_said {
                    self.running()
                } else {
                    self.heading()
                };
                let text = if is_said {
                    control.about.as_deref().unwrap_or_default()
                } else {
                    &control.name
                };
                let pad = if is_said { theme.space.xs } else { 0.0 };
                let mut job = Job::new(text, style);
                job.width = (rect.width() - 2.0 * pad).max(1.0).ceil();
                let words = ui.backend.lay(job);
                ui.place(id, rect);
                ui.backend.text(rect.corner().moved(pad, pad), &words, None);
                if ui.is_marked(id) && !is_said {
                    native_components::ring(ui, &theme, rect);
                }
            }
        }
    }

    /// Shows the number of the only page there is, which nobody can change.
    fn only_page(&self, ui: &mut Ui<'_, Id>, id: &Id, rect: Rect) {
        let theme = &self.theme;
        ui.place(id, rect);
        ui.backend.fill(rect, theme.radius.s, theme.bg.raised);
        ui.backend
            .edge(rect, theme.radius.s, theme.width.thin, theme.rule);
        let words = ui.words(&self.number(), theme.control(theme.muted));
        let at = rect.center().moved(-words.width / 2.0, -words.height / 2.0);
        ui.backend.text(at, &words, None);
        if ui.is_marked(id) {
            native_components::ring(ui, theme, rect);
        }
    }

    /// What an empty field says of itself, drawn in it and told alike, where it says anything.
    pub(super) fn prompt(&self, field: Field) -> Option<String> {
        let state = self.feed.state();
        match field {
            Field::Search if state.query().is_empty() => Some(state.search_prompt()),
            Field::Chats if state.chats_typed().is_empty() => Some(FIND_CHAT.to_owned()),
            Field::Message if state.draft().is_empty() => Some(state.message_prompt().to_owned()),
            Field::AnswerName(seq) if self.feed.state().answer_name(seq).is_empty() => {
                Some(Session::usual_name(seq))
            }
            _ => None,
        }
    }

    /// Shows a field with its text in it: the state's, but for the page of a PDF.
    fn edit(&self, ui: &mut Ui<'_, Id>, id: &Id, rect: Rect) {
        if *id == Id::PageNumber {
            let prompt = Prompt {
                words: "",
                name: None,
                key: None,
                is_short: true,
            };
            field(
                ui,
                &self.theme,
                id,
                rect,
                (&self.page_number(), Some(prompt)),
            );
            return;
        }
        let Some(which) = field_of(id) else {
            return;
        };
        // The name of these stands nowhere: what is in them says what they are, or the arrows and the row beside them.
        let is_named = !matches!(
            which,
            Field::Search
                | Field::Chats
                | Field::Message
                | Field::Page
                | Field::Condition(_)
                | Field::AnswerName(_)
        );
        let words = (!is_named).then(|| self.prompt(which).unwrap_or_default());
        let key = Bound::Header(InHeader::Search).binding();
        let key = key
            .filter(|_| which == Field::Search && self.shows_keys())
            .and_then(|it| it.mark());
        let prompt = words.as_deref().map(|words| Prompt {
            words,
            // A tool is told of which answer.
            name: matches!(which, Field::AnswerName(_)).then_some(ANALYSIS_NAME),
            key: key.as_deref(),
            is_short: which == Field::Page,
        });
        let number = self.number();
        let text = match which {
            Field::Page => &number,
            Field::Search => self.feed.state().query(),
            Field::Chats => self.feed.state().chats_typed(),
            Field::Message => self.feed.state().draft(),
            Field::AnswerName(seq) => self.feed.state().answer_name(seq),
            Field::Note(call) => &note(self.feed.state(), call),
            _ => self
                .feed
                .state()
                .dialog()
                .and_then(|dialog| dialog.text(which))
                .unwrap_or(""),
        };
        field(ui, &self.theme, id, rect, (text, prompt));
    }
}
