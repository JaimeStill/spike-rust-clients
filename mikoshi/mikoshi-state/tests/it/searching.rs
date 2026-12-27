//! Searching, in every order of what a person does and what answers: which answer shows, what waits, and what is typed.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use mikoshi_domain::error::Error;
use mikoshi_domain::events::Heard as Told;
use mikoshi_domain::occurrence::SourceKind;
use mikoshi_domain::search::{Match, Matches, Query, Search, Semantic};
use mikoshi_state::command::{Command, Field};
use mikoshi_state::focus::{Focus, InHeader};
use mikoshi_state::kit::controls::Kind;
use mikoshi_state::kit::load::Load;
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer, Found, Heard, Request, Wait};
use mikoshi_state::state::State;
use mikoshi_state::view::View;

use crate::support::chat::{hear, the_events};
use crate::support::states::{at, of_item};
use crate::support::{PLAIN, PSYOPS, World, conditions, context, item, silence, terms};

/// What a person does, or what comes of it.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Step {
    /// Types this in the search's field.
    Type(&'static str),
    /// Asks for what is typed.
    Enter,
    /// Applies a filter to what is asked, or takes it away.
    Filter,
    /// Opens an item.
    Item,
    Back,
    Forward,
    /// The service answers what is asked now.
    Answer,
    /// Or fails to.
    Fail,
    /// It answers what was asked first of all that it never answered, whether anyone waits for that still.
    Late,
}

const STEPS: [Step; 10] = [
    Step::Type("one"),
    Step::Type("two"),
    Step::Enter,
    Step::Filter,
    Step::Item,
    Step::Back,
    Step::Forward,
    Step::Answer,
    Step::Fail,
    Step::Late,
];

/// A question: the words, and whether the filter is on.
type Asked = (&'static str, bool);

/// How its answer stands.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Stands {
    Reading,
    Ready,
    Failed,
}

/// A place as it has to be.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Place {
    /// What is asked there, or `None` of an item.
    asked: Option<(Asked, Stands)>,
    /// Which question what shows is the answer to.
    shows: Option<Asked>,
    /// What the field holds.
    typed: &'static str,
    /// Whether it is an item that was opened by a match.
    is_by_match: bool,
}

impl Place {
    /// The place of a question that was just asked, over what showed before it.
    fn of(asked: Asked, shows: Option<Asked>, typed: &'static str) -> Self {
        Self {
            asked: Some((asked, Stands::Reading)),
            shows,
            typed,
            is_by_match: false,
        }
    }

    /// The place as a person comes back to it: what wasn't answered is asked again.
    fn again(mut self) -> Self {
        if let Some((_, stands)) = &mut self.asked
            && *stands != Stands::Ready
        {
            *stands = Stands::Reading;
        }
        self
    }
}

#[derive(Clone)]
struct Life {
    state: State,
    /// Every search that was sent and not answered, the first first.
    sent: Vec<Wait>,
    back: Vec<Place>,
    here: Place,
    forward: Vec<Place>,
    done: Vec<Step>,
}

fn asked(search: &Search) -> Asked {
    let words = ["one", "two"].into_iter();
    let mut words = words.filter(|it| *it == search.query.as_str());
    (
        words.next().unwrap(),
        !search.conditions.as_slice().is_empty(),
    )
}

/// An answer that says which question it is of.
fn answer(search: &Search) -> Answer {
    let found = Match {
        item: item(PLAIN),
        name: None,
        text_sha256: mikoshi_fixture::answers::DIGEST.parse().unwrap(),
        snippet: format!("{:?}", asked(search)),
        source: SourceKind::Output,
    };
    Answer::Search(Ok(Found {
        query: search.query.clone(),
        matches: Matches {
            found: vec![found],
            total: 1,
            unreadable: Vec::new(),
        },
        semantic: Semantic::Ran,
    }))
}

fn search_of(wait: &Wait) -> Option<&Search> {
    match &wait.request {
        Request::Search(search) => Some(search),
        _ => None,
    }
}

impl Life {
    fn new() -> Self {
        let state = World::new().open(&format!("{}/search", at(PSYOPS)));
        let here = Place {
            asked: None,
            shows: None,
            typed: "",
            is_by_match: false,
        };
        Self {
            state,
            sent: Vec::new(),
            back: Vec::new(),
            here,
            forward: Vec::new(),
            done: Vec::new(),
        }
    }

    /// The search that waits now.
    fn waits(&self) -> Option<Wait> {
        let mut waits = self.state.waits_for().into_iter();
        waits.find(|it| search_of(it).is_some())
    }

