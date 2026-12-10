use super::*;

#[test]
fn a_new_profile_writes_plainly_with_every_sigil_broken_and_no_limit() {
    let profile = Profile::new(Escape::Entities, Links::Piped);
    assert_eq!(profile.escape(), Escape::Entities);
    assert_eq!(profile.links(), Links::Piped);
    assert_eq!(profile.heading, Heading::Bare);
    assert_eq!(profile.marks, Marks::default());
    assert_eq!(profile.fences, Fences::None);
    assert_eq!(profile.bullet, "- ");
    assert_eq!((profile.done.as_str(), profile.todo.as_str()), ("☑", "☐"));
    assert_eq!(profile.rule, "───");
    assert!(!profile.writes_html());
    assert_eq!(profile.broken_sigils(), ['@', '＠', '﹫', '#']);
    assert_eq!(profile.mention_prefixes(), Vec::<String>::new());
    assert_eq!(profile.measure(), Measure::Chars);
    assert_eq!((profile.first, profile.rest), (usize::MAX, usize::MAX));
    assert_eq!(profile.limits, Limits::default());
}

#[test]
fn each_setting_changes_its_own_and_keeps_the_rest() {
    let limits = Limits::default().bytes(10).depth(2);
    let profile = Profile::new(Escape::Backslash, Links::Shown)
        .heading(Heading::Hashes(2))
        .emphasis("_")
        .strong("**")
        .strike("~")
        .fences(Fences::Labelled)
        .bullet("• ")
        .tasks("x", "o")
        .rule("***")
        .html()
        .sigils(&['@'])
        .mentions("https://a.example/")
        .mentions("https://b.example/")
        .length(Measure::Bytes, 100)
        .first(40)
        .limits(limits);
    assert_eq!(profile.heading, Heading::Hashes(2));
    assert_eq!(
        profile.marks,
        Marks {
            emphasis: Some("_".to_owned()),
            strong: Some("**".to_owned()),
            strike: Some("~".to_owned()),
        }
    );
    assert_eq!(profile.fences, Fences::Labelled);
    assert_eq!(profile.bullet, "• ");
    assert_eq!((profile.done.as_str(), profile.todo.as_str()), ("x", "o"));
    assert_eq!(profile.rule, "***");
    assert!(profile.writes_html());
    assert_eq!(profile.broken_sigils(), ['@']);
    assert_eq!(
        profile.mention_prefixes(),
        ["https://a.example/", "https://b.example/"]
    );
    assert_eq!(profile.measure(), Measure::Bytes);
    assert_eq!((profile.first, profile.rest), (40, 100));
    assert_eq!(profile.limits, limits);
    assert_eq!(profile.escape(), Escape::Backslash);
    assert_eq!(profile.links(), Links::Shown);
    let later = profile.length(Measure::Utf16, 7);
    assert_eq!(
        (later.first, later.rest, later.measure),
        (7, 7, Measure::Utf16)
    );
}

#[test]
fn each_measure_counts_as_its_target_does() {
    let family = "👨\u{200D}👩\u{200D}👧";
    let text = format!("é{family}");
    assert_eq!(Measure::Chars.count(&text), 6);
    assert_eq!(Measure::Bytes.count(&text), 20);
    assert_eq!(Measure::Utf16.count(&text), 9);
    assert_eq!(Measure::Graphemes.count(&text), 2);
    assert_eq!(Measure::Graphemes.count(""), 0);
}

#[test]
fn a_message_is_measured_with_its_html() {
    let message = Message {
        body: "é".to_owned(),
        html: Some("<p>é</p>".to_owned()),
    };
    assert_eq!(message.size(Measure::Chars), 1 + 8);
    assert_eq!(message.size(Measure::Bytes), 2 + 9);
    assert_eq!(message.body(), "é");
    assert_eq!(message.html(), Some("<p>é</p>"));
    let plain = Message {
        body: "é".to_owned(),
        html: None,
    };
    assert_eq!(plain.size(Measure::Bytes), 2);
    assert_eq!(plain.html(), None);
    assert_eq!(Message::from_parts("é".to_owned(), None), plain);
    assert_eq!(
        message.into_parts(),
        ("é".to_owned(), Some("<p>é</p>".to_owned()))
    );
}
