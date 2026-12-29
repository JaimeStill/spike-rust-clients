//! What a search found as a person finds it: how many, for what, each with its words marked, and the way there and back.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::support::{
    self, Answers, Shown, go_to, in_view, open, open_at, painted, press, rest, start, tab_to,
};
use crate::tree;
use mikoshi_domain::contexts::{Context, Path};
use mikoshi_domain::entry::Unreadable;
use mikoshi_domain::error::Error;
use mikoshi_domain::occurrence::SourceKind;
use mikoshi_domain::search::{Match, Matches, Reason, Search, Semantic};
use mikoshi_fixture::answers::{DIGEST, ROOT, SHARE, context, root};
use mikoshi_screens::screen::{Id, Region};
use mikoshi_state::command::{Command, Field, FilterEdit, Kind, NoticeKey, Refusal, Task};
use mikoshi_state::focus::{InDialog, InFilter, InHeader, InView};
use mikoshi_state::location::Location;
use mikoshi_state::request::{Answer, Found, Request};
use mikoshi_state::settings::{Layout, Setting, TextSize};
use mikoshi_state::state::Start;
use mikoshi_state::view::View;
use native_contract::{Driver, Mark};
use native_core::error::Error as ServiceError;
use native_frame::App;
use native_interface::aria::Role;
use native_interface::{Key, Modifiers, node_id};
use native_surface::{Point, Rect, Wheel};

const WIDE: (f32, f32) = (1280.0, 720.0);
const PHONE: (f32, f32) = (390.0, 844.0);

fn starting_at(terms: &str, text: TextSize) -> Start {
    let place = Location::read(&format!("/contexts/{SHARE}/search{terms}"));
    start(place, text)
}

fn at(terms: &str, service: Answers, size: (f32, f32)) -> Shown {
    open_at(starting_at(terms, TextSize::default()), service, size)
}

/// The match with this number, of `name`, in this part of a text.
fn one(number: usize, name: Option<&str>, snippet: &str) -> Match {
    Match {
        item: format!("01a28f30-0000-7000-8000-{number:012}")
            .parse()
            .unwrap(),
        name: name.map(str::to_owned),
        text_sha256: format!("{number:064x}").parse().unwrap(),
        snippet: snippet.to_owned(),
        source: SourceKind::Output,
    }
}

fn row(number: usize) -> Id {
    let own = one(number, None, "");
    Id::View(InView::Match(own.text_sha256, own.item))
}

fn found(search: &Search, found: Vec<Match>) -> Found {
    let total = found.len();
    Found {
        query: search.query.clone(),
        matches: Matches {
            found,
            total,
            unreadable: Vec::new(),
        },
        semantic: Semantic::Ran,
    }
}

/// Forty, whose names hold what was asked for.
fn many(request: &Request) -> Option<Answer> {
    let Request::Search(search) = request else {
        return None;
    };
    let query = search.query.as_str();
    let matches = (1..=40).map(|it| {
        let snippet = format!("one {query}, and another {query}, in text {it}");
        one(it, Some(&format!("{query}-{it}.pdf")), &snippet)
    });
    Some(Answer::Search(Ok(found(search, matches.collect()))))
}

/// Forty, whose texts have no room in a low window.
fn lengthy(request: &Request) -> Option<Answer> {
    let mut answer = many(request)?;
    if let Answer::Search(Ok(found)) = &mut answer {
        for own in &mut found.matches.found {
            own.snippet = own.snippet.repeat(6);
        }
    }
    Some(answer)
}

/// Of each kind: one of several words, one with no name, one by its meaning alone; and one that can't be read. By words
/// alone.
fn varied(request: &Request) -> Option<Answer> {
    let Request::Search(search) = request else {
        return None;
    };
    let matches = vec![
        one(1, Some("The Ghost Fleet.pdf"), "of a GHOST FLEET at sea"),
        one(2, None, "nothing of it"),
    ];
    let mut found = found(search, matches);
    found.matches.unreadable.push(Unreadable {
        id: Some(DIGEST.parse().unwrap()),
        reason: "no text".to_owned(),
    });
    found.semantic = Semantic::LexicalOnly(Reason::NoEndpoint);
    Some(Answer::Search(Ok(found)))
}

