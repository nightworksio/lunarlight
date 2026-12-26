use super::*;

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn releases(scheme: Scheme, listed: &[(&str, Option<&str>)]) -> Releases {
    let releases = listed
        .iter()
        .map(|(version, published)| Release::new((*version).to_owned(), scheme, published.map(at)))
        .collect();
    Releases::new(releases, Read::default())
}

fn order(releases: &Releases) -> Vec<&str> {
    releases.releases().iter().map(Release::version).collect()
}

#[test]
fn the_most_recently_published_come_first_and_the_untimed_last() {
    let read = releases(
        Scheme::SemVer,
        &[
            ("1.0.0", Some("2026-01-01T00:00:00Z")),
            ("0.9.0", None),
            ("2.0.0", Some("2026-03-01T00:00:00Z")),
            ("0.0.3", Some("2016-03-22T21:51:19.774Z")),
            ("0.0.9", Some("2016-03-22T21:51:19.774Z")),
            ("0.8.0", None),
            ("1.0.0", Some("2027-01-01T00:00:00Z")),
        ],
    );
    assert_eq!(
        order(&read),
        ["2.0.0", "1.0.0", "0.0.9", "0.0.3", "0.9.0", "0.8.0"]
    );
    assert_eq!(read.newest().map(Release::version), Some("2.0.0"));
    assert_eq!(
        read.releases()[1].published(),
        Some(at("2026-01-01T00:00:00Z")),
        "a version listed twice is kept where it was first listed"
    );
    assert!(!read.whole());
    assert!(!read.reached());
    assert_eq!(read.elsewhere(), None);
    assert_eq!((read.etag(), read.last_modified()), (None, None));
    assert_eq!(releases(Scheme::SemVer, &[]).newest(), None);
    let untimed = releases(Scheme::Pep440, &[("1.9.0", None), ("1.17.0", None)]);
    assert_eq!(untimed.newest(), None);
    assert_eq!(untimed.highest(false).map(Release::version), Some("1.17.0"));
}

#[test]
fn the_highest_is_by_the_scheme_s_order_and_a_pre_release_only_where_asked() {
    let read = releases(
        Scheme::SemVer,
        &[
            ("1.10.0", Some("2026-01-01T00:00:00Z")),
            ("2.0.0-rc.1", Some("2026-03-01T00:00:00Z")),
            ("1.9.0", Some("2026-04-01T00:00:00Z")),
            ("not a version", Some("2026-05-01T00:00:00Z")),
        ],
    );
    assert_eq!(read.highest(false).map(Release::version), Some("1.10.0"));
    assert_eq!(read.highest(true).map(Release::version), Some("2.0.0-rc.1"));
    let unread = &read.releases()[0];
    assert_eq!(unread.version(), "not a version");
    assert_eq!(unread.parsed(), None);
    assert!(!unread.is_pre_release());
    assert!(read.releases()[2].is_pre_release());
    let read_as = |text| Version::read(Scheme::SemVer, text, &VersionLimits::new()).ok();
    assert_eq!(read.releases()[3].version(), "1.10.0");
    assert_eq!(read.releases()[3].parsed(), read_as("1.10.0").as_ref());
}

#[test]
fn a_version_no_order_reaches_is_passed_over() {
    let read = releases(
        Scheme::Composer,
        &[
            ("dev-main", Some("2026-06-01T00:00:00Z")),
            ("1.2.0", Some("2026-01-01T00:00:00Z")),
            ("1.3.0", Some("2025-01-01T00:00:00Z")),
        ],
    );
    assert_eq!(read.highest(true).map(Release::version), Some("1.3.0"));
    let tags = releases(
        Scheme::Tag,
        &[
            ("latest", Some("2026-06-01T00:00:00Z")),
            ("4.0.15-ls124", Some("2026-05-01T00:00:00Z")),
            ("4.0.15-ls123", Some("2026-04-01T00:00:00Z")),
        ],
    );
    assert_eq!(
        tags.highest(false).map(Release::version),
        Some("4.0.15-ls124"),
        "the first of two that cannot be told apart is kept"
    );
    let flavours = releases(
        Scheme::Tag,
        &[
            ("2.11.7-builder-alpine", Some("2026-06-03T00:00:00Z")),
            ("2.11.7-alpine", Some("2026-06-02T00:00:00Z")),
            ("2.11.7", Some("2026-06-01T00:00:00Z")),
            ("2.11.6", Some("2026-05-01T00:00:00Z")),
            ("2.11-alpine", Some("2026-04-01T00:00:00Z")),
        ],
    );
    assert_eq!(
        flavours.highest(false).map(Release::version),
        Some("2.11.7"),
        "the release's own tag is higher than a build of it"
    );
    let built_last = releases(
        Scheme::Tag,
        &[
            ("2.0", Some("2026-06-03T00:00:00Z")),
            ("2.0.0-alpine", Some("2026-06-04T00:00:00Z")),
        ],
    );
    assert_eq!(built_last.highest(false).map(Release::version), Some("2.0"));
    let nothing = releases(Scheme::Pep440, &[("2004d", None)]);
    assert_eq!(nothing.highest(true), None);
}

#[test]
fn what_was_found_is_given_only_where_something_was() {
    assert_eq!(Answered::Found(3).found(), Some(3));
    assert_eq!(Answered::<u8>::Unchanged.found(), None);
    assert_eq!(Answered::<u8>::Missing.found(), None);
}

#[test]
fn a_reading_says_of_itself_what_it_was_told() {
    let read = Releases::new(
        Vec::new(),
        Read {
            whole: true,
            reached: true,
            elsewhere: Some(Elsewhere::of("https://other.example/x")),
            validators: Validators::given(Some("\"e\""), Some("then")),
        },
    );
    assert!(read.whole());
    assert!(read.reached());
    assert_eq!(
        read.elsewhere(),
        Some(&Elsewhere::of("https://other.example/x"))
    );
    assert_eq!(read.etag(), Some("\"e\""));
    assert_eq!(read.last_modified(), Some("then"));
}
