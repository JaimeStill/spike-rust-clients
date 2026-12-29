//! The events of the signal flow: each that is kept, the oldest first, with its members and, on demand, its data. The list
//! opens at the oldest, and follows its end while the person is there. Which there are is the state's; which of them have their data open is the
//! dialog's own, and goes with it.

use super::body::EVENTS;
use super::{Command, Id, Region, Screen};
use crate::Feed;
use mikoshi_domain::content::json::format_json;
use mikoshi_domain::signals::{Arrival, Data, Flow, Signal};
use mikoshi_domain::time::Zone;
use mikoshi_state::dialog::Dialog;
use mikoshi_state::signals::SignalsView;
use native_components::glyph::octicons;
use native_components::{Marked, Row, RowLaid, Theme, Tone, glyph, look};
use native_frame::Effect;
use native_interface::aria::Role;
use native_interface::{Control, Key, Kind, Many};
use native_surface::{Backend, Job, Laid, Point, Rect};
use native_view::{List, Page, Painter, Ui, width_inside};
use std::collections::BTreeMap;
use std::rc::Rc;

/// What is said where none came.
pub(super) const NONE: &str = "No events yet.";
/// How wide the members' names are at the most, in em, and how much of the row.
const NAMES: f32 = 9.0;
const SHARE: f32 = 0.4;

/// What a person does in the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// Goes to the event with this number.
    Go(u64),
    /// Shows its data, or hides it.
    Show(u64),
}

/// The list, and what of it is open, as long as its dialog.
pub(super) struct EventLog {
    /// Which dialog it is of.
    of: u64,
    list: List<Id, Option<Rc<Lines>>>,
    /// The data of those that are open, as it is read: to lay it out on its lines again for each page takes milliseconds.
    open: BTreeMap<u64, String>,
    /// The event that a person was last on, where Tab stops. Before that it is the first.
    at: Option<u64>,
    /// Goes up as one is opened or closed.
    turned: u64,
}

impl EventLog {
    pub(super) fn new(of: u64) -> Self {
        // It opens at the oldest, and follows once a person has gone to the end.
        Self {
            of,
            list: List::new(EVENTS, true).from_the_top(),
            open: BTreeMap::new(),
            at: None,
            turned: 0,
        }
    }

    /// Notes that the focus is on it.
    pub(super) fn note(&mut self, number: u64) {
        self.at = Some(number);
    }
}

/// The events as the rows of a list.
struct Rows<'a> {
    view: &'a SignalsView,
    log: &'a EventLog,
    theme: &'a Theme,
    zone: &'a Zone,
    /// How wide the list is, with its scroll bar, and how far its words keep off its edges.
    width: f32,
    inset: f32,
}

/// The members of an event under its type, each by its name.
fn members<'a>(flow: &Flow, signal: &'a Signal) -> Vec<(&'a str, String)> {
    let subject = flow.subject_of(signal).map(|it| it.into_owned());
    let own = [
        ("source", Some(signal.source.clone())),
        ("subject", subject),
        ("id", Some(signal.id.clone())),
    ];
    let own = own
        .into_iter()
        .filter_map(|(name, said)| Some((name, said?)));
    let more = signal.extensions.iter();
    let more = more.map(|(name, said)| (name.as_str(), said.clone()));
    own.chain(more)
        .filter(|(_, said)| !said.is_empty())
        .collect()
}

/// The data as it is read: JSON on lines of its own, and else as it was sent.
fn data_text(data: &Data) -> String {
    let text = data.text();
    match data {
        Data::Json(_) => format_json(&text, usize::MAX).unwrap_or_else(|_| text.into_owned()),
        _ => text.into_owned(),
    }
}

