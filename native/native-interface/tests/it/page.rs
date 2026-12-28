//! A page of controls, read without a window: where Tab goes, what a press and a click mean, what is covered, and what a
//! page says of its regions, lists and layers.

use native_interface::aria::{Node, Role};
use native_interface::{
    Control, Entry, Key, Kind, Many, Modifiers, Press, Shortcut, Slider, Stop, Tells, Text, node_id,
};

type Page<'a> = native_interface::Page<'a, &'static str, &'static str, ()>;

/// A control's rows, of which some may be passed by, or one alone be a stop.
struct Rows {
    ids: Vec<&'static str>,
    passed: Vec<usize>,
    stop: Option<usize>,
}

impl Many<&'static str, &'static str> for Rows {
    fn count(&self) -> usize {
        self.ids.len()
    }
    fn id(&self, index: usize) -> &'static str {
        self.ids[index]
    }
    fn index(&self, id: &&'static str) -> Option<usize> {
        self.ids.iter().position(|own| own == id)
    }
    fn control(&self, index: usize) -> Control<&'static str> {
        Control::button(self.ids[index], self.ids[index])
    }
    fn version(&self) -> u64 {
        0
    }
    fn stop(&self) -> Option<usize> {
        self.stop
    }
    fn is_passed(&self, index: usize) -> bool {
        self.passed.contains(&index)
    }
}

fn region(name: &str) -> Control<&'static str> {
    Control::inert(name, Role::Region)
}

/// Every place that Tab comes to from here, until it is back.
fn round(page: &Page<'_>, from: &'static str, back: bool) -> Vec<&'static str> {
    let mut seen = vec![from];
    let mut at = from;
    while let Some(next) = page.next(&at, back) {
        assert!(seen.len() < 20, "Tab never comes back to {from}: {seen:?}");
        if next == from {
            break;
        }
        seen.push(next);
        at = next;
    }
    seen
}

fn held(press: impl Into<Press>) -> Press {
    Press {
        repeated: true,
        ..press.into()
    }
}

#[test]
fn tab_goes_from_stop_to_stop_as_they_are_declared_and_round_again() {
    let mut page = Page::default();
    page.add("save", Control::button("Save", "save"));
    let mut heading = Control::inert("Files", Role::Heading);
    heading.stop = Stop::Program;
    page.add("heading", heading);
    page.add("note", Control::inert("A note", Role::Text));
    let ids = vec!["one", "words", "two"];
    let (passed, stop) = (vec![1], None);
    page.add_many("links", Rows { ids, passed, stop });
    let ids = vec!["root", "leaf"];
    let (passed, stop) = (vec![], Some(1));
    page.add_many("tree", Rows { ids, passed, stop });

    assert_eq!(page.stops(), 4);
    assert_eq!(round(&page, "save", false), ["save", "one", "two", "leaf"]);
    assert_eq!(round(&page, "save", true), ["save", "leaf", "two", "one"]);
    // The program may send the focus to a heading, and Tab goes on from there to what follows.
    assert_eq!(page.next(&"heading", false), Some("one"));
    assert_eq!(page.next(&"heading", true), Some("save"));
    assert_eq!(page.place(&"note"), None);
    assert_eq!(page.place(&"words"), None);
    // A tree is one stop, wherever in it the focus is.
    assert_eq!(page.place(&"root"), page.place(&"leaf"));
}

#[test]
fn a_detour_takes_tab_forward_alone_and_only_where_it_leads_to_a_stop() {
    let mut page = Page::default();
    for id in ["one", "two", "three"] {
        page.add(id, Control::button(id, id));
    }
    page.detour("one", "three");
    page.detour("two", "gone");
    assert_eq!(page.next(&"one", false), Some("three"));
    assert_eq!(page.next(&"two", true), Some("one"));
    assert_eq!(page.next(&"two", false), Some("three"));
    assert_eq!(page.detour_from(&"one"), Some(&"three"));
    assert_eq!(page.detour_from(&"three"), None);
}

