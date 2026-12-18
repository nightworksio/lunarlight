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
    assert_eq!((profile.done, profile.todo), ("☑", "☐"));
    assert_eq!(profile.rule, "───");
    assert!(!profile.writes_html());
    assert_eq!(profile.broken_sigils(), ['@', '＠', '﹫', '#']);
    assert_eq!(profile.mention_prefixes(), Vec::<&str>::new());
    assert_eq!(profile.measure(), Measure::Chars);
    assert_eq!((profile.first, profile.rest), (usize::MAX, usize::MAX));
    assert_eq!(profile.cuts(), LastResort::Refuse);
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
        .mentions(&["https://c.example/"])
        .mentions(&["https://a.example/", "https://b.example/"])
        .length(Measure::Bytes, 100)
        .first(40)
        .last_resort(LastResort::Cut)
        .limits(limits);
    assert_eq!(profile.heading, Heading::Hashes(2));
    assert_eq!(
        profile.marks,
        Marks {
            emphasis: Some("_"),
            strong: Some("**"),
            strike: Some("~"),
        }
    );
    assert_eq!(profile.fences, Fences::Labelled);
    assert_eq!(profile.bullet, "• ");
    assert_eq!((profile.done, profile.todo), ("x", "o"));
    assert_eq!(profile.rule, "***");
    assert!(profile.writes_html());
    assert_eq!(profile.broken_sigils(), ['@']);
    assert_eq!(
        profile.mention_prefixes(),
        ["https://a.example/", "https://b.example/"]
    );
    assert_eq!(profile.measure(), Measure::Bytes);
    assert_eq!((profile.first, profile.rest), (40, 100));
    assert_eq!(profile.cuts(), LastResort::Cut);
    assert_eq!(profile.limits, limits);
    assert_eq!(profile.escape(), Escape::Backslash);
    assert_eq!(profile.links(), Links::Shown);
    let later = profile.length(Measure::Utf16, 7);
    assert_eq!(
        (later.first, later.rest, later.measure),
        (7, 7, Measure::Utf16)
    );
}

/// A profile built where the program is written, as a caller's constant.
const CONSTANT: Profile<'static> = Profile::new(Escape::Backslash, Links::Shown)
    .heading(Heading::Wrapped("**"))
    .emphasis("_")
    .strong("**")
    .strike("~~")
    .fences(Fences::Bare)
    .bullet("* ")
    .tasks("x", "o")
    .rule("***")
    .html()
    .sigils(&['@'])
    .mentions(&["https://a.example/"])
    .length(Measure::Utf16, 100)
    .first(40)
    .last_resort(LastResort::Cut)
    .limits(Limits::new().depth(8));

#[test]
fn a_profile_is_a_constant_and_reads_as_one_built_at_run_time() {
    let mark = String::from("**");
    let built = Profile::new(Escape::Backslash, Links::Shown)
        .heading(Heading::Wrapped(&mark))
        .emphasis("_")
        .strong(&mark)
        .strike("~~")
        .fences(Fences::Bare)
        .bullet("* ")
        .tasks("x", "o")
        .rule("***")
        .html()
        .sigils(&['@'])
        .mentions(&["https://a.example/"])
        .length(Measure::Utf16, 100)
        .first(40)
        .last_resort(LastResort::Cut)
        .limits(Limits::default().depth(8));
    assert_eq!(built, CONSTANT);
    assert_eq!(
        CONSTANT.convert("# A *b*").unwrap().body(),
        built.convert("# A *b*").unwrap().body()
    );
}

#[test]
fn each_last_resort_is_named_once() {
    let names: Vec<&str> = LastResort::ALL.iter().map(|last| last.name()).collect();
    assert_eq!(names, ["refuse", "cut"]);
    assert_eq!(LastResort::default(), LastResort::Refuse);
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
