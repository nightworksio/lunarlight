use lunarlight_said::Says as _;

use super::*;

#[test]
fn a_page_of_this_machine_is_taken_as_a_browser_writes_it() {
    for (address, written) in [
        ("http://127.0.0.1:8080/", "http://127.0.0.1:8080/"),
        ("http://127.9.9.9/", "http://127.9.9.9/"),
        ("https://localhost", "https://localhost/"),
        (
            "http://notes.localhost:3000/a",
            "http://notes.localhost:3000/a",
        ),
        (
            "http://[::1]:8080/a?b=c&d=e#f",
            "http://[::1]:8080/a?b=c&d=e#f",
        ),
        // What a shell would read, and what would end an argument, is
        // escaped, or a character of the address like any other.
        (
            "http://localhost/ \"&calc.exe\"?a=\"b\"\n",
            "http://localhost/%20%22&calc.exe%22?a=%22b%22",
        ),
        // A browser reads this as 127.0.0.1, and so is it read here.
        ("http://2130706433/", "http://127.0.0.1/"),
    ] {
        let page = Page::new(address).unwrap();
        assert_eq!(page.address(), written, "{address:?}");
    }
}

#[test]
fn a_page_anywhere_else_is_refused_and_not_repeated() {
    for (address, refused) in [
        ("", PageError::Unreadable),
        ("127.0.0.1:8080", PageError::Unreadable),
        ("--help", PageError::Unreadable),
        ("file:///etc/passwd", PageError::Scheme),
        ("javascript:alert(1)", PageError::Scheme),
        ("http://user@localhost/", PageError::Login),
        ("http://:secret@localhost/", PageError::Login),
        ("http://localhost@example.com/", PageError::Login),
        ("https://example.com/", PageError::Elsewhere),
        ("http://localhost.example.com/", PageError::Elsewhere),
        ("http://notlocalhost/", PageError::Elsewhere),
        ("http://0.0.0.0:8080/", PageError::Elsewhere),
        ("http://198.51.100.1/", PageError::Elsewhere),
        ("http://[::]/", PageError::Elsewhere),
        ("http://[2001:db8::1]/", PageError::Elsewhere),
    ] {
        assert_eq!(Page::new(address), Err(refused), "{address:?}");
    }
}

#[test]
fn a_page_shows_where_it_is_and_not_what_its_address_carries() {
    let page = Page::new("http://127.0.0.1:8080/in?token=hunter2").unwrap();
    assert_eq!(
        format!("{page:?}"),
        r#"Page { scheme: "http", host: Some("127.0.0.1"), port: Some(8080), .. }"#
    );
}

#[test]
fn each_refusal_has_its_kind_and_its_sentence() {
    for (refused, kind, said) in [
        (
            PageError::Unreadable,
            "unreadable",
            "the page's address is no URL",
        ),
        (
            PageError::Scheme,
            "scheme",
            "the page's address is neither http nor https",
        ),
        (
            PageError::Login,
            "login",
            "the page's address carries a login",
        ),
        (
            PageError::Elsewhere,
            "elsewhere",
            "the page is at another machine than this one",
        ),
    ] {
        assert_eq!((refused.kind(), refused.to_string().as_str()), (kind, said));
        assert_eq!(refused.said().id(), format!("open.page.{kind}"));
    }
}
