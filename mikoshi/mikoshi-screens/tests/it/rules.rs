//! Tool rules as a person reads, adds and removes them, by the keyboard and the pointer, and as a tool is told of them, on
//! rules that are kept as the service keeps them.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::organize::{PSYOPS, SHARE, TOUR, context, failed, id, numbered, page};
use crate::support::{
    self, extent, go_to, in_view, open_at, press, rest, says, start, state, tab_to,
};
use mikoshi_domain::contexts::Path;
use mikoshi_domain::id::{ContextId, RuleId};
use mikoshi_domain::rules::{Effect, Rule, RuleSet};
use mikoshi_fixture::contexts::{Context as Kept, Contexts};
use mikoshi_screens::screen::{Id, Region};
use mikoshi_state::command::{Change, Command, Refusal, RuleEdit, Task};
use mikoshi_state::focus::{InDialog, InView};
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer, Covered, Outcome, Request, Trouble};
use mikoshi_state::rules::Ruled;
use mikoshi_state::settings::TextSize;
use mikoshi_state::state::Start;
use mikoshi_state::tree::TreeId;
use native_contract::{Driver, Mark, Painted};
use native_frame::App;
use native_interface::aria::Action;
use native_interface::{Key, node_id};
use native_surface::{Point, Wheel};

type Shown = support::Shown<Service>;

const LONG: usize = 6;
const LONG_NAME: &str =
    "Lagervereinbarungen-und-Zusatzvereinbarungen-für-Gefahrgut-im-Nordhafen-am-Kai";

/// The state over rules that are kept, answered at once.
struct Service {
    rules: Vec<Rule>,
    /// Whether an answer to a change comes.
    is_silent: bool,
    /// Why the next rule isn't added.
    refuses: Option<(u16, String)>,
    /// What a read of the rules is refused with, by its status.
    unread: Option<u16>,
}

fn contexts() -> Contexts {
    let own = |number: usize, parent: &str, name: &str| Kept::new(&numbered(number), parent, name);
    let root = ContextId::ROOT.to_string();
    let contexts = [
        own(SHARE, &root, "share"),
        own(PSYOPS, &numbered(SHARE), "psyops"),
        own(LONG, &numbered(PSYOPS), LONG_NAME),
        own(TOUR, &root, "tour"),
    ];
    Contexts::new(contexts, |number| numbered(100 + number))
}

fn path(id: ContextId) -> Option<Path> {
    let way = contexts().path(&id.to_string()).ok()?;
    Path::try_from(way.iter().map(context).collect::<Vec<_>>()).ok()
}

fn rule_id(number: usize) -> RuleId {
    numbered(500 + number).parse().unwrap()
}

fn rule(number: usize, on: ContextId, (effect, tool): (&str, &str), about: Option<&str>) -> Rule {
    let rule = serde_json::json!({
        "id": numbered(500 + number),
        "context_id": on.to_string(),
        "tool": tool,
        "argument": about.map(|_| "target"),
        "values": about.into_iter().collect::<Vec<_>>(),
        "effect": effect,
        "created_at": "2026-12-20T09:00:00Z",
    });
    serde_json::from_value(rule).unwrap()
}

/// Three rules of psyops's own, one on share and one on the root.
fn some() -> Vec<Rule> {
    vec![
        rule(1, id(PSYOPS), ("allow", "search"), None),
        rule(2, id(PSYOPS), ("ask", "extract"), None),
        rule(
            3,
            id(PSYOPS),
            ("deny", "start_subagent"),
            Some(&numbered(LONG)),
        ),
        rule(4, id(SHARE), ("deny", "extract"), None),
        rule(5, ContextId::ROOT, ("ask", "search"), None),
    ]
}

