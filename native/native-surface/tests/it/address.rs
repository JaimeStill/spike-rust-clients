//! Which links a browser is opened for, and what a person is shown of where one leads.

use native_surface::WebAddress;

/// What is opened for a link, where anything is.
fn opened(target: &str) -> Option<String> {
    WebAddress::read(target).map(|page| page.as_str().to_owned())
}

/// What a person is shown of it.
fn shown(target: &str) -> String {
    let page = WebAddress::read(target);
    page.map_or_else(|| panic!("{target:?} is refused"), |page| page.shown())
}

#[test]
fn a_page_of_the_web_is_an_address_and_nothing_else_is() {
    for (page, read) in [
        ("https://example.com", "https://example.com/"),
        ("HTTP://a.example/b?c=d#e", "http://a.example/b?c=d#e"),
        ("https://a.example:443/x", "https://a.example/x"),
        ("https://[::1]:8080/x", "https://[::1]:8080/x"),
        (
            "https://a.example/b c|d?e=<f>",
            "https://a.example/b%20c|d?e=%3Cf%3E",
        ),
        ("https://a.example/a@b", "https://a.example/a@b"),
    ] {
        assert_eq!(opened(page).as_deref(), Some(read), "{page:?}");
    }
    for other in [
        "",
        "example.com",
        "/contexts/1",
        "//example.com/a",
        "item:carrier",
        "file:///etc/passwd",
        "file://host/share",
        "javascript:alert(1)",
        "mailto:a@b.c",
        "ftp://a.example",
        "https:a.example",
        "https:/a",
        "https://",
        "https:// a",
        "https:///a",
        "https://a\nb",
        "https://a.example/\tb",
        "https://a b",
        " https://a.example",
        "https://a.example ",
        "xhttps://a.example",
        "ssh://a.example",
        "data://text",
    ] {
        assert_eq!(opened(other), None, "{other:?}");
    }
}

/// `webbrowser` takes what `url` can't read for the path of a file, and opens that.
#[test]
fn what_no_browser_can_read_isn_t_an_address() {
    for other in [
        "https://[zz]/../../etc/passwd",
        "https://a.example:99999/../..",
        "https://a.example:x/",
        "https://a<b/",
        "https://a^b/",
        "https://a|b/",
        "https://a%00b/",
        "https://a%2Fb/",
        "https://1.2.3.256/",
        "https://xn--a/",
    ] {
        assert_eq!(opened(other), None, "{other:?}");
    }
}

#[test]
fn an_address_that_reads_as_another_is_refused() {
    for other in [
        "https://bank.example@evil.example/",
        "https://bank.example:443@evil.example/",
        "https://@evil.example/",
        "https://:@evil.example/",
        "https://evil.example\\@bank.example/",
        "https://evil.example\\.bank.example/",
        "https:\\\\evil.example/",
        "https://evil.example/a\\b",
        "https://evil.example/?a\\b",
        "https://evil.example/#a\\b",
        "https://evil.example/\u{202E}moc.knab",
        "https://evil.example/?\u{2066}a",
        "https://ba\u{200B}nk.example/",
        "https://ba\u{AD}nk.example/",
        "https://bank.example/\u{FEFF}",
        "https://bank.example/\u{E0041}",
        "https://bank.example/\u{85}",
        "https://bank.example/\u{7F}",
        "https://bank.example/#\0",
    ] {
        assert_eq!(opened(other), None, "{other:?}");
    }
}

#[test]
fn what_is_shown_is_what_is_opened_in_letters_that_look_like_no_others() {
    for (target, page) in [
        ("https://例え.jp/", "https://xn--r8jz45g.jp/"),
        // Its first letters are Cyrillic.
        ("https://раypal.example/", "https://xn--ypal-43d9g.example/"),
        ("https://a.example/б", "https://a.example/%D0%B1"),
        (
            "https://a.example/%E2%80%AEb",
            "https://a.example/%E2%80%AEb",
        ),
        ("https://%65vil.example/", "https://evil.example/"),
        ("https://2130706433/", "https://127.0.0.1/"),
        ("https://a.example/b/../c", "https://a.example/c"),
    ] {
        assert_eq!(shown(target), page);
        assert_eq!(opened(target).as_deref(), Some(page));
    }
}

#[test]
fn a_long_address_shows_its_host_whole_and_one_too_long_is_refused() {
    let label = "a".repeat(63);
    let host = [&label[..], &label, &label, &label[..61]].join(".");
    assert_eq!(host.len(), 253);
    let start = format!("https://{host}/");
    let page = format!("{start}{}", "b".repeat(300));
    assert_eq!(shown(&page), format!("{start}…"));
    assert_eq!(opened(&page).as_deref(), Some(&page[..]));
    assert_eq!(opened(&format!("https://a.{host}/")), None, "a host");

    let start = "https://a.example/";
    let of = |length: usize| format!("{start}{}", "b".repeat(length - start.len()));
    assert_eq!(shown(&of(200)), of(200));
    assert_eq!(shown(&of(201)), format!("{}…", of(200)));
    let most = of(8000);
    assert_eq!(opened(&most).as_deref(), Some(&most[..]));
    assert_eq!(opened(&of(8001)), None);
    // Each of its letters is six once it is read.
    assert_eq!(opened(&format!("{start}{}", "б".repeat(2000))), None);
}

#[test]
fn words_that_claim_another_address_are_told_from_the_others() {
    let page = WebAddress::read("https://evil.example/a").unwrap();
    for words in [
        "the page",
        "node.js",
        "https://evil.example/b",
        "See (http://evil.example).",
        "https://EVIL.example/a…",
        "www.",
        "https://www.evil.example",
        "www.evil.example/b",
    ] {
        assert!(page.fits(words), "{words:?}");
    }
    for words in [
        "https://bank.example",
        "HTTPS://bank.example/a",
        "See (https://bank.example/a).",
        "www.bank.example",
        "https://bank.example@evil.example/",
        "https://ba\u{200B}nk.example",
        "https://evil.example or https://bank.example",
        "at:https://bank.example",
        "https://www.www.evil.example",
        "https://www2.evil.example",
        "https://wwwevil.example",
        "https://m.evil.example",
        "https://example",
    ] {
        assert!(!page.fits(words), "{words:?}");
    }
    let page = WebAddress::read("https://www.evil.example/a").unwrap();
    assert!(page.fits("https://evil.example"));
    assert!(page.fits("https://www.evil.example"));
    assert!(!page.fits("https://www.bank.example"));
}