#[test]
fn what_is_covered_is_there_and_can_t_be_reached_and_says_why() {
    let mut page = Page::default();
    page.cover(Some("A dialog is open".to_owned()));
    page.hear(Key::Char('k').into(), "search");
    page.open("list", region("List"), vec![]);
    page.add("under", Control::button("Under", "under"));
    page.close();
    page.cover(None);
    page.add("over", Control::button("Over", "over"));

    let under = page.find(&"under").unwrap();
    assert_eq!(under.refused.as_deref(), Some("A dialog is open"));
    assert_eq!(under.stop, Stop::Never);
    assert!(page.covers(&"under") && page.covers(&"list") && !page.covers(&"over"));
    assert_eq!(page.clicked(&"under"), None);
    assert_eq!(page.pressed(&"under", &Key::Enter.into()), None);
    assert_eq!(page.place(&"under"), None);
    assert_eq!(page.resolve(&"list"), None);
    assert_eq!((page.stops(), page.stop(0)), (1, Some("over")));
    assert_eq!(page.pressed(&"over", &Key::Char('k').into()), None);
    let covers = page.entries().map(|(_, cover)| cover.is_some());
    assert_eq!(covers.collect::<Vec<_>>(), [true, true, true, false]);
}

#[test]
fn a_press_is_the_control_s_then_its_regions_from_the_innermost_then_the_page_s() {
    let press = |key: Key| Press::from(key);
    let mut page = Page::default();
    page.leave = Some("leave");
    page.hear(press(Key::Down), "page down");
    page.hear_last("outer", press(Key::Escape), "never, since Escape leaves");
    page.hear_last("outer", press(Key::Home), "last");
    let keys = vec![(press(Key::Down), "outer"), (press(Key::Up), "outer")];
    page.open("outer", region("Outer"), keys);
    let keys = vec![(held(Key::Down), "inner"), (press(Key::Enter), "inner")];
    page.open("inner", region("Inner"), keys);
    page.add("save", Control::button("Save", "save"));
    let field = Kind::Field { submit: "send" };
    page.add("field", Control::new("Message", field));
    page.close();
    page.close();
    page.add("beside", Control::button("Beside", "beside"));

    assert_eq!(page.pressed(&"save", &press(Key::Enter)), Some("save"));
    assert_eq!(page.pressed(&"save", &press(Key::Down)), Some("inner"));
    assert_eq!(page.pressed(&"save", &press(Key::Up)), Some("outer"));
    assert_eq!(page.pressed(&"save", &press(Key::Home)), Some("last"));
    assert_eq!(page.pressed(&"save", &press(Key::Escape)), Some("leave"));
    assert_eq!(
        page.pressed(&"beside", &press(Key::Down)),
        Some("page down")
    );
    assert_eq!(page.pressed(&"beside", &press(Key::Home)), None);
    // Held, a key goes on only where that was declared, and never presses a button again.
    assert_eq!(page.pressed(&"save", &held(Key::Down)), Some("inner"));
    assert_eq!(page.pressed(&"save", &held(Key::Up)), None);
    assert_eq!(page.pressed(&"save", &held(Key::Enter)), None);
    // A field's arrows are its own, and what it sends is by Enter.
    assert_eq!(page.pressed(&"field", &press(Key::Down)), None);
    assert_eq!(page.pressed(&"field", &press(Key::Enter)), Some("send"));
    assert_eq!(page.keys().count(), 5);
}

#[test]
fn a_control_that_is_refused_sends_nothing_and_its_key_means_nothing_else() {
    let mut page = Page::default();
    page.open(
        "around",
        region("Around"),
        vec![(Key::Enter.into(), "around")],
    );
    let mut save = Control::button("Save", "save");
    save.refused = Some("Nothing has changed".to_owned());
    page.add("save", save);
    page.close();
    assert_eq!(page.pressed(&"save", &Key::Enter.into()), None);
    assert_eq!(page.clicked(&"save"), None);
    // Nor does the key mean anything else while it is held down.
    assert_eq!(page.pressed(&"save", &held(Key::Enter)), None);
}