impl Service {
    fn ruled(&self, on: ContextId) -> Ruled {
        let way: Vec<ContextId> = path(on)
            .unwrap()
            .contexts()
            .iter()
            .map(|it| it.id())
            .collect();
        let of = |it: &ContextId| {
            let own = self.rules.iter().filter(|rule| rule.context == *it);
            own.cloned().map(Ok).collect::<Vec<_>>()
        };
        let above = way.iter().rev().filter(|it| **it != on);
        let named = self.rules.iter();
        let mut named: Vec<ContextId> = named
            .flat_map(|it| it.targets().chain([it.context]))
            .collect();
        named.sort();
        named.dedup();
        let tools = r#"[{"name":"search","default":"allow"}, {"name":"extract","default":"allow"},
            {"name":"start_subagent","default":"ask","key":"target"}]"#;
        let tools: Vec<_> = serde_json::from_str(tools).unwrap();
        Ruled {
            rules: RuleSet {
                own: of(&on),
                inherited: above.flat_map(of).collect(),
            },
            tools: tools.into_iter().map(Ok).collect(),
            paths: named
                .into_iter()
                .filter_map(|it| Some((it, path(it)?)))
                .collect(),
        }
    }

    fn change(&mut self, change: &Change) -> Result<Outcome, Trouble> {
        match change {
            Change::AddRule(on, new) => {
                if let Some((status, why)) = self.refuses.take() {
                    let body = serde_json::json!({ "detail": why }).to_string();
                    return Err(Trouble::Failed(failed((status, body))));
                }
                let about = new.only.as_ref().map(|(_, values)| values[0].as_str());
                let said = (new.effect.as_str(), new.tool.as_str());
                let rule = rule(20 + self.rules.len(), *on, said, about);
                self.rules.push(rule.clone());
                Ok(Outcome::RuleAdded(Box::new(rule)))
            }
            Change::RemoveRule(on, id) => {
                let is_it = |it: &Rule| it.id == *id && it.context == *on;
                if !self.rules.iter().any(is_it) {
                    let body = r#"{"detail":"not found"}"#.to_owned();
                    return Err(Trouble::Failed(failed((404, body))));
                }
                self.rules.retain(|it| !is_it(it));
                Ok(Outcome::RuleRemoved)
            }
            other => panic!("{other:?}"),
        }
    }
}

impl support::Service for Service {
    fn answer(&mut self, request: &Request) -> Option<Answer> {
        Some(match request {
            Request::Path(id) => Answer::Path(Ok(path(*id)?)),
            Request::Children(_, parent, _) => {
                let below = contexts().children(&parent.to_string()).map_err(failed);
                Answer::Children(below.map(|it| page(it.iter().map(context).map(Ok).collect())))
            }
            Request::Covered(..) => Answer::Covered(Ok(Covered {
                page: page(Vec::new()),
                below: Vec::new(),
            })),
            Request::Rules(_) if self.is_silent => return None,
            Request::Rules(_) if self.unread.is_some() => request.failed(failed((
                self.unread?,
                r#"{"detail":"it is as it is"}"#.to_owned(),
            ))),
            Request::Rules(on) => Answer::Rules(Box::new(Ok(self.ruled(*on)))),
            Request::Change(..) if self.is_silent => return None,
            Request::Change(change, _) => Answer::Change(self.change(change)),
            _ => return None,
        })
    }
}

fn opened(rules: Vec<Rule>, size: (f32, f32), text: TextSize, is_read_only: bool) -> Shown {
    let service = Service {
        rules,
        is_silent: false,
        refuses: None,
        unread: None,
    };
    let start = Start {
        is_read_only,
        ..start(Location::Context(id(PSYOPS)), text)
    };
    open_at(start, service, size)
}

/// The dialog, open over psyops with these rules.
fn ruling(rules: Vec<Rule>) -> Shown {
    let mut window = opened(rules, (1280.0, 720.0), TextSize::default(), false);
    window.app_mut().app.ask(Command::Begin(Task::EditRules));
    rest(&mut window);
    window
}

fn service(window: &mut Shown) -> &mut Service {
    &mut window.app_mut().app.feed_mut().answer
}

/// The rules the service has on psyops, by number of the made-up ones, or `None` for one that was added.
fn kept(window: &mut Shown) -> Vec<String> {
    let rules = service(window).rules.iter();
    let own = rules.filter(|it| it.context == id(PSYOPS));
    own.map(|it| format!("{} {}", it.effect.as_str(), it.tool))
        .collect()
}

const CONFIRM: Id = Id::Dialog(InDialog::Confirm);

fn remove(number: usize) -> Id {
    Id::Dialog(InDialog::RemoveRule(rule_id(number)))
}