/// What is painted that starts like this.
fn starting(window: &Shown, words: &str) -> Option<String> {
    let mut marks = window.app().marks().iter();
    marks.find_map(|mark| match mark {
        Mark::Text(text) if text.text.starts_with(words) => Some(text.text.clone()),
        _ => None,
    })
}

/// The boxes behind what is marked.
fn marked(window: &Shown) -> Vec<Rect> {
    let behind = window.app().app.theme().mark;
    let marks = window.app().marks().iter();
    let boxes = marks.filter_map(|it| match it {
        Mark::Fill(rect, color) if *color == behind => Some(*rect),
        _ => None,
    });
    boxes.collect()
}

fn shows(window: &Shown, id: &Id) -> bool {
    let mut places = window.app().places();
    places.any(|(own, rect, _)| own == id && rect.height() > 1.0)
}

fn scroll(window: &mut Shown, points: f32) {
    window.wheel(Wheel {
        points,
        ..Wheel::default()
    });
    rest(window);
}

#[test]
fn each_match_says_its_name_and_where_with_the_words_marked() {
    for size in [WIDE, PHONE] {
        let window = at("?q=ghost+fleet", varied, size);
        let page = window.app().page();
        let first = page.find(&row(1)).unwrap();
        assert_eq!(first.name, "The Ghost Fleet.pdf");
        let about = "in content, of a GHOST FLEET at sea";
        assert_eq!(first.about.as_deref(), Some(about));
        let id = one(2, None, "").item.to_string();
        assert_eq!(page.find(&row(2)).unwrap().name, id);
        assert!(painted(&window, &id).is_some());
        let unread = support::declared(&window, Region::Damaged(2)).unwrap();
        assert!(unread.contains("no text"), "{unread}");
        assert!(painted(&window, &unread).is_some());
        for number in [1, 2] {
            assert_eq!(support::icons_in(&window, &row(number)), 1, "{number}");
        }

        let boxes = marked(&window);
        assert_eq!(boxes.len(), 2, "the name's and the snippet's: {boxes:?}");
        let texts = ["The Ghost Fleet.pdf", "of a GHOST FLEET at sea"];
        for (behind, text) in boxes.iter().zip(texts) {
            let text = painted(&window, text).unwrap();
            assert!(behind.left > text.left && behind.right < text.right);
            assert!(behind.top >= text.top - 0.5 && behind.bottom <= text.bottom + 0.5);
        }
    }
}

#[test]
fn what_there_is_to_say_of_a_search_is_said_and_told() {
    fn some(request: &Request, count: usize, total: usize) -> Option<Answer> {
        let Answer::Search(Ok(mut found)) = many(request)? else {
            return None;
        };
        found.matches.found.truncate(count);
        found.matches.total = total;
        Some(Answer::Search(Ok(found)))
    }
    let cases: [(&str, Answers, &str); 6] = [
        ("", many, "Search document names and content."),
        (
            "?q=gh",
            |_| None,
            "Searching for \u{201c}gh\u{201d}\u{2026}",
        ),
        (
            "?q=gh",
            |it| some(it, 0, 0),
            "No matches for \u{201c}gh\u{201d}",
        ),
        (
            "?q=gh",
            |it| some(it, 1, 1),
            "1 match for \u{201c}gh\u{201d}",
        ),
        ("?q=gh", many, "40 matches for \u{201c}gh\u{201d}"),
        (
            "?q=gh",
            |it| some(it, 40, 312),
            "40 of 312 matches for \u{201c}gh\u{201d}",
        ),
    ];
    for (path, service, said) in cases {
        let window = at(path, service, WIDE);
        assert_eq!(
            support::declared(&window, Region::Standing).as_deref(),
            Some(said)
        );
        assert!(painted(&window, said).is_some(), "{said}");
        let page = window.app().page();
        let standing = page.find(&Id::Region(Region::Standing)).unwrap();
        assert_eq!(standing.role, Some(Role::Status), "it is told as it comes");
        assert_eq!(support::declared(&window, Region::Unlisted), None);
    }
}