    fn press_enter(&self) -> Option<Command> {
        let field = self.state.control(&Focus::Header(InHeader::Search));
        match field.unwrap().kind {
            Kind::Field { submit } => submit.ok(),
            kind => panic!("{kind:?}"),
        }
    }

    /// The question that this step asks, if it can be asked now.
    fn asks(&self, step: Step) -> Option<Asked> {
        let now = self.here.asked.map(|(it, _)| it);
        let is_on = now.is_some_and(|(_, is_on)| is_on);
        match step {
            Step::Enter if !self.here.typed.is_empty() => Some((self.here.typed, is_on)),
            Step::Filter => now.map(|(words, _)| (words, !is_on)),
            _ => None,
        }
    }

    /// Does it, and says whether it could be done.
    fn does(&mut self, step: Step) -> bool {
        self.done.push(step);
        let can = match step {
            Step::Type(text) => {
                self.here.typed = text;
                let typed = Command::Write(Field::Search, text.to_owned());
                self.state.run(typed).is_ok()
            }
            Step::Enter | Step::Filter => {
                let Some(asked) = self.asks(step) else {
                    assert!(step == Step::Filter || self.press_enter().is_none());
                    return false;
                };
                let command = if step == Step::Enter {
                    self.press_enter().unwrap()
                } else {
                    let on = conditions(&[("route[eq]", "audio")]);
                    let terms = terms(asked.0, if asked.1 { on } else { Default::default() });
                    let context = context(PSYOPS);
                    Command::Open(Location::Search { context, terms })
                };
                // What is typed and not asked stays where other filters are applied.
                let next = Place::of(asked, self.here.shows, self.here.typed);
                if self.here.asked.map(|(it, _)| it) == Some(asked) {
                    self.here = next;
                } else {
                    self.goes_on(next, (step == Step::Enter).then_some(asked.0));
                }
                self.state.run(command).is_ok()
            }
            Step::Item => {
                if self.here.asked.is_none() && !self.back.is_empty() {
                    return false;
                }
                let place = Place {
                    asked: None,
                    shows: None,
                    typed: "",
                    is_by_match: self.here.shows.is_some(),
                };
                self.goes_on(place, None);
                let to = if place.is_by_match {
                    let text = mikoshi_fixture::answers::DIGEST.parse().unwrap();
                    Command::OpenMatch(text, item(PLAIN))
                } else {
                    Command::Open(Location::read(&of_item(PLAIN)))
                };
                self.state.run(to).is_ok()
            }
            Step::Back | Step::Forward => {
                let (from, to, command) = match step {
                    Step::Back => (&mut self.back, &mut self.forward, Command::Back),
                    _ => (&mut self.forward, &mut self.back, Command::Forward),
                };
                let Some(next) = from.pop() else {
                    return false;
                };
                to.push(std::mem::replace(&mut self.here, next.again()));
                self.state.run(command).is_ok()
            }
            Step::Answer | Step::Fail => {
                let Some(wait) = self.waits() else {
                    return false;
                };
                let search = search_of(&wait).unwrap();
                let (own, stands) = self.here.asked.as_mut().unwrap();
                if step == Step::Answer {
                    (*stands, self.here.shows) = (Stands::Ready, Some(*own));
                    self.state.answer(&wait, answer(search));
                } else {
                    (*stands, self.here.shows) = (Stands::Failed, None);
                    self.state.answer(&wait, wait.request.failed(silence()));
                }
                self.sent.retain(|it| *it != wait);
                true
            }
            Step::Late => {
                let is_late = |it: &Wait| Some(it) != self.waits().as_ref();
                let Some(at) = self.sent.iter().position(is_late) else {
                    return false;
                };
                let late = self.sent.remove(at);
                self.state.answer(&late, answer(search_of(&late).unwrap()));
                true
            }
        };
        assert!(can, "{:?}", self.done);
        self.sent
            .extend(self.waits().filter(|it| !self.sent.contains(it)));
        self.check();
        true
    }

    /// Goes to another place. What was typed stays with the one that is left, unless it is what is `asked` now.
    fn goes_on(&mut self, next: Place, asked: Option<&str>) {
        let mut left = std::mem::replace(&mut self.here, next);
        if asked == Some(left.typed) {
            left.typed = left.asked.map_or("", |((words, _), _)| words);
        }
        self.back.push(left);
        self.forward.clear();
    }