/// A person opens the rules from the context's bar, and reads what holds here and why: the context's own, then those above it, the
/// nearest first, each in words that say what becomes of which calls.
#[test]
fn the_rules_are_read_by_the_context_they_are_on_the_nearest_first() {
    let mut window = opened(some(), (1280.0, 720.0), TextSize::default(), false);
    go_to(&mut window, &Id::View(InView::Begin(Task::EditRules)));
    press(&mut window, Key::Enter);
    let subject = support::words(&window, Region::Subject).unwrap();
    assert_eq!(
        subject,
        "Rules on share/psyops, which hold in the contexts below it too."
    );
    let rules =
        [1, 2, 3, 4, 5].map(|it| support::words(&window, Region::Rule(rule_id(it))).unwrap());
    let about = format!("deny start_subagent when target is share/psyops/{LONG_NAME}");
    let expected = [
        "allow search",
        "ask extract",
        about.as_str(),
        "deny extract",
        "ask search",
    ];
    assert_eq!(rules, expected);
    assert_eq!(
        support::heard(&window, &remove(1)).unwrap().label.unwrap(),
        "Remove allow search"
    );
    assert!(
        support::heard(&window, &remove(4)).is_none(),
        "it is share's to remove"
    );
    let from = |it| support::words(&window, Region::RulesFrom(it)).unwrap();
    assert_eq!(from(id(SHARE)), "From share");
    assert_eq!(from(ContextId::ROOT), "From root");
    let order = [
        Region::Rule(rule_id(3)),
        Region::RulesFrom(id(SHARE)),
        Region::Rule(rule_id(4)),
        Region::RulesFrom(ContextId::ROOT),
        Region::Rule(rule_id(5)),
    ];
    let tops: Vec<f32> = order
        .iter()
        .map(|it| support::whole(&window, &Id::Region(*it)).top)
        .collect();
    assert_eq!(tops.len(), 5);
    assert!(tops.is_sorted(), "{tops:?}");
}

/// Each rule has the tool as its name, and directly after it what it has a call do. A denial is found at a glance: its word alone
/// has the color of what went wrong.
#[test]
fn a_denial_is_told_from_the_other_rules_by_its_word_and_its_color() {
    // High enough for all of them but the last, on a phone.
    for size in [(1280.0, 1400.0), (390.0, 1600.0)] {
        let mut window = opened(some(), size, TextSize::default(), false);
        window.app_mut().app.ask(Command::Begin(Task::EditRules));
        rest(&mut window);
        let theme = window.app().app.theme().clone();
        let rules = [
            (1, "search", "Allow"),
            (2, "extract", "Ask"),
            (3, "start_subagent", "Deny"),
            (4, "extract", "Deny"),
            (5, "search", "Ask"),
        ];
        for (rule, tool, effect) in rules {
            let row = Id::Region(Region::Rule(rule_id(rule)));
            let Some(row) = window.app().whole(&row) else {
                assert_eq!((rule, size.0), (5, 390.0));
                continue;
            };
            let in_row = |words: &str| {
                let mut texts = support::texts(&window);
                let is_it = |it: &&Painted| it.text == words && row.contains(it.rect.center());
                let found = texts.find(is_it);
                found.map(|it| (it.rect, it.inks().next())).unwrap()
            };
            let ((tool, _), (place, ink)) = (in_row(tool), in_row(effect));
            assert_eq!(tool.left, row.left, "{size:?}, {rule}");
            let away = place.left - tool.right;
            assert!((0.0..40.0).contains(&away), "{size:?}, {rule}: {away}");
            let is_denied = ink == Some(theme.danger.ink);
            assert_eq!(is_denied, effect == "Deny", "{size:?}, {rule}");
            let row = Id::Region(Region::Rule(rule_id(rule)));
            assert_eq!(support::icons_in(&window, &row), 0);
        }
    }
}

