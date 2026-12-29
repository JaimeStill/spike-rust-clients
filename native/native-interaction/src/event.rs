//! What an event means: the part of [`Interaction`] that asks all of its others, on the page as it is as the event comes.

use super::outcome::Outcome;
use super::places::{Layers, Part};
use super::pointer::Reach;
use super::scroll::turn_of;
use super::select::{LIST, Released};
use super::typed::{At, begins_line};
use super::{Acting, Interaction};
use crate::Used;
use native_interface::aria::{Action, NodeId};
use native_interface::{Control, Entry, Key, Kind, Modifiers, Press, Stop};
use native_surface::{Event, Point};
use std::hash::Hash;

/// What came of the events so far.
pub(crate) enum Came<C> {
    /// The program is asked for this.
    Command(C),
    /// The focus went elsewhere.
    Focus,
}

impl<I: Clone + PartialEq + Hash> Interaction<I> {
    /// Goes through these events from the next one on, until the program is asked for something, the focus goes elsewhere,
    /// or one has to wait for the next frame.
    pub(crate) fn go_through<C: Clone>(
        &mut self,
        events: &[Event],
        acting: &mut Acting,
        page: &Used<'_, I, C>,
    ) -> Option<Came<C>> {
        self.end_event(acting);
        while let Some(event) = events.get(acting.next) {
            if self.typed.waits(event) && !self.is_for_nothing(event, page) {
                break;
            }
            if matches!(event, Event::Tab { .. })
                && let Some(command) = self.select.choose_active(&self.focus, page)
            {
                // It chooses what is active in an open list, and goes on from there on the page that comes of it.
                return Some(Came::Command(command));
            }
            acting.next += 1;
            let at = self.at(event, page);
            if !self.typed.take(event, self.input.time, at) {
                continue;
            }
            // What a letter types goes by the letter, and what it does by the arrow that it may stand for.
            let arrow = self.steered(event, page);
            let meant = arrow.as_ref().unwrap_or(event);
            self.hush_by(meant);
            acting.before = Some(self.focus.hear(meant));
            if self.moves_on(meant, page) {
                acting.goes();
                // It comes into view also where that is where it is already, as End does on the last row that is scrolled away.
                self.focus.bring();
            }
            match self.take(meant, page) {
                Outcome::Nothing => {}
                Outcome::Reveal => self.focus.bring(),
                Outcome::Command(command) => {
                    self.typed.spend(event);
                    return Some(Came::Command(command));
                }
                Outcome::Focus(id, by_keyboard) => {
                    acting.goes();
                    self.focus.go(id, by_keyboard);
                    return Some(Came::Focus);
                }
                Outcome::Open(id) => {
                    acting.goes();
                    self.focus.go(id, true);
                    self.select.open_here(&self.focus, page);
                    return Some(Came::Focus);
                }
            }
        }
        // A slider that is dragged tells of the last of all it went over.
        self.slide.due(page).map(Came::Command)
    }

    /// Notes that all that came of the event before is over. What is typed after one that moved the focus is for the control
    /// that has it now.
    fn end_event(&mut self, acting: &mut Acting) {
        let before = acting.before.take();
        if before.is_some_and(|it| self.focus.end_event(&it)) {
            self.typed.turn();
        }
    }

    /// Hides the hint that an event is about. One press of Escape hides it and does what it does without one, as in a
    /// browser.
    fn hush_by(&mut self, event: &Event) {
        let Event::Key(press) = event else {
            return;
        };
        if *press == Press::from(Key::Escape)
            && let Some(id) = self.hints.take_shown(self.frame)
        {
            self.hush_at(id);
        }
        if is_press(press)
            && let Some(id) = self.focus.id().cloned()
        {
            self.hush_at(id);
        }
    }

    /// Hides the hint of a control, as when it is pressed.
    fn hush_at(&mut self, id: I) {
        let place = self.drawn().shown(&id).unwrap_or_default();
        self.hints.hush(id, place);
    }

    /// Whether there is room on the screen for a control. What is only scrolled out of view has some.
    fn has_room<C: Clone>(&self, page: &Used<'_, I, C>, id: &I) -> bool {
        let (_, lists) = page.reach(id);
        if lists.is_empty() {
            !self.drawn().is_hidden(id)
        } else {
            !self.last.rooms.is_cramped(&lists)
        }
    }