#[test]
fn a_region_gives_the_focus_to_the_first_in_it_that_can_have_it() {
    let mut page = Page::default();
    page.add("before", Control::button("Before", "before"));
    page.open("outer", region("Outer"), vec![]);
    page.add("text", Control::inert("Text", Role::Text));
    page.open("empty", region("Empty"), vec![]);
    page.close();
    page.open("inner", region("Inner"), vec![]);
    page.add("first", Control::button("First", "first"));
    page.close();
    page.close();
    assert_eq!(page.resolve(&"outer"), Some("first"));
    assert_eq!(page.resolve(&"first"), Some("first"));
    assert_eq!(page.resolve(&"empty"), None);
    assert_eq!(page.resolve(&"gone"), None);
    assert_eq!(page.ids()[1..4], [(0, "outer"), (1, "text"), (1, "empty")]);

    // A region that is a stop itself has it before what is in it.
    let mut page = Page::default();
    page.open("outer", region("Outer"), vec![]);
    let mut list = region("List");
    list.stop = Stop::Tab;
    page.open("list", list, vec![]);
    page.add("in it", Control::button("In it", "in it"));
    page.close();
    page.close();
    assert_eq!(page.resolve(&"outer"), Some("list"));

    // What follows a region is none of what is in it, however deep that goes.
    let mut page = Page::default();
    page.open("outer", region("Outer"), vec![]);
    page.open("empty", region("Empty"), vec![]);
    page.close();
    page.add("text", Control::inert("Text", Role::Text));
    page.close();
    page.add("after", Control::button("After", "after"));
    assert_eq!(page.resolve(&"outer"), None);
    let depths = page.ids().into_iter().map(|(deep, _)| deep);
    assert_eq!(depths.collect::<Vec<_>>(), [0, 1, 1, 0]);
}

#[test]
fn the_controls_of_a_region_are_others_with_its_next_generation() {
    let page = |generation| {
        let mut page = Page::default();
        page.open("outlet", region("Outlet"), vec![]);
        page.add("in", Control::button("In", "in"));
        page.close();
        page.add("out", Control::button("Out", "out"));
        page.generation("outlet", generation);
        page
    };
    let (one, two) = (page(1), page(2));
    let inside = one.which(&"in");
    assert!(one.is_same(&"in", &inside) && !two.is_same(&"in", &inside));
    assert!(!two.has_regions_of(&inside));
    assert!(two.is_same(&"out", &one.which(&"out")));
    assert!(one.is_as_on(&"in", one.generations(), None));
    assert!(!two.is_as_on(&"in", one.generations(), None));
}

/// Where there is nothing to press for, as while it is refused, that is no other control.
#[test]
fn a_control_that_means_something_else_is_another_in_the_same_regions() {
    let page = |meaning| {
        let mut page = Page::default();
        let button = Control::button("In", "in");
        page.add("in", Control { meaning, ..button });
        page
    };
    let meanings = [None, Some(1), Some(2)];
    for before in meanings {
        for now in meanings {
            let (one, two) = (page(before), page(now));
            let which = one.which(&"in");
            let is_same = before == now || before.is_none() || now.is_none();
            assert_eq!(two.is_same(&"in", &which), is_same, "{before:?}, {now:?}");
            assert_eq!(two.is_as_on(&"in", &[], before), is_same);
            assert!(two.has_regions_of(&which));
        }
    }
}

#[test]
fn a_page_says_which_lists_scroll_a_control_and_whose_end_no_stop_reaches() {
    let mut page = Page::default();
    page.open("outer", region("Outer"), vec![]);
    page.scrolls("body");
    page.add("top", Control::button("Top", "top"));
    page.open("inner", region("Inner"), vec![]);
    let ids = vec!["row", "words"];
    let (passed, stop) = (vec![1], None);
    page.add_many("rows", Rows { ids, passed, stop });
    page.close();
    page.add("bottom", Control::inert("Bottom", Role::Text));
    page.close();

    assert_eq!(page.scroller_of(&"row"), Some("body"));
    assert_eq!(
        page.reach(&"row"),
        (vec!["outer", "inner"], vec!["rows", "body"])
    );
    assert_eq!(page.reach(&"top").1, ["body"]);
    // Only a stop that is drawn as low as the end reaches it, and text is none.
    assert!(page.is_end_unreached("body", ["bottom"].iter()));
    assert!(!page.is_end_unreached("body", ["bottom", "top"].iter()));
    assert!(!page.is_end_unreached("no such list", ["bottom"].iter()));
    assert_eq!(page.place(&"outer"), None);
    // One that isn't there is no stop's.
    let used = page.used(&["no such list", "body"]);
    assert_eq!(used.place(&"outer"), Some(0));
    assert_eq!(used.place(&"inner"), None);
}