impl<'a> Rows<'a> {
    fn flow(&self) -> &'a Flow {
        self.view.flow()
    }

    fn arrival(&self, index: usize) -> Option<&'a Arrival> {
        self.flow().log().get(index)
    }

    fn number(&self, index: usize) -> u64 {
        // They are counted from 1.
        self.arrival(index).map_or(0, |it| it.number)
    }

    fn when(&self, signal: &Signal) -> Option<String> {
        let time = signal.time?.local(self.zone);
        Some(time.in_words_to_the_second())
    }

    /// The data of the one with this number, where that is open.
    fn opened(&self, number: u64) -> Option<&'a str> {
        self.log.open.get(&number).map(String::as_str)
    }
}

impl Many<Id, Command> for Rows<'_> {
    fn count(&self) -> usize {
        self.flow().log().len()
    }

    fn id(&self, index: usize) -> Id {
        Id::Event(self.number(index))
    }

    fn index(&self, id: &Id) -> Option<usize> {
        let Id::Event(number) = id else { return None };
        self.flow().log().place(*number)
    }

    fn control(&self, index: usize) -> Control<Command> {
        let Some(Arrival { number, event, .. }) = self.arrival(index) else {
            return Control::inert("", Role::ListItem);
        };
        let go = |to: usize| Command::Event(Act::Go(self.number(to)));
        let last = self.count().saturating_sub(1);
        let moves = [
            (Key::Up, index.checked_sub(1)),
            (Key::Down, Some(index + 1).filter(|to| *to <= last)),
            (Key::Home, Some(0)),
            (Key::End, Some(last)),
        ];
        let moves = moves.into_iter();
        let moves = moves.filter_map(|(key, to)| Some((key, go(to?)))).collect();
        let (name, about, has_data) = match event {
            Ok(signal) => {
                let has_data = signal.data != Data::None;
                let said = members(self.flow(), signal).into_iter();
                let said = said.map(|(name, said)| format!("{name} {said}"));
                let data = match (has_data, self.opened(*number)) {
                    (false, _) => "no data".to_owned(),
                    (true, None) => "data hidden".to_owned(),
                    (true, Some(text)) => format!("data {text}"),
                };
                let said = self.when(signal).into_iter().chain(said).chain([data]);
                let about = said.collect::<Vec<_>>().join(", ");
                (signal.kind.clone(), Some(about), has_data)
            }
            Err(unreadable) => (unreadable.to_string(), None, false),
        };
        let activate = has_data.then_some(Command::Event(Act::Show(*number)));
        let kind = Kind::Row {
            activate,
            moves,
            acts: Vec::new(),
        };
        let role = if has_data {
            Role::Button
        } else {
            Role::ListItem
        };
        Control {
            about,
            role: Some(role),
            ..Control::new(name, kind)
        }
    }

    fn version(&self) -> u64 {
        // Both only go up.
        self.view.edition() + self.log.turned
    }

    fn stop(&self) -> Option<usize> {
        let at = self.log.at.and_then(|at| self.index(&Id::Event(at)));
        at.or((self.count() > 0).then_some(0))
    }
}

/// An event as it is laid out, from its corner: the row of a list, as any is, which holds its members and its data too.
pub(super) struct Lines {
    row: RowLaid,
    words: Vec<(Point, Rc<Laid>)>,
    /// The box behind its data.
    data: Option<Rect>,
    /// Where the sign is that says whether its data shows.
    sign: Option<(Point, bool)>,
}

