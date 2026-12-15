use super::*;

#[test]
fn a_title_is_folded_onto_one_line() {
    let post = Post::new("  Release\n2.0\t is   out ", "text").unwrap();
    assert_eq!(post.title(), "Release 2.0 is out");
    assert_eq!(post.markdown(), "text");
    assert_eq!(post.link_url(), None);
    assert_eq!(post.color_value(), None);
    assert_eq!(post.at(), None);
    assert_eq!(post.idempotency_key(), None);
}

#[test]
fn a_title_of_nothing_but_white_space_is_refused() {
    for title in ["", " ", "\n\t "] {
        assert_eq!(
            Post::new(title, "text").unwrap_err().reason(),
            Kind::NoTitle
        );
    }
}

#[test]
fn a_link_is_a_web_address_written_as_one() {
    let post = Post::new("t", "").unwrap();
    for taken in [
        "https://example.org",
        "http://example.org/a?b=c&d#e",
        "https://example.org/%C3%A9",
        "https://x",
    ] {
        let linked = post.clone().link(taken).unwrap();
        assert_eq!(linked.link_url(), Some(taken));
    }
    for refused in [
        "https://",
        "http://",
        "HTTPS://example.org",
        "ftp://example.org",
        "javascript:alert(1)",
        "mailto:a@example.org",
        "https://example.org/a b",
        "https://example.org/<b>",
        "https://example.org/>",
        "https://bücher.example",
        "https://example.org/\n",
        "example.org",
    ] {
        assert_eq!(
            post.clone().link(refused).unwrap_err().reason(),
            Kind::BadLink,
            "{refused}"
        );
    }
}

#[test]
fn a_colour_a_time_and_a_key_are_kept() {
    let at: Timestamp = "2026-10-31T12:00:00Z".parse().unwrap();
    let key = IdempotencyKey::new("post-1").unwrap();
    let post = Post::new("t", "")
        .unwrap()
        .color(0xE3, 0x9A, 0x26)
        .time(at)
        .key(&key);
    assert_eq!(post.color_value(), Some(0x00E3_9A26));
    assert_eq!(post.at(), Some(at));
    assert_eq!(post.idempotency_key(), Some(&key));
}

#[test]
fn buttons_are_kept_in_the_order_given() {
    let read = crate::Button::link("Read", "https://example.org").unwrap();
    let go = crate::Button::action("Go", "go", crate::Style::Primary).unwrap();
    let post = Post::new("t", "x")
        .unwrap()
        .button(read.clone())
        .button(go.clone());
    assert_eq!(post.buttons(), [read, go]);
    assert_eq!(Post::new("t", "x").unwrap().buttons(), []);
}

#[test]
fn a_route_is_written_as_a_marker_is() {
    let post = Post::new("t", "x").unwrap();
    assert_eq!(post.routed_as(), None);
    let post = post.route("stable_2-x").unwrap();
    assert_eq!(post.routed_as(), Some("stable_2-x"));
    let longest = "r".repeat(crate::MOST_MARKER_BYTES);
    assert!(Post::new("t", "x").unwrap().route(&longest).is_ok());
    for route in ["", "Stable", "a.b", "a b", &format!("{longest}r")] {
        let error = Post::new("t", "x").unwrap().route(route).unwrap_err();
        assert_eq!(error.reason(), Kind::BadMarker, "{route}");
    }
}

#[test]
fn a_footer_is_kept_as_it_is_given() {
    let post = Post::new("t", "x").unwrap();
    assert_eq!(post.footer_text(), None);
    let post = post.footer("Answer with `/ack`.");
    assert_eq!(post.footer_text(), Some("Answer with `/ack`."));
}