#[test]
fn a_search_that_failed_says_why_and_can_be_asked_again() {
    let fails: Answers = |request| Some(request.failed(Error::Service(ServiceError::Timeout)));
    let mut window = at("?q=ghost", fails, WIDE);
    let why = support::declared(&window, Region::Unlisted).unwrap();
    assert!(
        why.starts_with("Couldn't search. ") && why.len() > 20,
        "{why}"
    );
    assert!(painted(&window, &why).is_some());
    assert_eq!(support::declared(&window, Region::Standing), None);
    window.app_mut().app.feed_mut().answer = many;
    let again = support::whole(&window, &Id::View(InView::Reload));
    window.click(again.center());
    rest(&mut window);
    assert_eq!(support::declared(&window, Region::Unlisted), None);
    assert!(shows(&window, &row(1)));
}

#[test]
fn the_filters_are_counted_and_summed_up_on_a_line_that_moves_nothing() {
    let filters =
        "&route%5Bin%5D=document,audio&duration%5Bgt%5D=1000&kind%5Bnotnull%5D=&type%5Beq%5D=file";
    let summary =
        "route in document, audio \u{b7} duration gt 1000 \u{b7} kind notnull \u{b7} type eq file";
    for size in [WIDE, PHONE] {
        let plain = at("?q=ghost", many, size);
        let window = at(&format!("?q=ghost{filters}"), varied, size);
        assert_eq!(support::declared(&plain, Region::Summary), None);
        assert_eq!(
            support::declared(&window, Region::Summary).as_deref(),
            Some(summary)
        );
        let lexical = "Lexical only: no embedding endpoint";
        assert_eq!(
            support::declared(&window, Region::Lexical).as_deref(),
            Some(lexical)
        );
        assert!(painted(&window, lexical).is_some());
        // Neither line moves what is under it.
        let list = Id::Region(Region::Listed);
        assert_eq!(
            support::whole(&plain, &list).top,
            support::whole(&window, &list).top
        );
        // It ends early on a phone, and a tool is told all of it.
        let drawn = starting(&window, "route in").unwrap();
        assert_eq!(drawn == summary, size == WIDE, "{drawn}");
        assert_eq!(drawn.ends_with('\u{2026}'), size == PHONE);
        let standing = support::declared(&window, Region::Standing).unwrap();
        assert!(standing.ends_with(&format!(", filtered by {summary}")));

        let filters = Id::View(InView::Filters);
        let about = |window: &Shown| window.app().page().find(&filters).unwrap().about;
        assert_eq!(about(&window).as_deref(), Some("4 applied"));
        assert_eq!(about(&plain), None);
        let (count, button) = (
            painted(&window, "4").unwrap(),
            support::whole(&window, &filters),
        );
        assert!(count.right > button.right - 20.0 && count.top < button.center().y);
        assert_eq!(painted(&plain, "0"), None);
    }
}

/// Where the machine's zone can't be read, each time in a filter says that it is in UTC: as it is summed up, and as it is
/// typed, by eye and to a tool. With a zone, UTC or another, nothing is said.
#[test]
fn a_time_in_a_filter_says_utc_where_the_zone_cannot_be_read() {
    let filters = "?q=ghost&created_at%5Bge%5D=2026-01-01T05:00:00Z&duration%5Bgt%5D=1000";
    for lacks_zone in [true, false] {
        let mut start = starting_at(filters, TextSize::default());
        if lacks_zone {
            start.zone = Err(Error::Invalid("a parser's words".to_owned()));
        }
        let mut window = open(start, many, WIDE.0);
        window.resize(WIDE);
        rest(&mut window);
        let after = if lacks_zone { " UTC" } else { "" };
        let summary = format!("created_at ge 2026-01-01 05:00{after} \u{b7} duration gt 1000");
        assert_eq!(
            support::declared(&window, Region::Summary),
            Some(summary.clone())
        );
        assert!(painted(&window, &summary).is_some(), "{summary}");
        window.app_mut().app.ask(Command::Begin(Task::FilterSearch));
        rest(&mut window);
        let about = |at| {
            let id = Id::Dialog(InDialog::Filter(InFilter::Value(at)));
            window.app().page().find(&id).unwrap().about
        };
        let said = lacks_zone.then(|| "In UTC.".to_owned());
        assert_eq!((about(0), about(1)), (said, None));
        assert_eq!(painted(&window, "In UTC.").is_some(), lacks_zone);
        let notices = window.app().app.state().notices();
        let notice = notices.get(&NoticeKey::Zone).map(|it| it.text.as_str());
        let says =
            "Times are shown and typed in UTC, since this machine's time zone can't be read.";
        assert_eq!(notice, lacks_zone.then_some(says));
    }
}