/// A person writes a rule by the keyboard. Nothing is chosen for them, and beside the button stands what it adds, on which
/// context, before they press it.
#[test]
fn a_rule_is_added_by_the_keyboard_and_said_whole_before_it_is() {
    let mut window = ruling(Vec::new());
    assert!(says(&window, "No rules on this context."));
    assert!(says(&window, "Choose a tool."));
    assert_eq!(support::words(&window, Region::Chosen), None);
    let why = support::heard(&window, &CONFIRM).unwrap().description;
    assert!(why.unwrap().contains("Choose a tool."));
    let mut marks = window.app().marks().iter();
    let is_empty = |mark: &Mark| matches!(mark, Mark::Text(it) if it.text == "Choose a tool");
    assert!(
        marks.any(is_empty),
        "the select says that nothing is chosen"
    );
    // The last of the three tools is the one with a target.
    tab_to(&mut window, &Id::Dialog(InDialog::Tool));
    press(&mut window, Key::Enter);
    press(&mut window, Key::End);
    press(&mut window, Key::Enter);
    let about = support::heard(&window, &Id::Dialog(InDialog::Tool))
        .unwrap()
        .description;
    assert!(about.unwrap().contains("Asks when no rule decides."));
    assert!(says(&window, "Choose what becomes of its calls."));
    tab_to(&mut window, &Id::Dialog(InDialog::Effect));
    // The first, which the focus is at though none is chosen.
    press(&mut window, Key::Space);
    assert!(says(&window, "Allow without asking"));
    assert!(says(&window, "Choose a context."));
    for _ in 0..3 {
        window.tab(false);
        rest(&mut window);
        if matches!(window.app().focus(), Some(Id::Dialog(InDialog::Row(_)))) {
            break;
        }
    }
    assert!(
        matches!(window.app().focus(), Some(Id::Dialog(InDialog::Row(_)))),
        "{:?}",
        window.app().focus()
    );
    press(&mut window, Key::End);
    press(&mut window, Key::Enter);
    let said = support::words(&window, Region::Chosen).unwrap();
    assert_eq!(
        said,
        "Adds allow start_subagent when target is tour on share/psyops"
    );
    tab_to(&mut window, &CONFIRM);
    press(&mut window, Key::Enter);
    // The second press comes late: the form is empty by then, and says what was done.
    let focus = window.app().focus().cloned();
    assert_eq!(focus, Some(Id::Dialog(InDialog::Tool)));
    let tool = support::whole(&window, &Id::Dialog(InDialog::Tool));
    let is_ring = |mark: &Mark| match mark {
        Mark::Edge(at, wide, ..) => *wide > 1.5 && tool.contains(at.center()),
        _ => false,
    };
    let has_ring = window.app().marks().iter().any(is_ring);
    assert!(has_ring, "the focus shows, though no tool is chosen");
    assert_eq!(kept(&mut window), ["allow start_subagent"]);
    let said = support::words(&window, Region::LastRule).unwrap();
    assert_eq!(
        said,
        "Added the rule allow start_subagent when target is tour."
    );
    let at = support::whole(&window, &CONFIRM).center();
    window.click(at);
    rest(&mut window);
    assert_eq!(kept(&mut window).len(), 1);
    let added = service(&mut window).rules[0].id;
    assert_eq!(
        support::words(&window, Region::Rule(added)).as_deref(),
        Some("allow start_subagent when target is tour")
    );
}

/// The second press of a double click comes after the first one's rule is gone. Whatever stands under the pointer by then, it
/// is no other rule's button, and Enter pressed twice is the same.
#[test]
fn a_doubled_press_removes_one_rule_and_not_the_next() {
    let sizes = [(1280.0, 720.0), (390.0, 844.0)];
    for size in sizes {
        for is_by_key in [false, true] {
            let largest = *TextSize::ALL.last().unwrap();
            let mut window = opened(some(), size, largest, false);
            window.app_mut().app.ask(Command::Begin(Task::EditRules));
            rest(&mut window);
            go_to(&mut window, &remove(1));
            let at = support::whole(&window, &remove(1));
            let next = support::whole(&window, &Id::Region(Region::Rule(rule_id(2))));
            for _ in 0..3 {
                if is_by_key {
                    press(&mut window, Key::Enter);
                } else {
                    window.click(at.center());
                    rest(&mut window);
                }
            }
            assert_eq!(
                kept(&mut window),
                ["ask extract", "deny start_subagent"],
                "{size:?}"
            );
            assert_eq!(window.app().focus(), Some(&remove(1)));
            assert_eq!(support::whole(&window, &remove(1)), at, "{size:?}");
            let now = support::whole(&window, &Id::Region(Region::Rule(rule_id(2))));
            assert_eq!(now, next, "{size:?}: the rows stay");
            let said = support::words(&window, Region::Rule(rule_id(1))).unwrap();
            assert_eq!(said, "allow search, removed");
            let node = support::heard(&window, &remove(1)).unwrap();
            let (name, why) = (node.label.unwrap(), node.description);
            assert_eq!(name, "Remove allow search");
            assert!(why.unwrap().contains("removed already"));
        }
    }
}

