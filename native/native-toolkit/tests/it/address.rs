//! Which links a browser is opened for.

use native_toolkit::WebAddress;

#[test]
fn a_page_of_the_web_is_an_address_and_nothing_else_is() {
    for page in [
        "https://example.com",
        "HTTP://a.example/b?c=d#e",
        "https://[::1]:8080/x",
        "https://例え.jp/",
    ] {
        assert_eq!(
            WebAddress::read(page)
                .map(|it| it.as_str().to_owned())
                .as_deref(),
            Some(page)
        );
    }
    for other in [
        "",
        "example.com",
        "/contexts/1",
        "item:carrier",
        "file:///etc/passwd",
        "file://host/share",
        "javascript:alert(1)",
        "mailto:a@b.c",
        "ftp://a.example",
        "https:/a",
        "https://",
        "https:// a",
        "https://-x",
        "https:///a",
        "https://a\nb",
        "https://a b",
        " https://a.example",
        "xhttps://a.example",
        "ssh://a.example",
        "data://text",
    ] {
        assert_eq!(WebAddress::read(other), None, "{other:?}");
    }
}