#[test]
fn a_list_of_controls_is_reached_by_its_last_and_others_by_what_is_in_their_region() {
    let rows = |passed| {
        let mut page = Page::default();
        page.open("list", region("List"), vec![]);
        page.open("head", region("Head"), vec![]);
        page.close();
        page.scrolls("body");
        let (ids, stop) = (vec!["one", "two"], None);
        page.add_many("rows", Rows { ids, passed, stop });
        page.scrolls("rows");
        page.close();
        page.add("after", Control::button("After", "after"));
        page
    };
    // Whether or not the last is drawn, Tab comes to it, unless it is one that Tab passes by.
    assert!(!rows(vec![0]).is_end_unreached("rows", [].iter()));
    assert!(rows(vec![1]).is_end_unreached("rows", ["one"].iter()));
    // Of another list's region its rows are stops as any, and what stands after the region is none.
    let page = rows(vec![]);
    assert!(!page.is_end_unreached("body", ["two"].iter()));
    assert!(page.is_end_unreached("body", ["after"].iter()));
    assert_eq!(page.reach(&"list").0, ["list"]);
    let mut own = Page::default();
    let mut list = region("List");
    list.stop = Stop::Tab;
    own.open("list", list, vec![]);
    own.scrolls("body");
    own.close();
    // One that is a stop by itself has its own keys.
    assert!(!own.is_end_unreached("body", [].iter()));
}

#[test]
fn a_page_says_which_layers_lie_over_it_and_what_a_click_sends() {
    let mut page = Page::default();
    page.layer("drawer", 1, None);
    page.layer("dialog", 7, Some("cancel"));
    let layers = page.layers().iter().map(|it| (it.id, it.key, it.first));
    let due = [("drawer", 1, None), ("dialog", 7, Some("cancel"))];
    assert_eq!(layers.collect::<Vec<_>>(), due);
    page.add("save", Control::button("Save", "save"));
    assert_eq!(page.clicked(&"save"), Some("save"));
}

#[test]
fn entries_tell_all_that_was_declared_in_its_order() {
    let mut page = Page::default();
    page.open("region", region("Region"), vec![]);
    page.scrolls("body");
    page.add("save", Control::button("Save", "save"));
    page.close();
    let ids = vec!["row"];
    let (passed, stop) = (vec![], None);
    page.add_many("rows", Rows { ids, passed, stop });
    let said = page.entries().map(|(entry, _)| match entry {
        Entry::Open(id, _) => format!("open {id}"),
        Entry::Close => "close".to_owned(),
        Entry::One(id, _) => id.to_string(),
        Entry::Part(id, _) => format!("part {id}"),
        Entry::List(list, many) => format!("{list} of {}", many.count()),
        Entry::Scrolls(list) => format!("in {list}"),
    });
    let said: Vec<_> = said.collect();
    assert_eq!(
        said,
        ["open region", "in body", "save", "close", "rows of 1"]
    );
}

#[test]
fn a_node_names_its_control_and_an_option_the_choice_it_is_of() {
    let mut page = Page::default();
    let options = vec![("One".to_owned(), "one"), ("Two".to_owned(), "two")];
    let (chosen, keys) = (Some(0), vec![]);
    let choice = Kind::Choice {
        chosen,
        options,
        keys,
    };
    page.add("choice", Control::new("How many", choice));
    let two = native_interface::option_id(&"choice", 1);
    assert_eq!(page.named(node_id("choice")), Some("choice"));
    assert_eq!(page.named(two), Some("choice"));
    assert_eq!(page.picked(two), Some("two"));
    assert_eq!(page.picked(node_id("choice")), None);
    assert_eq!(page.named(node_id("gone")), None);
    let options = vec![native_interface::SelectOption::new("One", "one")];
    let chosen = None;
    let select = Kind::Select { chosen, options };
    page.add("select", Control::new("Which", select));
    let one = native_interface::option_id(&"select", 0);
    assert_eq!(page.named(one), Some("select"));
    let control = page.find(&"choice");
    let focus = native_interface::focus_node(&"choice", control.as_ref());
    assert_eq!(focus, native_interface::option_id(&"choice", 0));
}

#[test]
fn a_letter_with_a_modifier_is_no_shortcut() {
    let mut page = Page::default();
    page.add("save", Control::button("Save", "save"));
    let command = "find";
    let character = '/';
    page.shortcuts = vec![native_interface::Shortcut { character, command }];
    let mut press = Press::from(Key::Char('/'));
    assert_eq!(page.pressed(&"save", &press), Some("find"));
    press.modifiers = Modifiers {
        control: true,
        ..Modifiers::NONE
    };
    assert_eq!(page.pressed(&"save", &press), None);
}