/// A refusal shows where the person is, by the button they pressed or the row, wherever the lists are scrolled to, and what
/// they wrote stays.
#[test]
fn a_refusal_shows_beside_the_button_and_the_form_keeps_what_was_written() {
    const WHY: &str =
        "invalid chat request: rule (tool \"search\"): unknown tool; the tools are read and list";
    let largest = *TextSize::ALL.last().unwrap();
    let sizes = [
        ((1280.0, 720.0), TextSize::default()),
        ((390.0, 844.0), largest),
        ((390.0, 500.0), TextSize::default()),
    ];
    for (size, text) in sizes {
        let mut window = opened(some(), size, text, false);
        window.app_mut().app.ask(Command::Begin(Task::EditRules));
        for edit in [
            RuleEdit::Tool("search".to_owned()),
            RuleEdit::Effect(Effect::Deny),
        ] {
            window.app_mut().app.ask(Command::EditRule(edit));
        }
        rest(&mut window);
        service(&mut window).refuses = Some((400, WHY.to_owned()));
        let before = support::whole(&window, &CONFIRM);
        window.click(before.center());
        rest(&mut window);
        let body = support::whole(&window, &Id::Region(Region::Body));
        window.point(body.center());
        window.wheel(Wheel {
            points: 9000.0,
            ..Wheel::default()
        });
        rest(&mut window);
        let trouble = window.app().whole(&Id::Region(Region::Trouble));
        assert!(
            trouble.is_some_and(|it| it.top >= body.top),
            "{size:?}: {trouble:?}"
        );
        assert!(
            support::words(&window, Region::Trouble)
                .unwrap()
                .contains("unknown tool")
        );
        assert_eq!(
            support::whole(&window, &CONFIRM),
            before,
            "{size:?}: it stays"
        );
        // The same again goes, once the service takes it.
        support::let_click_pass(&mut window);
        window.click(before.center());
        rest(&mut window);
        assert_eq!(support::words(&window, Region::Trouble), None);
        assert_eq!(kept(&mut window).last().unwrap(), "deny search");
        assert_eq!(
            support::whole(&window, &CONFIRM),
            before,
            "{size:?}: it stays"
        );
    }
}

/// While a change is under way, and with rules or none, the sheet and its button keep their places, and every control comes
/// into view as Tab lands on it, in a small window with the largest text too.
#[test]
fn the_sheet_stays_and_every_control_comes_into_view() {
    let largest = *TextSize::ALL.last().unwrap();
    let regular = TextSize::default();
    let sizes = [
        ((1280.0, 900.0), regular),
        ((390.0, 844.0), largest),
        ((390.0, 500.0), largest),
    ];
    for (size, text) in sizes {
        let open = |rules| {
            let mut window = opened(rules, size, text, false);
            window.app_mut().app.ask(Command::Begin(Task::EditRules));
            rest(&mut window);
            window
        };
        let sheet = Id::Region(Region::Dialog);
        let none = open(Vec::new());
        let mut window = open(some());
        for id in [&sheet, &CONFIRM] {
            assert_eq!(
                support::whole(&none, id),
                support::whole(&window, id),
                "{size:?}: {id:?}"
            );
        }
        let edit = RuleEdit::Tool("start_subagent".to_owned());
        window.app_mut().app.ask(Command::EditRule(edit));
        rest(&mut window);
        assert_eq!(
            support::whole(&none, &sheet),
            support::whole(&window, &sheet),
            "{size:?}"
        );
        let body = support::whole(&window, &Id::Region(Region::Body));
        let mut seen = 0;
        for _ in 0..12 {
            window.tab(false);
            rest(&mut window);
            let Some(ref id @ Id::Dialog(ref control)) = window.app().focus().cloned() else {
                continue;
            };
            let own = support::shows(&window, id);
            let is_in_body =
                !matches!(control, InDialog::Close | InDialog::Confirm | InDialog::Top);
            if is_in_body {
                seen += 1;
                assert!(
                    own.top < body.bottom && own.bottom > body.top,
                    "{size:?}: {id:?}"
                );
                // Of a choice higher than the body the chosen option comes into view, wherever it is. Nothing else is.
                let is_high = support::extent(&window, id).height() >= body.height();
                let is_choice = matches!(control, InDialog::Effect);
                assert!(is_choice || !is_high, "{size:?}: {id:?}");
                in_view(&window, id);
            }
        }
        assert!(seen >= 6, "{seen}");
    }
}

