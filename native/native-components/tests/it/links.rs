//! A link in an answer, whose text anyone may have written: which is one to follow, and what a person is shown of it.

#![allow(clippy::unwrap_used, reason = "a test fails where one does")]

use crate::reading::{self, Id, Window, arrive, frames, open, painted, shown};
use native_contract::{Driver, Ink, Mark, Painted};
use native_interface::aria::Role;
use native_markdown::{Citations, Cited, Content, Form, Speaker};
use native_surface::Rect;

on_each_backend!(
    a_link_that_can_t_be_followed_is_its_words_as_text,
    what_is_told_of_a_link_is_the_address_as_it_is_opened,
    a_citation_is_told_as_the_app_says_and_a_page_by_its_address,
    a_long_host_is_told_whole_and_in_sight,
    where_a_link_leads_shows_at_once_by_pointer_and_by_keyboard,
    a_link_around_an_image_is_one_link_or_none_to_everyone,
);

/// An answer that holds a link with these words, in a window of this size.
fn answer<D: Driver<Window>>(size: (f32, f32), before: &str, words: &str, target: &str) -> D {
    let mut transcript = reading::transcript();
    let message = transcript.add(Speaker::Answer);
    transcript.push(message, &format!("{before}See [{words}](<{target}>)."));
    let mut reading: D = open(size, transcript);
    frames(&mut reading, 3);
    reading
}

/// Where the links lead that a tool is told of.
fn told(reading: &impl Driver<Window>) -> Vec<Option<String>> {
    reading.told(|heard| {
        let links = heard.nodes.values().filter(|it| it.role == Role::Link);
        links.map(|it| it.url.clone()).collect()
    })
}

/// Whether letters are drawn in a link's color.
fn is_colored(reading: &impl Driver<Window>) -> bool {
    let color = shown(reading).theme.primary.ink;
    let is_link = |ink: &Ink| matches!(ink, Ink::Letters(letters) if letters.color == color);
    reading.screen().iter().any(|out| is_link(&out.what))
}

/// The texts that are painted.
fn texts(reading: &impl Driver<Window>) -> Vec<&Painted> {
    let marks = reading.app().marks().iter();
    let texts = marks.filter_map(|mark| match mark {
        Mark::Text(text) => Some(text),
        _ => None,
    });
    texts.collect()
}

/// Rests on the link's words, and returns the text that then shows and didn't before.
fn hint<D: Driver<Window>>(reading: &mut D, words: &str) -> Option<(String, Rect)> {
    let before = texts(reading).len();
    let at = painted(reading).find(words);
    reading.point(at);
    frames(reading, 60);
    let now = texts(reading);
    let last = now.last().filter(|_| now.len() > before)?;
    Some((last.text.clone(), last.rect))
}

fn a_link_that_can_t_be_followed_is_its_words_as_text<D: Driver<Window>>() {
    let long = format!("https://a.example/{}", "a".repeat(100_000));
    let own = format!("/{}", "a".repeat(200));
    let cases = [
        ("the page", "https://a.example/", true),
        ("the page", "/doc/1", true),
        ("https://a.example/b", "https://a.example/", true),
        ("https://a.example", "https://www.a.example/", true),
        ("https://www.a.example", "https://a.example/", true),
        ("the page", "https://[zz]/../../etc/passwd", false),
        ("the page", "file:///etc/passwd", false),
        ("the page", "javascript:alert(1)", false),
        ("the page", "mailto:a@a.example", false),
        ("the page", "//a.example/", false),
        ("the page", "doc", false),
        ("the page", "", false),
        ("the page", "https://bank.example@evil.example/", false),
        ("the page", "https://a.example/\u{202E}b", false),
        ("the page", "/doc/\u{202E}b", false),
        ("the page", &long, false),
        ("the page", &own, false),
        ("https://bank.example", "https://evil.example/", false),
        ("https://ba*nk.exa*mple", "https://evil.example/", false),
        ("https://bank.example", "/doc/1", false),
    ];
    for (words, target, is_link) in cases {
        let of = &target[..target.len().min(50)];
        let mut reading: D = answer((820.0, 500.0), "", words, target);
        let plain = words.replace('*', "");
        assert!(
            texts(&reading)
                .iter()
                .any(|it| it.text == format!("See {plain}.")),
            "{of}: its words are shown"
        );
        assert_eq!(told(&reading).len(), usize::from(is_link), "{of}: told");
        assert_eq!(is_colored(&reading), is_link, "{of}: colored");
        let (start, end) = plain.split_at(3);
        let letters = format!("{start}|{end}");
        let hint = hint(&mut reading, &letters);
        assert_eq!(hint.is_some(), is_link, "{of}: {hint:?}");
        let at = painted(&reading).find(&letters);
        reading.click(at);
        reading.frame();
        assert_eq!(shown(&reading).opened.len(), usize::from(is_link), "{of}");
        for _ in 0..4 {
            reading.tab(false);
            reading.frame();
            let focus = reading.app().focus();
            assert!(is_link || !matches!(focus, Some(Id::Link(_))), "{of}: Tab");
        }
    }
}