#[test]
fn all_of_a_summary_that_is_cut_is_its_hint() {
    let filters =
        "?q=a&route%5Bin%5D=document,audio,vision,text&kind%5Bnotnull%5D=&type%5Beq%5D=file";
    let mut window = at(filters, many, PHONE);
    let whole = support::declared(&window, Region::Summary).unwrap();
    assert_eq!(painted(&window, &whole), None);
    let line = support::whole(&window, &Id::Region(Region::Summary));
    window.point(line.center());
    for _ in 0..200 {
        rest(&mut window);
    }
    let hint = painted(&window, &whole).expect("the hint");
    assert!(hint.right <= PHONE.0, "{hint:?}");
}

/// How the search stands breaks where it has no room, so that a finger, which rests on nothing, reads it too. A query is as
/// long as whoever wrote it wants, so there are three lines at the most, the matches keep their room, and all of it is those
/// lines' hint.
#[test]
fn how_a_search_stands_breaks_into_three_lines_at_the_most_with_all_of_it_as_their_hint() {
    let largest = *TextSize::ALL.last().unwrap();
    let standing = Id::Region(Region::Standing);
    for (text, some) in [(TextSize::default(), 9), (largest, 6)] {
        let of = |words: usize| {
            let query = format!("?q={}", ["ghost"; 60][..words].join("+"));
            let mut window = open(starting_at(&query, text), many, PHONE.0);
            window.resize(PHONE);
            rest(&mut window);
            window
        };
        let high = |window: &Shown| support::whole(window, &standing).height();
        let (some, mut long) = (of(some), of(60));
        let theme = some.app().app.theme();
        let line = theme.small(theme.muted).line;
        assert!(high(&some) > line * 1.5, "{text:?}: it breaks");
        let said = support::texts(&some).find(|it| it.text.starts_with("40 matches"));
        let said = said.map(|it| it.text.clone()).unwrap();
        assert!(said.ends_with("ghost\u{201d}"), "{text:?}: {said}");
        assert!(high(&long) < line * 3.5, "{text:?}: three lines");
        assert!(shows(&long, &row(1)), "{text:?}: and a match");
        let whole = support::declared(&long, Region::Standing).unwrap();
        assert!(whole.starts_with("40 matches for"));
        let cut = support::texts(&long).find(|it| it.text.starts_with("40 matches"));
        let cut = cut.map(|it| it.text.clone()).unwrap();
        assert!(
            cut.ends_with('\u{2026}') && cut.len() < whole.len(),
            "{cut}"
        );
        long.point(support::whole(&long, &standing).center());
        for _ in 0..200 {
            rest(&mut long);
        }
        assert!(painted(&long, &whole).is_some(), "{text:?}: the hint");
    }
}

/// A person sees why a query context's only condition stays, under it, for as long as it is the only one.
#[test]
fn why_the_only_condition_stays_is_seen_under_it() {
    let why = Refusal::OnlyCondition.to_string();
    let at_home = start(Location::HOME, TextSize::default());
    let mut window = open(at_home, tree::answer, WIDE.0);
    let ask = |window: &mut Shown, command: Command| {
        window.app_mut().app.ask(command);
        rest(window);
    };
    ask(&mut window, Command::Begin(Task::CreateContext));
    ask(&mut window, Command::ChooseKind(Kind::Query));
    let remove = Id::Dialog(InDialog::Filter(InFilter::Remove(0)));
    let field = support::whole(&window, &remove);
    let said = painted(&window, &why).unwrap();
    assert!(said.top >= field.bottom, "{said:?} {field:?}");
    ask(&mut window, Command::EditFilter(FilterEdit::Add));
    assert!(painted(&window, &why).is_none(), "each of two can go");
}