/// A client that only reads shows the rules, and says why it changes none.
#[test]
fn a_client_that_only_reads_shows_the_rules_and_changes_none() {
    let mut window = opened(some(), (1280.0, 720.0), TextSize::default(), true);
    window.app_mut().app.ask(Command::Begin(Task::EditRules));
    rest(&mut window);
    assert!(support::words(&window, Region::Rule(rule_id(1))).is_some());
    let at = node_id(&remove(1));
    window.ask(Action::Click, at);
    rest(&mut window);
    assert_eq!(kept(&mut window).len(), 3);
    assert!(says(&window, &Refusal::ReadOnly.to_string()));
}

/// While the service has a change, nothing else is asked for, and the dialog can still be read and scrolled.
#[test]
fn a_press_while_a_change_is_under_way_sends_nothing() {
    let mut window = ruling(some());
    service(&mut window).is_silent = true;
    for number in [1, 2] {
        go_to(&mut window, &remove(number));
        press(&mut window, Key::Enter);
    }
    let changes = state(&window).waits_for().into_iter();
    let changes: Vec<_> = changes
        .filter_map(|it| match it.request {
            Request::Change(change, _) => Some(change),
            _ => None,
        })
        .collect();
    assert_eq!(changes, [Change::RemoveRule(id(PSYOPS), rule_id(1))]);
    service(&mut window).is_silent = false;
    window.point(Point::new(5.0, 5.0));
    rest(&mut window);
    assert_eq!(kept(&mut window).len(), 2);
}

/// Another client deletes the context while a rule is written. The dialog says so, and has nothing more to press.
#[test]
fn a_rule_for_a_context_that_is_gone_says_so_and_offers_nothing_more() {
    let mut window = ruling(some());
    for edit in [
        RuleEdit::Tool("extract".to_owned()),
        RuleEdit::Effect(Effect::Allow),
    ] {
        window.app_mut().app.ask(Command::EditRule(edit));
    }
    rest(&mut window);
    service(&mut window).refuses = Some((404, "there is no such context".to_owned()));
    go_to(&mut window, &CONFIRM);
    press(&mut window, Key::Enter);
    let said = support::words(&window, Region::Trouble).unwrap();
    assert!(said.starts_with("share/psyops is gone"), "{said}");
    support::whole(&window, &Id::Region(Region::Trouble));
    for id in [&CONFIRM, &remove(1), &Id::Region(Region::OwnRules)] {
        assert!(support::is_gone(&window, id), "{id:?}");
    }
}

/// The rule that is written is said for as long as the button adds it, whatever else there is to say of the last change.
#[test]
fn what_the_button_adds_is_said_beside_what_became_of_the_last_change() {
    let largest = *TextSize::ALL.last().unwrap();
    let sizes = [
        ((1280.0, 720.0), TextSize::default()),
        ((390.0, 844.0), largest),
    ];
    for (size, text) in sizes {
        let mut window = opened(some(), size, text, false);
        window.app_mut().app.ask(Command::Begin(Task::EditRules));
        for edit in [
            RuleEdit::Tool("search".to_owned()),
            RuleEdit::Effect(Effect::Deny),
        ] {
            window.app_mut().app.ask(Command::EditRule(edit));
        }
        rest(&mut window);
        let adds = Some("Adds deny search on share/psyops");
        let chosen = |window: &Shown| support::words(window, Region::Chosen);
        assert_eq!(chosen(&window).as_deref(), adds);
        let button = support::whole(&window, &CONFIRM);

        go_to(&mut window, &remove(1));
        press(&mut window, Key::Enter);
        assert_eq!(chosen(&window).as_deref(), adds, "after another is removed");
        let news = support::words(&window, Region::LastRule);
        assert_eq!(news.as_deref(), Some("Removed the rule allow search."));

        // Another client was first.
        service(&mut window).rules.retain(|it| it.id != rule_id(2));
        go_to(&mut window, &remove(2));
        press(&mut window, Key::Enter);
        assert_eq!(chosen(&window).as_deref(), adds, "after one was gone");
        let trouble = support::words(&window, Region::Trouble);
        assert_eq!(trouble.as_deref(), Some("That rule was gone already."));
        let places =
            [Region::Trouble, Region::Chosen].map(|it| support::whole(&window, &Id::Region(it)));
        let [trouble, chosen] = places;
        assert!(trouble.bottom <= chosen.top, "each on its own line");
        assert_eq!(
            support::whole(&window, &CONFIRM),
            button,
            "{size:?}: it stays"
        );
    }
}