    fn check(&self) {
        let done = &self.done;
        assert_eq!(self.state.query(), self.here.typed, "{done:?}");
        let waits = self.waits();
        let waits = waits.as_ref().and_then(search_of).map(asked);
        let reads = self.here.asked.filter(|(_, it)| *it == Stands::Reading);
        assert_eq!(waits, reads.map(|(it, _)| it), "{done:?}");
        let View::Search(view) = self.state.view() else {
            assert_eq!(self.here.asked, None, "{done:?}");
            // What brought a person here is what the place behind shows.
            let found = self.state.found_by();
            let says = found.map(|(_, it)| it.snippet.clone());
            let shown = self.back.last().and_then(|it| it.shows);
            let shown = shown.filter(|_| self.here.is_by_match);
            assert_eq!(says, shown.map(|it| format!("{it:?}")), "{done:?}");
            return;
        };
        let found = view.found();
        let says = found.map(|it| it.matches.found[0].snippet.clone());
        assert_eq!(
            says,
            self.here.shows.map(|it| format!("{it:?}")),
            "{done:?}"
        );
        // What shows says which words it is of, whatever is asked now.
        let words = self.here.shows.map(|(words, _)| Query::new(words).unwrap());
        assert_eq!(found.map(|it| &it.query), words.as_ref(), "{done:?}");
        let stands = view.asked().map(|it| match it.found {
            Load::Reading(_) | Load::Retrying(..) => Stands::Reading,
            Load::Ready(_) => Stands::Ready,
            Load::Failed(..) => Stands::Failed,
        });
        assert_eq!(stands, self.here.asked.map(|(_, it)| it), "{done:?}");
    }
}

fn walk(life: &Life, depth: usize) -> usize {
    if depth == 0 {
        return 1;
    }
    let mut count = 0;
    for step in STEPS {
        let mut next = life.clone();
        if next.does(step) {
            count += walk(&next, depth - 1);
        }
    }
    count
}

#[test]
fn no_answer_stands_for_another_question_and_nothing_typed_is_lost_in_any_order() {
    let asked = [Step::Type("one"), Step::Enter];
    let beginnings: [&[Step]; 3] = [
        &[],
        // The second is asked while the first is on its way.
        &[Step::Type("two"), Step::Enter],
        // The first was answered, and an item opened from it.
        &[Step::Answer, Step::Item],
    ];
    for beginning in beginnings {
        let mut life = Life::new();
        for step in asked.iter().chain(beginning) {
            assert!(life.does(*step), "{step:?}");
        }
        assert!(walk(&life, 5) > 1000);
    }
}

/// Once the connection is back, a search that failed meanwhile is asked again, and so is one that fails after that but was
/// asked before. One that was answered costs the service nothing more.
#[test]
fn a_search_that_failed_in_an_outage_is_asked_again_and_one_that_was_answered_is_not() {
    let lost = || Heard::Events(Told::Lost(silence()));
    let back = || Heard::Events(Told::Connected { missed: false });
    for (how, again) in [(Step::Answer, false), (Step::Fail, true)] {
        for is_late in [false, true] {
            let mut life = Life::new();
            let events = the_events(&life.state);
            assert!(life.does(Step::Type("one")) && life.does(Step::Enter));
            hear(&mut life.state, &events, [lost()]);
            if is_late {
                hear(&mut life.state, &events, [back()]);
            }
            let wait = life.waits().unwrap();
            let answered = match how {
                Step::Answer => answer(search_of(&wait).unwrap()),
                _ => wait.request.failed(silence()),
            };
            life.state.answer(&wait, answered);
            if !is_late {
                assert_eq!(life.waits(), None);
                hear(&mut life.state, &events, [back()]);
            }
            assert_eq!(life.waits().is_some(), again, "{how:?} {is_late}");
            // It is asked again once, and not for as long as it fails.
            if let Some(wait) = life.waits() {
                life.state.answer(&wait, wait.request.failed(silence()));
                assert_eq!(life.waits(), None);
            }
        }
    }
}

/// What the service refused, or doesn't have, it would refuse again: only a person asks for it once more.
#[test]
fn a_search_that_was_refused_is_asked_again_by_a_person_and_not_by_a_connection_that_returns() {
    let refused = || Error::Conditions {
        refused: vec![0],
        detail: "it is no kind".to_owned(),
    };
    for error in [refused, crate::support::gone] {
        let mut life = Life::new();
        let events = the_events(&life.state);
        assert!(life.does(Step::Type("one")) && life.does(Step::Enter));
        let wait = life.waits().unwrap();
        life.state.answer(&wait, wait.request.failed(error()));
        let lost = Heard::Events(Told::Lost(silence()));
        let back = Heard::Events(Told::Connected { missed: true });
        hear(&mut life.state, &events, [lost, back]);
        assert_eq!(life.waits(), None, "{:?}", error());
        assert_eq!(life.state.run(Command::Reload), Ok(()));
        assert!(life.waits().is_some(), "{:?}", error());
    }
}
