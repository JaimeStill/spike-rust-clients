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
use native_components::{Theme, glyph, look, ring};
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
    /// Where the focus goes next.
    goes: Option<u64>,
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
            goes: None,
        }
    }

    /// Where the focus is to go, once.
    pub(super) fn takes_to(&mut self) -> Option<Id> {
        self.goes.take().map(Id::Event)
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
    width: f32,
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

/// An event as it is laid out, from its corner.
#[derive(Default)]
pub(super) struct Lines {
    words: Vec<(Point, Rc<Laid>)>,
    /// The box behind its data.
    data: Option<Rect>,
    /// Where the sign is that says whether its data shows.
    sign: Option<(Point, bool)>,
}

impl Painter<Id> for Rows<'_> {
    type Laid = Lines;

    fn lay(&self, backend: &mut dyn Backend, index: usize) -> (Rc<Lines>, f32) {
        let (theme, space) = (self.theme, self.theme.space);
        let (pad, gap) = (space.xs2, space.xs3);
        let inner = (self.width - 2.0 * (self.inset() + pad)).max(1.0);
        let mut lay = |text: &str, style, width: f32| {
            let mut job = Job::new(text, style);
            job.width = width.max(1.0);
            backend.lay(job)
        };
        let mut words = Vec::new();
        let mut top = gap;
        let Some(Arrival { number, event, .. }) = self.arrival(index) else {
            return (Rc::new(Lines::default()), 0.0);
        };
        let quiet = theme.small(theme.muted);
        let signal = match event {
            Ok(signal) => signal,
            Err(unreadable) => {
                let why = unreadable.to_string();
                let why = lay(&why, theme.small(theme.danger.ink), inner);
                top += why.height;
                words.push((Point::new(pad, gap), why));
                let lines = Lines {
                    words,
                    data: None,
                    sign: None,
                };
                return (Rc::new(lines), (top + gap).ceil());
            }
        };
        let when = self.when(signal).map(|it| lay(&it, quiet.clone(), inner));
        let strong = theme.code(theme.ink).weighing(theme.strong);
        let kind = lay(&signal.kind, strong, inner);
        let beside = when.as_ref().map_or(0.0, |it| it.width.ceil() + space.xs);
        let is_beside = kind.width + beside <= inner;
        let first = kind.height;
        words.push((Point::new(pad, top), kind));
        top += first;
        if let Some(when) = when {
            let down = if is_beside {
                ((first - when.height) / 2.0).round() - first
            } else {
                0.0
            };
            let left = if is_beside {
                pad + inner - when.width.ceil()
            } else {
                pad
            };
            let at = Point::new(left, top + down);
            if !is_beside {
                top += when.height;
            }
            words.push((at, when));
        }
        let members = members(self.flow(), signal);
        let names = theme.em(NAMES).min(inner * SHARE).round();
        let mut each = members.iter();
        // Where a name has no room beside what it names, each stands over it, so that none breaks within a word.
        let is_beside = each.all(|(it, _)| lay(it, quiet.clone(), inner).width <= names);
        for (name, said) in members {
            let (left, down) = if is_beside {
                (names + gap, 0.0)
            } else {
                (0.0, 1.0)
            };
            let name = lay(name, quiet.clone(), inner);
            let said = lay(&said, theme.small(theme.ink), inner - left);
            let down = down * name.height;
            let high = name.height.max(down + said.height);
            words.push((Point::new(pad, top), name));
            words.push((Point::new(pad + left, top + down), said));
            top += high;
        }
        let has_data = signal.data != Data::None;
        let label = lay(if has_data { "Data" } else { "No data" }, quiet, inner);
        let opened = self.opened(*number).filter(|_| has_data);
        let sign = has_data.then_some((Point::new(pad, top), opened.is_some()));
        let left = if has_data { label.height + gap } else { 0.0 };
        let high = label.height;
        words.push((Point::new(pad + left, top), label));
        top += high;
        let mut data = None;
        if let Some(text) = opened {
            let code = lay(text, theme.code(theme.ink), inner - 2.0 * pad);
            let around = Rect::sized(Point::new(pad, top + gap), inner, code.height + 2.0 * pad);
            words.push((around.corner().moved(pad, pad), code));
            data = Some(around);
            top = around.bottom;
        }
        (Rc::new(Lines { words, data, sign }), (top + gap).ceil())
    }

    fn paint(&self, ui: &mut Ui<'_, Id>, index: usize, place: Rect, lines: &Lines) {
        let theme = self.theme;
        let id = self.id(index);
        if lines.sign.is_some() && ui.pointer_on(&id).is_some() {
            ui.backend.fill(place, theme.radius.s, theme.bg.hover);
        }
        if index > 0 {
            let rule = Rect {
                bottom: place.top + theme.width.thin,
                ..place
            };
            ui.backend.fill(rule, 0.0, theme.rule);
        }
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
        if ui.is_marked(&id) {
            ring(ui, theme, place);
        }
    }

    fn opened(&self) -> usize {
        self.log.open.len()
    }

    fn around(&self, index: usize) -> (f32, f32) {
        // Room for the ring of the first and the last, which nothing else is beside.
        let reach = self.theme.focus_reach / self.theme.scale();
        let is_last = index + 1 == self.count();
        (
            if index == 0 { reach } else { 0.0 },
            if is_last { reach } else { 0.0 },
        )
    }

    fn inset(&self) -> f32 {
        self.theme.space.xs2 + self.theme.focus_reach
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

    fn event_rows<'a>(&'a self, log: &'a EventLog, width: f32) -> Option<Rows<'a>> {
        let state = self.feed.state();
        Some(Rows {
            view: state.signals()?,
            log,
            theme: &self.theme,
            zone: state.zone(),
            width,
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
        let rows = self.event_rows(&self.events, 0.0);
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
        let width = width_inside(view.width());
        let look = look(&self.theme, width);
        if let Some(rows) = self.event_rows(&log, width) {
            if rows.count() == 0 {
                let id = Id::Region(Region::NoEvents);
                let words = ui.words(NONE, self.theme.small(self.theme.muted));
                let at = Point::new(left, view.top + self.theme.space.xs);
                ui.place(&id, Rect::sized(at, words.width.ceil(), words.height));
                ui.backend.text(at, &words, None);
            } else {
                list.show(ui, view, &look, &rows, &rows);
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
            Act::Go(number) => log.goes = Some(number),
            Act::Show(number) => {
                if log.open.remove(&number).is_none() {
                    log.open.extend(text(number).map(|text| (number, text)));
                }
                log.turned += 1;
            }
        }
    }
}