/// The way down to the context, whose name is `share`.
fn named(request: &Request) -> Option<Answer> {
    let Request::Path(_) = request else {
        return None;
    };
    let way = [root(), context(SHARE, ROOT, "share")];
    let way = way.iter().map(|it| serde_json::from_str(it).unwrap());
    let way: Vec<Context> = way.collect();
    Some(Answer::Path(Ok(Path::try_from(way).unwrap())))
}

/// The field is empty until something is typed, and says what it searches.
#[test]
fn the_empty_field_names_the_context_that_it_searches() {
    let mut window = at("", named, WIDE);
    assert!(painted(&window, "Search share").is_some());
    let field = Id::Header(InHeader::Search);
    let heard = |window: &Shown| {
        let node = window.told(|heard| heard.nodes.get(&node_id(&field)).cloned());
        let node = node.unwrap();
        (node.disabled, node.description.clone())
    };
    // It can be typed in, though Enter does nothing there yet.
    assert_eq!(heard(&window), (false, Some("Search share".to_owned())));
    go_to(&mut window, &field);
    let before = window.app().app.state().location();
    press(&mut window, Key::Enter);
    assert_eq!(window.app().app.state().location(), before);
    let alerts = window.told(|heard| {
        let mut nodes = heard.nodes.values();
        nodes.any(|it| it.role == Role::Alert)
    });
    assert!(!alerts, "it says nothing");
    window.text("ghost");
    rest(&mut window);
    assert_eq!(heard(&window), (false, None));
}

#[test]
fn the_head_stays_while_the_matches_scroll() {
    for size in [WIDE, PHONE] {
        let mut window = at("?q=ghost", many, size);
        let fixed = [InView::Context, InView::Filters].map(Id::View);
        let before: Vec<Rect> = fixed.iter().map(|id| support::whole(&window, id)).collect();
        let list = support::whole(&window, &Id::Region(Region::Listed));
        assert_eq!(window.app().whole(&Id::Region(Region::Listed)), Some(list));
        // It goes down to the view's edge, but for what keeps off every edge.
        assert!(size.1 - list.bottom < 16.0, "{list:?} in {size:?}");
        window.point(list.center());
        window.frame();
        scroll(&mut window, -600.0);
        assert!(!shows(&window, &row(1)));
        let after: Vec<Rect> = fixed.iter().map(|id| support::whole(&window, id)).collect();
        assert_eq!(before, after, "{size:?}");
    }
}

/// On a phone the ways to the areas stand beneath the matches, and the last one comes whole over them.
#[test]
fn the_last_match_stands_whole_over_the_ways_to_the_areas() {
    let mut start = starting_at("?q=ghost", TextSize::default());
    start.left.settings = start.left.settings.with(Setting::Layout(Layout::Places));
    let mut window = open_at(start, many as Answers, PHONE);
    let ways = support::whole(&window, &Id::Region(Region::Areas));
    assert_eq!(ways.bottom, PHONE.1);
    let list = support::whole(&window, &Id::Region(Region::Listed));
    assert!(list.bottom <= ways.top, "{list:?} over {ways:?}");
    window.point(list.center());
    window.frame();
    scroll(&mut window, -50_000.0);
    let last = support::whole(&window, &row(40));
    assert!(last.bottom <= ways.top, "{last:?} over {ways:?}");
}