    /// The arrow that an event [stands for](native_interface::Page::steered) on the control that has the focus, where it is a
    /// letter that does.
    fn steered<C: Clone>(&self, event: &Event, page: &Used<'_, I, C>) -> Option<Event> {
        let Event::Key(press) = event else {
            return None;
        };
        let meant = page.steered(self.focus.id()?, *press);
        (meant != *press).then_some(Event::Key(meant))
    }

    /// Whether an event presses something that the focus came to unseen. By the next frame that would be seen, and the event was
    /// made before. What follows letters is for the field that they went into.
    fn is_for_nothing<C: Clone>(&self, event: &Event, page: &Used<'_, I, C>) -> bool {
        let (Event::Key(press), Some(id)) = (event, self.focus.id()) else {
            return false;
        };
        !self.typed.has_letters() && self.is_unseen(page, id, press)
    }

    /// Whether an event is a key that takes the focus from the control that has it to another, as an arrow does in a tree. The
    /// program is asked for that by a command, as for what a press does.
    fn moves_on<C: Clone>(&self, event: &Event, page: &Used<'_, I, C>) -> bool {
        let Event::Key(press) = event else {
            return false;
        };
        let control = self.focus.id().and_then(|id| page.find(id));
        control.is_some_and(|it| it.kind.moves_on(press.key))
    }

    /// Whether a press would do something to a control that the person can't have meant, since they couldn't see that it has the
    /// focus. It holds until a frame has drawn the control, for a key held down as well. There are three cases:
    ///
    /// - The focus fell there, or the program sent it there, and no frame has shown that yet: the press was for the control
    ///   before. Not where a person took it there in this very frame, as by the Tab before the press, which they meant to go
    ///   together.
    /// - The control isn't [the one that was shown](Self::is_as_shown), however the focus came there.
    /// - Nothing of the control shows where it scrolls. A browser does it all the same. Of one that [can't be taken
    ///   back](Control::is_final) less than all shows, or than [there is room for](Layers::shows_whole). Of the rest, not where a
    ///   person has just gone there; not in a field, which what is typed brings; and not for a control that has no room to show at all.
    ///
    /// What only moves the focus on is let through, and so is what is typed in a field: neither presses anything.
    fn is_unseen<C: Clone>(&self, page: &Used<'_, I, C>, id: &I, press: &Press) -> bool {
        let Some(control) = page.find(id) else {
            return false;
        };
        let first = Press {
            repeated: false,
            ..*press
        };
        let is_moving = control.kind.moves_on(press.key);
        // One whose list is open was shown as it opened, or the focus had just come to it.
        let is_opened = control.kind.opened_by(&first) && !self.select.is_open(&self.focus);
        let does =
            !is_moving && control.refused.is_none() && (is_opened || control.kind.acts_on(press));
        let lists = page.reach(id).1;
        let shows = || match control.is_final {
            true => self.drawn().shows_whole(id, self.last.rooms.lowest(&lists)),
            false => self.drawn().shows(id),
        };
        let is_away = !control.kind.takes_text()
            && (control.is_final || !self.focus.has_just_come())
            && !lists.is_empty()
            && self.has_room(page, id)
            && !shows();
        does && (!self.focus.is_known() || !self.is_as_shown(page, id) || is_away)
    }

    /// Where Tab goes from a control: to the next for which there is room.
    fn next<C: Clone>(&self, page: &Used<'_, I, C>, from: &I, back: bool) -> Option<I> {
        let mut next = page.next(from, back)?;
        for _ in 0..page.stops() {
            if self.has_room(page, &next) {
                return Some(next);
            }
            next = page.next(&next, back)?;
        }
        None
    }

    /// What the pointer reaches of what was drawn last.
    pub(crate) fn reach<C: Clone>(&self, page: &Used<'_, I, C>) -> Option<Reach<I>> {
        self.reach_at(self.pointer.at()?, page)
    }