fn what_is_told_of_a_link_is_the_address_as_it_is_opened<D: Driver<Window>>() {
    let path = "b".repeat(300);
    let long = format!("https://a.example/{path}");
    let cut = format!("https://a.example/{}…", &path[..182]);
    let cases = [
        (
            "https://раypal.example",
            "https://xn--ypal-43d9g.example/",
            "https://xn--ypal-43d9g.example/",
        ),
        (
            "HTTPS://A.example:443/б",
            "https://a.example/%D0%B1",
            "https://a.example/%D0%B1",
        ),
        (&long, &long, &cut),
        ("/doc/1", "/doc/1", "/doc/1"),
    ];
    for (target, url, says) in cases {
        let mut reading: D = answer((820.0, 500.0), "", "the page", target);
        assert_eq!(told(&reading), [Some(url.to_owned())]);
        let hint = hint(&mut reading, "the p|age").unwrap();
        assert_eq!(hint.0, says);
        assert!(shown(&reading).opened.is_empty(), "nobody followed it");
        let at = painted(&reading).find("the p|age");
        reading.click(at);
        reading.frame();
        assert_eq!(shown(&reading).opened, [url], "what opens is what was told");
    }
}

fn a_citation_is_told_as_the_app_says_and_a_page_by_its_address<D: Driver<Window>>() {
    let page = "https://a.example/";
    for (target, says) in [("/doc/1", "notes.pdf"), (page, page)] {
        let cited = Cited {
            target: target.into(),
            about: Some("notes.pdf".into()),
        };
        let citations: Citations = [("h1", cited)].into_iter().collect();
        let mut transcript = reading::transcript();
        let message = transcript.add(Speaker::Answer);
        let content = Content {
            speaker: Speaker::Answer,
            title: None,
            text: (Form::Markdown, "So it is [h1]."),
            citations: &citations,
        };
        transcript.set(message, &content);
        let mut reading: D = open((820.0, 500.0), transcript);
        frames(&mut reading, 3);
        assert_eq!(told(&reading), [Some(target.to_owned())]);
        let about = reading.told(|heard| {
            let mut links = heard.nodes.values().filter(|it| it.role == Role::Link);
            links.next().and_then(|it| it.description.clone())
        });
        let is_own = target != page;
        assert_eq!(about.as_deref(), is_own.then_some("notes.pdf"));
        assert_eq!(hint(&mut reading, "[h|1]").unwrap().0, says);
    }
}