/// A field keeps Home for itself, but what goes home in a browser goes home from it.
#[test]
fn alt_with_home_is_heard_from_a_field() {
    let mut page = Page::default();
    page.add(
        "field",
        Control::new("Message", Kind::Field { submit: "send" }),
    );
    let held = |alt, shift| Press {
        modifiers: Modifiers {
            alt,
            shift,
            ..Modifiers::NONE
        },
        ..Press::from(Key::Home)
    };
    let all = [(true, false), (false, false), (true, true)];
    for (alt, shift) in all {
        page.hear(held(alt, shift), "home");
    }
    let went = all.map(|(alt, shift)| page.pressed(&"field", &held(alt, shift)));
    assert_eq!(went, [Some("home"), None, None]);
}

#[test]
fn a_region_closed_twice_ends_nothing_more() {
    let mut page = Page::default();
    page.hear(Key::Char('k').into(), "search");
    page.open("outer", region("Outer"), vec![]);
    page.scrolls("body");
    page.close();
    page.close();
    page.open("next", region("Next"), vec![]);
    page.add("in it", Control::button("In it", "in it"));
    page.close();
    assert_eq!(page.ids(), [(0, "outer"), (0, "next"), (1, "in it")]);
    assert_eq!(page.resolve(&"outer"), None);
    assert_eq!(page.resolve(&"next"), Some("in it"));
    assert_eq!(page.reach(&"in it").0, ["next", "in it"]);
    assert!(page.is_end_unreached("body", ["in it"].iter()));
    assert_eq!(
        page.pressed(&"in it", &Key::Char('k').into()),
        Some("search")
    );
}

/// What a person sees in parts is one thing to a tool: its parts have names to be laid out by, and nothing more.
#[test]
fn a_text_of_several_parts_is_one_to_a_tool_and_no_stop() {
    let mut page: Page<'_> = Page::default();
    page.open("note", region("Note"), Vec::new());
    page.scrolls("body");
    page.add("before", Control::button("Before", "before"));
    page.text(
        "said",
        [("why", "Take care.".into()), ("what", "It goes.".into())],
    );
    page.add("after", Control::button("After", "after"));
    page.close();
    let ids: Vec<_> = page.ids().into_iter().map(|(_, id)| id).collect();
    assert_eq!(ids, ["note", "before", "said", "after"]);
    let node = page.find(&"said").map(|it| it.node());
    let whole = node.as_ref().and_then(Node::whole_value);
    assert_eq!(whole.as_deref(), Some("Take care.\nIt goes."));
    let told = node.map(|it| (it.role, it.value, it.texts));
    let texts = vec![Text::from("Take care."), Text::from("It goes.")];
    assert_eq!(told, Some((Role::Text, None, texts)));
    // A part is found by its name, where it is laid out, and is nowhere that a person goes.
    assert_eq!(
        page.find(&"what").map(|it| it.name),
        Some("It goes.".into())
    );
    assert_eq!((page.place(&"what"), page.place(&"said")), (None, None));
    // The pointer does come to it, and what scrolls it there is what scrolls the text.
    assert_eq!(page.reach(&"what"), (vec!["note", "what"], vec!["body"]));
    assert_eq!(round(&page, "before", false), ["before", "after"]);
}

#[test]
fn a_shared_text_is_equal_to_one_with_the_same_words() {
    let text = Text::from("one");
    assert_eq!(text, text.clone());
    assert_eq!(text, Text::from("one".to_owned()));
    assert_ne!(text, Text::from("two"));
    let copy = text.clone();
    assert!(std::ptr::eq(text.as_str(), copy.as_str()), "none is copied");
}

fn slider() -> Control<&'static str> {
    let slider = Slider {
        now: 1.0,
        ends: (0.0, 2.0),
        step: 1.0,
        leap: 1.0,
        said: String::new(),
        runs: false,
        tells: Tells::LetGo,
    };
    Control::new("Volume", Kind::Slider(slider))
}

/// A page with one slider, for which it may have a command.
fn slides(
    refused: Option<String>,
    slide: Option<native_interface::Slide<&'static str, &'static str>>,
) {
    let mut page = Page::default();
    let slider = slider();
    page.add("volume", Control { refused, ..slider });
    page.slide = slide;
    let _ = page.used(&[]);
}

