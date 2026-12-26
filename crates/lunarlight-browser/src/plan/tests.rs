use super::*;

fn refused<U: AsRef<str>>(urls: impl IntoIterator<Item = U>) -> (&'static str, Option<usize>) {
    let error = Plan::new(urls).err().unwrap();
    (error.kind(), error.offset())
}

#[test]
fn a_plan_names_one_page_at_least_and_no_more_than_a_run_takes() {
    assert_eq!(refused(Vec::<String>::new()), ("no_pages", None));
    let many = |count: usize| (0..count).map(|page| format!("https://a.example/{page}"));
    assert_eq!(
        Plan::new(many(MOST_PAGES)).unwrap().urls().len(),
        MOST_PAGES
    );
    assert_eq!(refused(many(MOST_PAGES + 1)), ("too_many_pages", None));
}

#[test]
fn an_address_is_an_http_or_https_url_with_a_host_and_no_login() {
    let plan = Plan::new(["HTTP://A.example", "https://b.example/x?token=t-1#top"]).unwrap();
    let urls: Vec<&str> = plan.urls().iter().map(Address::as_str).collect();
    assert_eq!(
        urls,
        ["http://a.example/", "https://b.example/x?token=t-1#top"]
    );
    for (at, url) in [
        "file:///etc/passwd",
        "javascript:alert(1)",
        "wss://a.example/",
        "https://user:pass@a.example/",
        "https://user@a.example/",
        "a.example",
        "",
    ]
    .into_iter()
    .enumerate()
    {
        let mut urls = vec!["https://a.example/"; at];
        urls.push(url);
        assert_eq!(refused(urls), ("bad_url", Some(at)), "{url}");
    }
    let long = |bytes: usize| format!("https://a.example/{}", "a".repeat(bytes - 18));
    assert_eq!(
        Plan::new([long(MOST_URL)]).unwrap().urls()[0]
            .as_str()
            .len(),
        MOST_URL
    );
    assert_eq!(refused([long(MOST_URL + 1)]), ("bad_url", Some(0)));
}

#[test]
fn an_address_is_shown_without_its_query_and_its_fragment() {
    let plan = Plan::new([
        "https://a.example/x?token=t-1#top",
        "https://a.example/y#frag-2",
        "https://a.example/z",
    ])
    .unwrap();
    let shown: Vec<String> = plan.urls().iter().map(ToString::to_string).collect();
    assert_eq!(
        shown,
        [
            "https://a.example/x",
            "https://a.example/y",
            "https://a.example/z"
        ]
    );
    assert_eq!(
        format!("{:?}", plan.urls()[0]),
        "Address(https://a.example/x)"
    );
    let debug = format!("{plan:?}");
    assert!(
        !debug.contains("t-1") && !debug.contains("frag-2"),
        "{debug}"
    );
    assert_eq!(plan.urls()[0].shown(), "https://a.example/x");
}

#[test]
fn a_marker_is_a_lower_case_attribute_name() {
    for marker in ["a", "data-shot", "data-shot-2", &"d".repeat(MOST_MARKER)] {
        assert!(is_marker(marker), "{marker}");
    }
    for marker in [
        "",
        "-data",
        "2data",
        "Data",
        "data-Shot",
        "data_shot",
        "data shot",
        "data-shot]",
        "data-é",
        &"d".repeat(MOST_MARKER + 1),
    ] {
        assert!(!is_marker(marker), "{marker}");
    }
    let plan = Plan::new(["https://a.example/"]).unwrap();
    assert_eq!(plan.marker, MARKER);
    assert_eq!(
        plan.clone().marker("data-part").unwrap().marker,
        "data-part"
    );
    assert_eq!(
        plan.marker("data-Part").err().map(|error| error.kind()),
        Some("bad_marker")
    );
}

#[test]
fn a_name_is_one_a_file_may_have_anywhere() {
    for name in [
        "a",
        "A-b_c.9",
        "a.",
        "a..b",
        "-",
        "_",
        "9",
        &"n".repeat(MOST_NAME),
    ] {
        assert!(is_name(name), "{name}");
    }
    for name in [
        "",
        ".",
        "..",
        ".a",
        "a/b",
        "a\\b",
        "a b",
        "a\0",
        "é",
        "a:b",
        &"n".repeat(MOST_NAME + 1),
    ] {
        assert!(!is_name(name), "{name}");
    }
}

#[test]
fn a_viewport_and_a_scale_are_within_their_bounds() {
    let plan = || Plan::new(["https://a.example/"]).unwrap();
    assert_eq!(plan().viewport, VIEWPORT);
    assert_eq!(plan().scale, SCALE);
    assert_eq!(
        plan().viewport(1, MOST_SIDE).unwrap().viewport,
        (1, MOST_SIDE)
    );
    assert_eq!(
        plan().viewport(MOST_SIDE, 1).unwrap().viewport,
        (MOST_SIDE, 1)
    );
    for (width, height) in [(0, 1), (1, 0), (MOST_SIDE + 1, 1), (1, MOST_SIDE + 1)] {
        assert_eq!(
            plan()
                .viewport(width, height)
                .err()
                .map(|error| error.kind()),
            Some("bad_viewport"),
            "{width}x{height}"
        );
    }
    assert_eq!(plan().scale(LEAST_SCALE).unwrap().scale, LEAST_SCALE);
    assert_eq!(plan().scale(MOST_SCALE).unwrap().scale, MOST_SCALE);
    for scale in [0, LEAST_SCALE - 1, MOST_SCALE + 1] {
        assert_eq!(
            plan().scale(scale).err().map(|error| error.kind()),
            Some("bad_scale"),
            "{scale}"
        );
    }
}

#[test]
fn the_rest_of_a_plan_is_as_it_is_set() {
    let plan = Plan::new(["https://a.example/"]).unwrap();
    assert_eq!(
        (
            plan.wait,
            plan.settle,
            plan.within,
            plan.most_elements,
            plan.limits
        ),
        (
            Wait::Loaded,
            Duration::ZERO,
            WITHIN,
            MOST_ELEMENTS,
            Limits::default()
        )
    );
    let small = Limits::default().bytes(1024);
    let plan = plan
        .wait(Wait::Parsed)
        .settle(Duration::from_millis(5))
        .within(Duration::from_secs(1))
        .most_elements(3)
        .limits(small);
    assert_eq!(
        (
            plan.wait,
            plan.settle,
            plan.within,
            plan.most_elements,
            plan.limits
        ),
        (
            Wait::Parsed,
            Duration::from_millis(5),
            Duration::from_secs(1),
            3,
            small
        )
    );
    assert_eq!(Wait::ALL.map(Wait::name), ["loaded", "parsed"]);
    assert_eq!(Wait::default(), Wait::Loaded);
}