/// What decides is said whole over the form, and beside the button that adding this rule would change nothing, and why.
#[test]
fn a_rule_that_changes_nothing_is_said_to_beside_the_button() {
    let mut window = ruling(some());
    let decides = support::words(&window, Region::Decides).unwrap();
    let order = "a rule on a target comes before one on the whole tool, and then ask before allow";
    assert!(decides.contains(order), "{decides}");
    // The context asks before it searches, and the one above extracts nothing.
    service(&mut window).rules[0].effect = Effect::Ask;
    window.app_mut().app.ask(Command::Reload);
    rest(&mut window);
    let cases = [
        ("search", "this context has ask search"),
        ("extract", "share has deny extract"),
    ];
    for (tool, why) in cases {
        for edit in [
            RuleEdit::Tool(tool.to_owned()),
            RuleEdit::Effect(Effect::Allow),
        ] {
            window.app_mut().app.ask(Command::EditRule(edit));
        }
        rest(&mut window);
        let said = support::words(&window, Region::Chosen).unwrap();
        let expected =
            format!("Adds allow {tool} on share/psyops. It changes nothing while {why}.");
        assert_eq!(said, expected);
        assert!(says(&window, why), "it is drawn too");
    }
    window.app_mut().app.ask(Command::EditRule(RuleEdit::Tool(
        "start_subagent".to_owned(),
    )));
    rest(&mut window);
    assert_eq!(support::words(&window, Region::Chosen), None);
}

/// Pressed too early, the button goes to what is still to be chosen, as a browser does with a form: with many rules and a
/// small window that is below the fold.
#[test]
fn the_button_pressed_too_early_goes_to_the_first_choice_that_is_missing() {
    let largest = *TextSize::ALL.last().unwrap();
    for (size, text) in [
        ((390.0, 844.0), largest),
        ((390.0, 500.0), TextSize::default()),
    ] {
        for is_by_key in [true, false] {
            let mut window = opened(some(), size, text, false);
            window.app_mut().app.ask(Command::Begin(Task::EditRules));
            rest(&mut window);
            let pressed = |window: &mut Shown| {
                if is_by_key {
                    go_to(window, &CONFIRM);
                    press(window, Key::Enter);
                } else {
                    let at = support::whole(window, &CONFIRM).center();
                    window.click(at);
                    rest(window);
                }
                let focus = window.app().focus().cloned().unwrap();
                let body = support::whole(window, &Id::Region(Region::Body));
                let own = support::whole(window, &focus);
                assert!(
                    window.app().whole(&focus).is_some(),
                    "{size:?}: {focus:?} at {own:?} in {body:?}"
                );
                focus
            };
            assert_eq!(pressed(&mut window), Id::Dialog(InDialog::Tool));
            let tool = RuleEdit::Tool("start_subagent".to_owned());
            window.app_mut().app.ask(Command::EditRule(tool));
            rest(&mut window);
            assert_eq!(pressed(&mut window), Id::Dialog(InDialog::Effect));
            let deny = RuleEdit::Effect(Effect::Deny);
            window.app_mut().app.ask(Command::EditRule(deny));
            rest(&mut window);
            let row = pressed(&mut window);
            assert!(matches!(row, Id::Dialog(InDialog::Row(_))), "{row:?}");
            assert_eq!(kept(&mut window).len(), 3, "nothing is added");
        }
    }
}