/// At 390 by 500 in the largest text there is no room beneath the head for all of a match: what shows of it is its name.
#[test]
fn in_a_low_window_at_the_largest_text_each_match_comes_into_view() {
    let size = (390.0, 500.0);
    let start = starting_at("?q=ghost", TextSize::Largest);
    let mut window = open_at(start, lengthy as Answers, size);
    for number in [1, 2, 3, 20] {
        tab_to(&mut window, &row(number));
        rest(&mut window);
        in_view(&window, &row(number));
        let own = support::shows(&window, &row(number));
        let view = support::whole(&window, &Id::Region(Region::Listed));
        // What is placed is the part that shows, which is all there is room for under the space that is kept over it.
        let over = own.top - view.top;
        assert!((0.0..6.0).contains(&over), "{own:?} in {view:?}");
        assert!(own.bottom > view.bottom - 1.0, "{own:?} in {view:?}");
        let name = painted(&window, &format!("ghost-{number}.pdf")).unwrap();
        let is_in_view = name.top >= view.top && name.bottom <= view.bottom;
        assert!(is_in_view, "{number}: {name:?} in {view:?}");
    }
    tab_to(&mut window, &Id::View(InView::Filters));
    rest(&mut window);
    let own = window.app().whole(&Id::View(InView::Filters));
    assert!(own.is_some());
}

/// Opened by the keyboard and by the pointer.
#[test]
fn back_from_a_match_it_stands_as_it_was_left_and_nothing_is_asked() {
    for by_key in [true, false] {
        let mut window = at("?q=ghost&route%5Beq%5D=audio", many, WIDE);
        go_to(&mut window, &row(12));
        rest(&mut window);
        let opened = window.app().app.state().location();
        let before = support::whole(&window, &row(12));
        assert!(!shows(&window, &row(1)), "it has scrolled");
        let typed = Command::Write(Field::Search, "half a".to_owned());
        window.app_mut().app.ask(typed);
        if by_key {
            window.press(Key::Enter, Modifiers::NONE);
        } else {
            window.click(before.center());
        }
        rest(&mut window);
        let View::Item(view) = window.app().app.state().view() else {
            panic!("no item opened");
        };
        assert_eq!(view.id(), one(12, None, "").item);

        window.app_mut().app.feed_mut().answer = |_| None;
        window.app_mut().app.ask(Command::Back);
        rest(&mut window);
        let state = window.app().app.state();
        assert_eq!(state.location(), opened);
        assert_eq!(state.query(), "half a");
        let waits = state.waits_for();
        let is_search = |it: &Request| matches!(it, Request::Search(_));
        assert!(!waits.iter().any(|it| is_search(&it.request)), "{waits:?}");
        assert_eq!(support::whole(&window, &row(12)), before);
        assert_eq!(window.app().focus(), Some(&row(12)));
    }
}

#[test]
fn another_search_shows_the_matches_before_it_until_its_own_come_and_starts_at_the_top() {
    let mut window = at("?q=ghost", many, WIDE);
    go_to(&mut window, &row(12));
    rest(&mut window);
    window.app_mut().app.feed_mut().answer = |_| None;
    let next = Location::read(&format!("/contexts/{SHARE}/search?q=fleet"));
    window.app_mut().app.ask(Command::Open(next));
    rest(&mut window);
    let searching = "Searching for \u{201c}fleet\u{201d}\u{2026}";
    assert_eq!(
        support::declared(&window, Region::Standing).as_deref(),
        Some(searching)
    );
    // What shows still is marked for what it was found by.
    let first = window.app().page().find(&row(1)).unwrap();
    assert_eq!(first.name, "ghost-1.pdf");
    assert!(marked(&window).len() > 6);
    let list = support::whole(&window, &Id::Region(Region::Listed));
    window.point(Point::new(list.center().x, list.center().y));
    window.frame();
    scroll(&mut window, -900.0);
    assert!(!shows(&window, &row(1)));
    window.app_mut().app.feed_mut().answer = many;
    rest(&mut window);
    assert_eq!(
        window.app().page().find(&row(1)).unwrap().name,
        "fleet-1.pdf"
    );
    let first = window.app().whole(&row(1));
    assert!(first.is_some(), "it starts at the top");
    assert!(marked(&window).len() > 6, "for its own words");
}