    fn reach_at<C: Clone>(&self, at: Point, page: &Used<'_, I, C>) -> Option<Reach<I>> {
        let drawn = self.drawn();
        if drawn.is_list(at) {
            return Some(Reach {
                lists: vec![LIST],
                ..Reach::default()
            });
        }
        let hit = drawn.hit(at)?;
        if page.covers(&hit.id) {
            return Some(Reach::default());
        }
        let (mut around, lists) = page.reach(&hit.id);
        if !around.contains(&hit.id) {
            around.push(hit.id.clone());
        }
        Some(Reach { around, lists })
    }

    /// What an event finds that has the focus.
    fn at<C: Clone>(&self, event: &Event, page: &Used<'_, I, C>) -> At {
        let control = self.focus.id().and_then(|id| page.find(id));
        control.map_or_else(At::default, |control| At {
            is_field: control.kind.takes_text(),
            is_text: matches!(control.kind, Kind::Lines) && begins_line(event),
        })
    }

    /// What an event means, on this page.
    fn take<C: Clone>(&mut self, event: &Event, page: &Used<'_, I, C>) -> Outcome<I, C> {
        let now = self.input.time;
        let found = match *event {
            Event::Key(press) if self.slide.held().is_some() && press.key == Key::Escape => {
                // It ends the drag alone, as it does where something is dragged from one place to another.
                let command = self.slide.give_up(page);
                self.pointer.let_go(None);
                command.map(Outcome::Command)
            }
            Event::Key(press) => {
                let id = self.focus.id().cloned();
                if self.slide.held().is_some() && self.slide.held() == id.as_ref() {
                    // It is where their hand has it.
                    return Outcome::Nothing;
                }
                if let Some(id) = id.as_ref().filter(|id| self.is_unseen(page, id, &press)) {
                    // As if the focus came there now: it comes into view, and the next press is for what the person sees.
                    return Outcome::Focus(id.clone(), true);
                }
                let is_held = |id: &I| {
                    let does = || page.find(id).is_some_and(|it| it.kind.acts_on(&press));
                    self.standing.holds(id, page) && does()
                        || is_press(&press) && self.alternates.refuses(id, now)
                };
                if id.as_ref().is_some_and(is_held) {
                    return Outcome::Nothing;
                }
                if let Some(own) = self.select.press(&self.focus, &press, now, page) {
                    return own;
                }
                let command = id.as_ref().and_then(|id| self.press_key(id, &press, page));
                // Where what it was meant for has just gone, it was no word to scroll by, whichever key it is.
                if command.is_none() && !self.focus.is_unshown() {
                    let turn = id.and_then(|id| turn_of(page, &id, &press));
                    if let Some((list, turn)) = turn {
                        self.scroll.turn(list, turn);
                    }
                }
                command.map(Outcome::Command)
            }
            Event::Tab { back } => {
                let id = self.focus.id();
                // Not on what Tab passes by, as a heading: from there it goes on.
                let is_stop = |id: &I| page.find(id).is_some_and(|it| it.stop == Stop::Tab);
                let is_first = |id: &&I| {
                    !back && self.focus.is_put() && is_stop(id) && self.has_room(page, id)
                };
                let next = match id.filter(is_first) {
                    Some(first) => Some(first.clone()),
                    None => id.and_then(|id| self.next(page, id, back)),
                };
                next.map(|id| Outcome::Focus(id, true))
            }
            Event::Travel { back, .. } => {
                self.select.close();
                let command = if back { &page.back } else { &page.forward };
                command.clone().map(Outcome::Command)
            }
            Event::Moved(at) => {
                if self.pointer.go(at) {
                    self.select.point_at(&self.focus, at);
                    self.drag(at);
                }
                None
            }
            Event::Left => {
                self.pointer.leave();
                None
            }
            Event::Lost => {
                self.pointer.lose();
                self.slide.lose();
                self.select.close();
                None
            }
            Event::Down { at, touch, shift } => self.press(at, (touch, shift), page),
            Event::Up(at) => {
                let drawn = Layers::new(&self.last.places, self.select.places(&self.focus));
                let hit = drawn.hit(at).map(|it| (&it.id, it.part));
                let is_on_focus = hit.is_some_and(|(id, _)| self.focus.id() == Some(id));
                let is_tap = is_on_focus && self.pointer.is_tap(at);
                let pressed = self.pointer.up(at, hit, page);
                self.focus.let_go(is_tap);
                if self.slide.held().is_some() {
                    self.drag(at);
                    let command = self.slide.end(page);
                    return command.map_or(Outcome::Nothing, Outcome::Command);
                }
                let on = pressed.as_ref().and_then(|(id, _)| page.find(id));
                if let (Some((id, part)), Some(control)) = (&pressed, &on)
                    && control.kind.opens().is_some()
                {
                    let Released::Chose(command) =
                        self.select.release_on(&self.focus, (id, *part), control)
                    else {
                        return Outcome::Nothing;
                    };
                    self.pointer.choose();
                    return command.map_or(Outcome::Nothing, Outcome::Command);
                }
                pressed
                    .and_then(|(id, part)| match part {
                        Part::List => None,
                        Part::Whole => {
                            let command = page.clicked(&id)?;
                            self.note_use(&id, page);
                            Some(command)
                        }
                        Part::Key(key) => page.pressed(&id, &Press::from(key)),
                        Part::Option(index) => {
                            let control = page.find(&id)?;
                            let picked = control.kind.pick(index);
                            picked.filter(|_| control.refused.is_none()).cloned()
                        }
                    })
                    .map(Outcome::Command)
            }
            Event::Asked(action, node) => self.ask(action, node, page),
            Event::AskedValue(node, value) => self.ask_value(node, value, page),
            Event::Files(ref files) => {
                let on = files.at().map(|at| self.reach_at(at, page));
                let on = on.map(|on| on.unwrap_or_default().around);
                let take = page.files;
                take.and_then(|take| take(files, on.as_deref()))
                    .map(Outcome::Command)
            }
            // The field takes them when it's shown, and a list that can show what is in it larger.
            Event::Text(_) if self.at(event, page).is_field => {
                self.focus.write_in();
                None
            }
            Event::Text(_) | Event::Own(_) | Event::Zoom { .. } => None,
        };
        found.unwrap_or(Outcome::Nothing)
    }