fn a_long_host_is_told_whole_and_in_sight<D: Driver<Window>>() {
    let label = "w".repeat(63);
    let host = [&label[..], &label, &label, &label[..61]].join(".");
    let target = format!("https://{host}/{}", "b".repeat(300));
    // So that the hint has room neither beneath the link nor above it.
    let (wide, high) = (320.0, 260.0);
    let mut reading: D = answer((wide, high), "A line.\n\nAnother.\n\n", "the page", &target);
    let (says, rect) = hint(&mut reading, "the p|age").unwrap();
    assert_eq!(says, format!("https://{host}/…"));
    assert!(rect.height() > high / 2.0, "{rect:?} has room by the link");
    let window = Rect::new(0.0, 0.0, wide, high);
    assert_eq!(rect.cut(&window), rect, "it shows whole");
}

fn where_a_link_leads_shows_at_once_by_pointer_and_by_keyboard<D: Driver<Window>>() {
    let page = "https://a.example/";
    let is_shown = |reading: &D| texts(reading).iter().any(|it| it.text == page);
    // The few frames in which a window takes in where the pointer or the focus is, far from half a second.
    let shows = |reading: &mut D| {
        (0..4).any(|_| {
            reading.frame();
            is_shown(reading)
        })
    };
    let mut reading: D = answer((820.0, 500.0), "", "the page", page);
    assert!(!is_shown(&reading));
    let at = painted(&reading).find("the p|age");
    reading.point(at);
    assert!(shows(&mut reading), "by the pointer");
    // One who selects across it reads what is beneath.
    let from = painted(&reading).find("S|ee");
    reading.point(from);
    reading.button(from, false, true);
    reading.frame();
    reading.point(at);
    assert!(!shows(&mut reading), "in a drag");
    reading.button(at, false, false);
    assert!(shows(&mut reading), "after it");
    let mut reading: D = answer((820.0, 500.0), "", "the page", page);
    arrive(&mut reading);
    reading.tab(false);
    assert!(shows(&mut reading), "by the keyboard");
    assert!(matches!(reading.app().focus(), Some(Id::Link(_))));
}

/// Drawn, given to the keyboard, told to a tool and shown its target, or none of them.
fn a_link_around_an_image_is_one_link_or_none_to_everyone<D: Driver<Window>>() {
    // Its words name the address in the text, in the image, or half in each.
    let shapes = [
        ("[ADDRESS ![red door](p.png) more](<TARGET>)", "red| door"),
        ("[red ![ADDRESS](p.png) door](<TARGET>)", "r|ed"),
        ("[![red ADDRESS door](p.png)](<TARGET>)", "r|ed"),
        (
            "[https://![a.example](p.png)/ red door](<TARGET>)",
            "red| door",
        ),
        ("[red ![https://a](p.png).example/ door](<TARGET>)", "door|"),
        ("- [red ![ADDRESS](p.png) door](<TARGET>)", "r|ed"),
        ("# [red ![ADDRESS](p.png) door](<TARGET>)", "r|ed"),
        ("| [red ![ADDRESS](p.png) door](<TARGET>) |\n|--|", "r|ed"),
        ("[red\\\n![ADDRESS](p.png)\\\ndoor](<TARGET>)", "r|ed"),
    ];
    for (shape, letters) in shapes {
        for (target, is_link) in [
            ("https://a.example/", true),
            ("https://evil.example/", false),
        ] {
            let text = shape.replace("ADDRESS", "https://a.example/");
            let text = text.replace("TARGET", target);
            let mut transcript = reading::transcript();
            let message = transcript.add(Speaker::Answer);
            transcript.push(message, &text);
            let mut reading: D = open((820.0, 500.0), transcript);
            frames(&mut reading, 3);
            assert_eq!(told(&reading).len(), usize::from(is_link), "{text}: told");
            assert_eq!(is_colored(&reading), is_link, "{text}: drawn");
            let hint = hint(&mut reading, letters);
            let hint = hint.map(|it| it.0);
            assert_eq!(hint.as_deref(), is_link.then_some(target), "{text}: shown");
            let at = painted(&reading).find(letters);
            reading.click(at);
            reading.frame();
            assert_eq!(shown(&reading).opened.len(), usize::from(is_link), "{text}");
        }
    }
}