#[test]
fn the_filters_of_a_search_open_under_the_name_the_web_gives_them() {
    let refuses: Answers = |request| {
        let detail = "query route[in]: no such route".to_owned();
        let refused = vec![0];
        let is_search = matches!(request, Request::Search(_));
        is_search.then_some(Answer::Search(Err(Error::Conditions { refused, detail })))
    };
    let mut window = at("?q=ghost&route%5Bin%5D=audio", refuses, WIDE);
    let filters = support::whole(&window, &Id::View(InView::Filters));
    window.click(filters.center());
    rest(&mut window);
    assert!(painted(&window, "Conditions").is_some());
    assert!(painted(&window, "Refused").is_some(), "the one it refused");
    press(&mut window, Key::Escape);
    assert_eq!(window.app().focus(), Some(&Id::View(InView::Filters)));
    let page = window.app().page();
    assert!(page.find(&Id::Dialog(InDialog::Confirm)).is_none());
}

/// Its row has the number of the condition, which a tool is told with each word.
#[test]
fn a_word_to_check_is_that_word_alone_to_the_eye_and_has_its_condition_for_a_tool() {
    let mut window = at("?q=ghost&type%5Bin%5D=file", many, PHONE);
    window.click(support::whole(&window, &Id::View(InView::Filters)).center());
    rest(&mut window);
    let file = Id::Dialog(InDialog::Filter(InFilter::Word(0, "file")));
    let heard = window.told(|heard| {
        let node = heard.nodes.get(&node_id(&file)).unwrap();
        (node.checked, node.label.clone())
    });
    let name = "file, condition 1".to_owned();
    assert_eq!(heard, (Some(true), Some(name.as_str().into())));
    assert!(painted(&window, "file").is_some() && painted(&window, &name).is_none());
}

mod stress {
    use super::*;
    use std::time::{Duration, Instant};

    /// As many as show, each with as much of its text as shows, and the words in it as often as they can be.
    fn most(request: &Request) -> Option<Answer> {
        let Request::Search(search) = request else {
            return None;
        };
        let matches = (1..=200).map(|it| {
            let name = format!("a {it}-a-name-that-goes-on-for-longer-than-a-phone-is-wide.pdf");
            one(it, Some(&name), &"a word ".repeat(28))
        });
        Some(Answer::Search(Ok(found(search, matches.collect()))))
    }

    /// The frame that first shows the most and longest matches, and each frame as they scroll, with a tool listening, take
    /// no more than gate 2's 4 ms (docs/foundation-proof.md) on the drawing thread. Each is the least of five runs, since
    /// whatever else the machine does only adds to them. A measure, so it runs alone and in release: `mise run stress`.
    /// On 2026-12-23, on the development laptop: first 3.5 ms, scrolling median 0.64 ms, worst 0.76 ms at 1280.
    #[test]
    #[ignore = "a measure, in release"]
    fn the_most_matches_open_and_scroll_within_a_frame() {
        let run = |width: f32| {
            let mut window = at("?q=a", |_| None, (width, 720.0));
            window.app_mut().app.feed_mut().answer = most;
            let began = Instant::now();
            window.frame();
            let first = began.elapsed();
            window.rest();
            window.point(support::whole(&window, &row(1)).center());
            window.frame();
            let mut frames: Vec<Duration> = Vec::new();
            for _ in 0..60 {
                window.wheel(Wheel {
                    points: -120.0,
                    ..Wheel::default()
                });
                let began = Instant::now();
                window.frame();
                frames.push(began.elapsed());
            }
            frames.sort();
            (first, frames[30], frames[59])
        };
        for width in [1280.0, 390.0] {
            let five: Vec<_> = (0..5).map(|_| run(width)).collect();
            let first = five.iter().map(|it| it.0).min().unwrap();
            let middle = five.iter().map(|it| it.1).min().unwrap();
            let worst = five.iter().map(|it| it.2).min().unwrap();
            eprintln!(
                "200 matches at {width}: first {first:?}; scrolling median {middle:?}, worst {worst:?}"
            );
            let limit = native_contract::time_limit(Duration::from_millis(4));
            assert!(first < limit, "first: {first:?}");
            assert!(worst < limit, "scrolling: {worst:?}");
        }
    }
}