/// However much there is to say of a rule with a long name that was refused, the button stays in the window and the form can
/// be reached: what has no room by the button ends the body.
#[test]
fn the_button_stays_in_the_window_however_much_is_said_by_it() {
    let largest = *TextSize::ALL.last().unwrap();
    for (size, text) in [
        ((390.0, 720.0), largest),
        ((390.0, 500.0), TextSize::default()),
        ((1280.0, 400.0), largest),
    ] {
        let mut window = opened(some(), size, text, false);
        window.app_mut().app.ask(Command::Begin(Task::EditRules));
        let on = id(LONG);
        for command in [
            Command::EditRule(RuleEdit::Tool("start_subagent".to_owned())),
            Command::EditRule(RuleEdit::Effect(Effect::Allow)),
            Command::Expand(TreeId::Target, id(SHARE)),
            Command::Expand(TreeId::Target, id(PSYOPS)),
            Command::EditRule(RuleEdit::Target(on)),
        ] {
            window.app_mut().app.ask(command);
            rest(&mut window);
        }
        let why = "invalid chat request: rule (tool \"start_subagent\"): unknown tool";
        service(&mut window).refuses = Some((400, why.to_owned()));
        let button = support::whole(&window, &CONFIRM);
        window.click(button.center());
        rest(&mut window);
        assert!(
            support::words(&window, Region::Trouble)
                .unwrap()
                .contains("unknown tool")
        );
        assert!(
            support::words(&window, Region::Chosen)
                .unwrap()
                .contains(LONG_NAME)
        );
        assert_eq!(
            support::whole(&window, &CONFIRM),
            button,
            "{size:?}: it stays"
        );
        let body = support::whole(&window, &Id::Region(Region::Body));
        assert!(body.height() > 60.0, "{size:?}: {body:?}");
        assert!(body.bottom <= button.top, "{size:?}: {body:?}");
        // All of it can be read, by the button or at the body's end.
        // The wheel is over the body's bare edge: over the tree it would move that alone.
        window.point(Point::new(body.left + 2.0, body.center().y));
        window.wheel(Wheel {
            points: -9000.0,
            ..Wheel::default()
        });
        rest(&mut window);
        let said = support::extent(&window, &Id::Region(Region::Chosen));
        let lowest = if said.top < body.bottom { body } else { button };
        assert!(said.bottom <= lowest.bottom, "{size:?}: {said:?}");
    }
}

/// Where the service is away for a while, why stands over the rules that were read, with what reads them again, and what was
/// written stays. Where they are refused they go.
#[test]
fn rules_that_can_t_be_read_again_stay_beneath_why_until_they_are_refused() {
    let largest = *TextSize::ALL.last().unwrap();
    let again = Id::Dialog(InDialog::Reload);
    let first = Id::Region(Region::Rule(rule_id(1)));
    for (size, text) in [
        ((1280.0, 720.0), TextSize::default()),
        ((390.0, 844.0), largest),
    ] {
        let mut window = opened(some(), size, text, false);
        for command in [
            Command::Begin(Task::EditRules),
            Command::EditRule(RuleEdit::Tool("search".to_owned())),
            Command::EditRule(RuleEdit::Effect(Effect::Deny)),
        ] {
            window.app_mut().app.ask(command);
            rest(&mut window);
        }
        for (status, stays) in [(503, true), (403, false)] {
            let case = format!("{size:?}, {status}");
            service(&mut window).unread = Some(status);
            window.app_mut().app.ask(Command::Reload);
            rest(&mut window);
            let why = support::words(&window, Region::Unruled).unwrap();
            let begins = if stays {
                "Couldn't read the rules again. "
            } else {
                "Couldn't read the rules. "
            };
            assert!(why.starts_with(begins), "{case}: {why}");
            assert!(says(&window, &why), "{case}: aloud");
            let page = window.app().page();
            assert!(page.find(&again).is_some(), "{case}");
            assert_eq!(page.find(&first).is_some(), stays, "{case}");
            let add = page.find(&CONFIRM).unwrap();
            assert!(
                add.refused.is_some(),
                "{case}: none is added by what is old"
            );
            drop(page);
            if stays {
                go_to(&mut window, &again);
                support::tries_again(&window, &again, "Try again", false);
                let (button, rule) = (extent(&window, &again), extent(&window, &first));
                let why = extent(&window, &Id::Region(Region::Unruled));
                assert!(
                    why.bottom <= button.top && button.bottom <= rule.top,
                    "{case}"
                );
                service(&mut window).is_silent = true;
                press(&mut window, Key::Enter);
                rest(&mut window);
                support::tries_again(&window, &again, "Try again", true);
                assert_eq!(extent(&window, &again), button, "{case}: as large");
                assert_eq!(extent(&window, &first), rule, "{case}: nothing moved");
                assert_eq!(window.app().focus(), Some(&again), "{case}");
                service(&mut window).is_silent = false;
                rest(&mut window);
                support::tries_again(&window, &again, "Try again", false);
                assert_eq!(window.app().focus(), Some(&again), "{case}");
                assert_eq!(
                    extent(&window, &first),
                    rule,
                    "{case}: it stays where it is"
                );
            }
        }
        service(&mut window).unread = None;
        window.app_mut().app.ask(Command::Reload);
        rest(&mut window);
        assert_eq!(support::words(&window, Region::Unruled), None);
        window.click(support::whole(&window, &CONFIRM).center());
        rest(&mut window);
        assert_eq!(kept(&mut window).last().unwrap(), "deny search");
    }
}