impl Rows<'_> {
    /// Finds the place of what an event's row holds, from where its words end, and how high that is.
    fn lay_held(
        &self,
        backend: &mut dyn Backend,
        (signal, number): (&Signal, u64),
    ) -> (Lines, f32) {
        let (theme, gap) = (self.theme, self.theme.space.xs3);
        let left = self.inset;
        let inner = (width_inside(self.width) - 2.0 * left).max(1.0);
        let mut lay = |text: &str, style, width: f32| {
            let mut job = Job::new(text, style);
            job.width = width.max(1.0);
            backend.lay(job)
        };
        let quiet = theme.small(theme.muted);
        let mut words = Vec::new();
        let mut top = 0.0;
        let members = members(self.flow(), signal);
        let names = theme.em(NAMES).min(inner * SHARE).round();
        let mut each = members.iter();
        // Where a name has no room beside what it names, each stands over it, so that none breaks within a word.
        let is_beside = each.all(|(it, _)| lay(it, quiet.clone(), inner).width <= names);
        for (name, said) in members {
            let (across, down) = if is_beside {
                (names + gap, 0.0)
            } else {
                (0.0, 1.0)
            };
            let name = lay(name, quiet.clone(), inner);
            let said = lay(&said, theme.small(theme.ink), inner - across);
            let down = down * name.height;
            let high = name.height.max(down + said.height);
            words.push((Point::new(left, top), name));
            words.push((Point::new(left + across, top + down), said));
            top += high;
        }
        let has_data = signal.data != Data::None;
        let label = lay(if has_data { "Data" } else { "No data" }, quiet, inner);
        let opened = self.opened(number).filter(|_| has_data);
        let sign = has_data.then_some((Point::new(left, top), opened.is_some()));
        let across = if has_data { label.height + gap } else { 0.0 };
        let high = label.height;
        words.push((Point::new(left + across, top), label));
        top += high;
        let mut data = None;
        if let Some(text) = opened {
            let pad = theme.space.xs2;
            let code = lay(text, theme.code(theme.ink), inner - 2.0 * pad);
            let high = code.height + 2.0 * pad;
            let around = Rect::sized(Point::new(left, top + gap), inner, high);
            words.push((around.corner().moved(pad, pad), code));
            data = Some(around);
            top = around.bottom;
        }
        let lines = Lines {
            row: RowLaid::default(),
            words,
            data,
            sign,
        };
        (lines, top)
    }
}

impl Painter<Id> for Rows<'_> {
    type Laid = Lines;

    fn lay(&self, backend: &mut dyn Backend, index: usize) -> (Rc<Lines>, f32) {
        let number = self.number(index);
        let event = self.arrival(index).map(|it| &it.event);
        let (row, held) = match event {
            Some(Ok(signal)) => {
                let mut row = Row::new(signal.kind.as_str());
                row.more = self.when(signal).map(Marked::from).into_iter().collect();
                (row, Some(self.lay_held(backend, (signal, number))))
            }
            Some(Err(unreadable)) => (Row::of(Tone::Trouble, unreadable.to_string()), None),
            None => (Row::default(), None),
        };
        let mut row = row.lay_in(backend, self.theme, (self.width, self.inset));
        let (mut lines, high) = held.unwrap_or_else(|| {
            let lines = Lines {
                row: RowLaid::default(),
                words: Vec::new(),
                data: None,
                sign: None,
            };
            (lines, 0.0)
        });
        // Nobody can do anything with one that has no data.
        row.does = lines.sign.is_some();
        let down = row.hold(high);
        for (at, _) in &mut lines.words {
            *at = at.moved(0.0, down);
        }
        lines.data = lines.data.map(|it| it.moved(0.0, down));
        lines.sign = lines.sign.map(|(at, shows)| (at.moved(0.0, down), shows));
        let height = row.height;
        (Rc::new(Lines { row, ..lines }), height)
    }

    fn paint(&self, ui: &mut Ui<'_, Id>, index: usize, place: Rect, lines: &Lines) {
        let theme = self.theme;
        let right = place.left + self.width;
        let id = self.id(index);
        lines.row.show(ui, theme, (&id, place, right), false);
        if let Some(data) = lines.data {
            let data = data.moved(place.left, place.top);
            ui.backend.fill(data, theme.radius.s, theme.bg.raised);
        }
        if let Some((at, is_open)) = lines.sign {
            let sign = if is_open {
                octicons::CHEVRON_DOWN
            } else {
                octicons::CHEVRON_RIGHT
            };
            let size = theme.small(theme.muted).line.round();
            let at = at.moved(place.left, place.top);
            glyph(ui.backend, sign, at, size, theme.muted);
        }
        for (at, words) in &lines.words {
            let at = at.moved(place.left, place.top);
            ui.backend.text(at, words, None);
        }
    }

    fn opened(&self) -> usize {
        self.log.open.len()
    }

    fn is_whole(&self) -> bool {
        true
    }
}