    /// Decides all that a press is for: what is drawn on top there, and of what that is in, the control that
    /// follows a drag and the lists that scroll. What is drawn beneath and isn't around it gets nothing.
    fn press<C: Clone>(
        &mut self,
        at: Point,
        (is_finger, shift): (bool, bool),
        page: &Used<'_, I, C>,
    ) -> Option<Outcome<I, C>> {
        let on = self.drawn().hit(at).map(|hit| hit.id.clone());
        let time = self.input.time;
        self.standing.press(at, on.clone(), time);
        let down = self.pointer.down(at, on, (is_finger, shift), time);
        // Whatever the one before did is over.
        self.slide.lose();
        let (around, lists) = self.reach(page).map(|it| (it.around, it.lists)).unzip();
        self.scroll.aim(lists, Some(at), &self.last.rooms);
        // The list beneath scrolls by the finger all the same.
        let down = down?;
        let is_there = |id: &I| !page.covers(id) && self.is_as_shown(page, id);
        let hit = self.drawn().hit(at).filter(|hit| is_there(&hit.id));
        let hit = hit.map(|hit| (hit.id.clone(), hit.part));
        let own = hit.as_ref().map(|(id, part)| (id, *part));
        if self.select.press_on(&self.focus, own) {
            let (id, part) = hit?;
            // On the select itself, it has closed the list, and doesn't open it again.
            if matches!(part, Part::Option(_)) {
                self.pointer.press_part(&down, (id.clone(), part), page);
            }
            return Some(Outcome::Focus(id, false));
        }
        let (id, part) = hit?;
        if self.standing.holds(&id, page) || self.alternates.refuses(&id, time) {
            return None;
        }
        self.hush_at(id.clone());
        let control = page.find(&id);
        let takes_focus = control.as_ref().is_some_and(Control::takes_focus);
        let around = (&self.last.places, &*around.unwrap_or_default());
        let is_meant = self
            .pointer
            .press(&down, (id.clone(), part), (control, page), around);
        if is_meant {
            let track = self.last.track(&id);
            self.slide.begin((&id, at), track, page);
        }
        takes_focus.then(|| Outcome::Focus(id, false))
    }

    /// Takes in where a slider is dragged to.
    fn drag(&mut self, at: Point) {
        let track = self.slide.held().and_then(|id| self.last.track(id));
        self.slide.go(at, track);
    }