#[test]
#[cfg_attr(
    debug_assertions,
    should_panic(expected = "a slider that can be used sends nothing")
)]
fn a_page_without_a_command_for_its_sliders_is_a_mistake() {
    slides(None, None);
}

#[test]
#[cfg_attr(
    debug_assertions,
    should_panic(expected = "a slider that can be used sends nothing")
)]
fn a_page_whose_command_is_for_other_sliders_is_a_mistake() {
    slides(None, Some(|id, _| (*id == "place").then_some("sought")));
}

#[test]
fn a_slider_needs_a_command_only_where_it_can_be_used() {
    slides(None, Some(|_, _| Some("turned")));
    slides(Some("It is being read".to_owned()), None);
}

/// A list whose one row is a slider.
struct Mixer;

impl Many<&'static str, &'static str> for Mixer {
    fn count(&self) -> usize {
        1
    }
    fn id(&self, _index: usize) -> &'static str {
        "volume"
    }
    fn index(&self, id: &&'static str) -> Option<usize> {
        (*id == "volume").then_some(0)
    }
    fn control(&self, _index: usize) -> Control<&'static str> {
        slider()
    }
    fn version(&self) -> u64 {
        0
    }
    fn stop(&self) -> Option<usize> {
        Some(0)
    }
}

/// The page as it is used doesn't make the rows to ask them, so it is found as a person moves it.
#[test]
#[cfg_attr(
    debug_assertions,
    should_panic(expected = "a slider that can be used sends nothing")
)]
fn a_slider_in_a_row_without_a_command_is_a_mistake_as_it_is_moved() {
    let mut page = Page::default();
    page.add_many("mixer", Mixer);
    page.slid(&"volume", 2.0);
}

/// The arrow that J is on a button of a page whose letters steer or don't, and which has this shortcut.
fn steers(steers: bool, shortcut: char) -> Key {
    let mut page = Page::default();
    page.add("ok", Control::button("OK", "ok"));
    page.steers = steers;
    page.shortcuts.push(Shortcut {
        character: shortcut,
        command: "go",
    });
    let page = page.used(&[]);
    page.steered(&"ok", Key::Char('j').into()).key
}

#[test]
fn a_letter_is_an_arrow_only_where_the_page_says_so() {
    assert_eq!(steers(true, 'd'), Key::Down);
    // With Shift it is another key.
    assert_eq!(steers(true, 'J'), Key::Down);
    assert_eq!(steers(false, 'j'), Key::Char('j'));
}

/// Who has chosen, and types on, would choose another by an arrow's letter, or be led away by a shortcut's.
#[test]
fn a_final_choice_hears_no_letter_and_another_choice_hears_all() {
    for is_final in [false, true] {
        let kind = Kind::Choice {
            options: vec![("Approve".into(), "yes"), ("Deny".into(), "no")],
            chosen: Some(0),
            keys: Vec::new(),
        };
        let mut page = Page::default();
        page.add(
            "verdict",
            Control {
                is_final,
                ..Control::new("Verdict", kind)
            },
        );
        page.steers = true;
        page.shortcuts.push(Shortcut {
            character: 's',
            command: "settings",
        });
        let page = page.used(&[]);
        let does = |key: Key| page.pressed(&"verdict", &page.steered(&"verdict", key.into()));
        assert_eq!(does(Key::Down), Some("no"));
        let by_letters = [does(Key::Char('j')), does(Key::Char('s'))];
        let expected = match is_final {
            true => [None, None],
            false => [Some("no"), Some("settings")],
        };
        assert_eq!(by_letters, expected, "final: {is_final}");
    }
}

#[test]
#[cfg_attr(
    debug_assertions,
    should_panic(expected = "a letter that stands for an arrow is a shortcut too")
)]
fn a_shortcut_by_a_letter_that_stands_for_an_arrow_is_a_mistake() {
    steers(true, 'j');
}

#[test]
fn a_group_that_takes_turns_leaves_those_before_it() {
    let mut page = Page::default();
    page.alternate(["send", "stop"]);
    page.alternate(["play", "place"]);
    for id in ["send", "stop", "play", "place"] {
        assert!(page.takes_turns(&id), "{id}");
    }
    assert!(page.take_turns(&"send", &"stop") && page.take_turns(&"place", &"play"));
    assert!(!page.take_turns(&"stop", &"play"));
}