impl<F: Feed> Screen<F> {
    /// Whether the open dialog is that of the events.
    pub(super) fn has_events(&self) -> bool {
        self.feed.state().dialog() == Some(&Dialog::Events)
    }

    /// How many events were read, as the foot of their dialog says it.
    pub(super) fn events_read(&self) -> Option<String> {
        let view = self.feed.state().signals().filter(|_| self.has_events());
        view.map(SignalsView::counted)
    }

    fn event_rows<'a>(&'a self, log: &'a EventLog, (width, inset): (f32, f32)) -> Option<Rows<'a>> {
        let state = self.feed.state();
        Some(Rows {
            view: state.signals()?,
            log,
            theme: &self.theme,
            zone: state.zone(),
            width,
            inset,
        })
    }

    /// The list of the dialog that is open, which begins anew with each.
    pub(super) fn follow_events(&mut self) {
        let of = self.feed.state().dialogs();
        if self.has_events() && self.events.of != of {
            self.events = EventLog::new(of);
        }
        // What the log let go of isn't kept here.
        let log = self.feed.state().signals().map(|it| it.flow().log());
        let open = &mut self.events.open;
        open.retain(|number, _| log.is_some_and(|it| it.place(*number).is_some()));
    }

    /// The numbers of the events whose data is held, for a test.
    #[cfg(feature = "testing")]
    pub fn events_open(&self) -> Vec<u64> {
        self.events.open.keys().copied().collect()
    }

    /// Declares them in the dialog's body, which they scroll.
    pub(super) fn declare_events<'a>(&'a self, page: &mut Page<'a, Id, Command>) {
        let rows = self.event_rows(&self.events, (0.0, 0.0));
        let Some(rows) = rows.filter(|rows| rows.count() > 0) else {
            self.declare_said(page, [(Region::NoEvents, true)]);
            return;
        };
        self.events.list.declare(page);
        page.add_many(EVENTS, rows);
    }

    /// Shows them in the dialog's body.
    pub(super) fn show_events(&mut self, ui: &mut Ui<'_, Id>, view: Rect, left: f32) {
        let mut log = std::mem::replace(&mut self.events, EventLog::new(0));
        let mut list = std::mem::replace(&mut log.list, List::new(EVENTS, true));
        // Within the edge of the dialog.
        let place = view.inset(self.theme.width.thin, 0.0);
        let look = look(&self.theme, width_inside(place.width()));
        let sizes = (place.width(), left - place.left);
        if let Some(rows) = self.event_rows(&log, sizes) {
            if rows.count() == 0 {
                let id = Id::Region(Region::NoEvents);
                let words = ui.words(NONE, self.theme.small(self.theme.muted));
                let at = Point::new(left, view.top + self.theme.space.xs);
                ui.place(&id, Rect::sized(at, words.width.ceil(), words.height));
                ui.backend.text(at, &words, None);
            } else {
                list.show(ui, place, &look, &rows, &rows);
            }
        }
        log.list = list;
        self.events = log;
    }

    /// Does what a person asks in the list.
    pub(super) fn act_on_events(&mut self, act: Act) {
        let text = |number| {
            let log = self.feed.state().signals()?.flow().log();
            let arrival = log.get(log.place(number)?)?;
            Some(data_text(&arrival.event.as_ref().ok()?.data))
        };
        let log = &mut self.events;
        match act {
            Act::Go(number) => self.goes_to = Some(Effect::Focus(Id::Event(number))),
            Act::Show(number) => {
                if log.open.remove(&number).is_none() {
                    log.open.extend(text(number).map(|text| (number, text)));
                }
                log.turned += 1;
            }
        }
    }
}