    fn note_use<C: Clone>(&mut self, id: &I, page: &Used<'_, I, C>) {
        if let Some(control) = page.find(id) {
            self.standing.used(id, control);
        }
    }

    /// What a key sends where this control has the focus. One that moves a slider is noted, and one that is held stops where that
    /// is another by now.
    fn press_key<C: Clone>(&mut self, id: &I, press: &Press, page: &Used<'_, I, C>) -> Option<C> {
        let slides = |it: Control<C>| matches!(it.kind, Kind::Slider(_)) && it.kind.acts_on(press);
        let is_slide = page.find(id).is_some_and(slides);
        if is_slide && !self.slide.hears(id, press.repeated, page) {
            return None;
        }
        let command = page.pressed(id, press)?;
        self.note_use(id, page);
        if is_slide {
            self.slide.note(id);
        }
        Some(command)
    }

    /// Whether a control is the one that stood there as the page was last shown and told, and not another of its name, in a
    /// region that is of a new generation since, or with another meaning. Nobody has seen or heard of that one yet. It holds of a
    /// control that the last page lacked as well: nothing of that has changed.
    fn is_as_shown<C: Clone>(&self, page: &Used<'_, I, C>, id: &I) -> bool {
        let shown = self.controls.iter().find(|it| it.id == *id);
        let meaning = shown.and_then(|it| it.control.meaning);
        page.is_as_on(id, &self.generations, meaning)
    }

    /// Whether a node is of a control that the tool wasn't told of, though the page has it now: one that went and came back,
    /// or another of its name. What a tool asks of it was meant for the one before. Of a list's row only its region's
    /// generation says so, since the list alone knows which rows it has told of.
    fn is_untold<C: Clone>(&self, node: NodeId, page: &Used<'_, I, C>) -> bool {
        let Some(id) = page.named(node) else {
            return false;
        };
        let is_row = |entry: Entry<'_, I, C>| matches!(entry, Entry::List(_, many) if many.index(&id).is_some());
        !self.is_as_shown(page, &id)
            || !self.telling.knows(node) && !page.entries().any(|(entry, _)| is_row(entry))
    }

    /// What an accessibility tool asks for by this, of a node of this page.
    fn ask<C: Clone>(
        &mut self,
        action: Action,
        node: NodeId,
        page: &Used<'_, I, C>,
    ) -> Option<Outcome<I, C>> {
        if self.is_untold(node, page) {
            return None;
        }
        if let Some(own) = self.select.ask(&self.focus, action, node, page) {
            return Some(own);
        }
        let key = match action {
            Action::Expand | Action::Increment => Some(Key::Right),
            Action::Collapse | Action::Decrement => Some(Key::Left),
            _ => None,
        };
        if action == Action::Click
            && let Some(command) = page.picked(node)
        {
            return Some(Outcome::Command(command));
        }
        let id = page.named(node);
        if id.as_ref().is_some_and(|id| page.covers(id)) {
            return None;
        }
        match (action, id) {
            (Action::Focus, Some(id)) => Some(Outcome::Focus(id, true)),
            (Action::Click, Some(id)) => page.clicked(&id).map(Outcome::Command),
            (_, Some(id)) if key.is_some() => {
                if self.slide.held() == Some(&id) {
                    return None;
                }
                let command = self.press_key(&id, &Press::from(key?), page);
                command.map(Outcome::Command)
            }
            _ => {
                self.telling.ask(action, node);
                None
            }
        }
    }

    /// What an accessibility tool asks for that names a value of a node of this page.
    fn ask_value<C: Clone>(
        &mut self,
        node: NodeId,
        value: f64,
        page: &Used<'_, I, C>,
    ) -> Option<Outcome<I, C>> {
        if self.is_untold(node, page) {
            return None;
        }
        let id = page.named(node).filter(|id| !page.covers(id))?;
        if self.slide.held() == Some(&id) || !value.is_finite() {
            return None;
        }
        let command = page.slid(&id, value)?;
        self.slide.note(&id);
        Some(Outcome::Command(command))
    }
}

/// Whether a key presses the control that has the focus.
fn is_press(press: &Press) -> bool {
    press.modifiers == Modifiers::NONE && matches!(press.key, Key::Enter | Key::Space)
}
