use super::*;

#[test]
fn docker_hub_and_github_are_reached_where_they_answer() {
    let hub = Registry::of(&Reference::parse("alpine").unwrap());
    assert_eq!(hub.base(), DOCKER_HUB_API);
    assert_eq!(hub.issuers(), [DOCKER_HUB_AUTH]);
    assert_eq!(hub.redirects(), DOCKER_HUB_BLOBS);
    assert_eq!(
        hub.redirects(),
        [
            "https://production.cloudflare.docker.com",
            "https://production.cloudfront.docker.com"
        ]
    );
    assert!(hub.hands_out_tokens(DOCKER_HUB_AUTH));
    assert!(hub.hands_out_tokens(DOCKER_HUB_API));
    assert!(!hub.hands_out_tokens("https://auth.example"));

    let github = Registry::of(&Reference::parse("ghcr.io/owner/app").unwrap());
    assert_eq!(github.base(), "https://ghcr.io");
    assert_eq!(github.issuers(), [] as [String; 0]);
    assert_eq!(github.redirects(), GHCR_BLOBS);
    let capitals = Registry::of(&Reference::parse("GHCR.IO/owner/app").unwrap());
    assert_eq!(capitals.base(), "https://ghcr.io");
    assert_eq!(capitals.redirects(), GHCR_BLOBS);

    let other = Registry::of(&Reference::parse("Registry.Example:443/app").unwrap());
    assert_eq!(other.base(), "https://registry.example");
    assert_eq!(other.redirects(), [] as [String; 0]);
    let local = Registry::of(&Reference::parse("[::1]:5000/app").unwrap());
    assert_eq!(local.base(), "https://[::1]:5000");
}

#[test]
fn a_registry_and_its_origins_are_origins_on_their_own() {
    let registry = Registry::at("http://LOCALHOST:5000/")
        .unwrap()
        .trusting(["https://auth.example:443"])
        .unwrap()
        .redirecting(["https://blobs.example"])
        .unwrap();
    assert_eq!(registry.base(), "http://localhost:5000");
    assert_eq!(registry.issuers(), ["https://auth.example"]);
    assert_eq!(registry.redirects(), ["https://blobs.example"]);
    for refused in [
        "localhost:5000",
        "ftp://registry.example",
        "https://user@registry.example",
        "https://:pass@registry.example",
        "https://registry.example/v2",
        "https://registry.example/?a",
        "https://registry.example/#a",
        "not a url",
    ] {
        assert_eq!(
            Registry::at(refused)
                .map(|_| ())
                .map_err(|error| error.reason()),
            Err(Kind::BadUrl),
            "{refused}"
        );
        assert!(registry.clone().trusting([refused]).is_err(), "{refused}");
        assert!(
            registry.clone().redirecting([refused]).is_err(),
            "{refused}"
        );
    }
}

#[test]
fn a_registry_under_a_path_is_asked_below_it_and_held_to_its_origin() {
    let under = Registry::under("https://Proxy.Example:443/registry/").unwrap();
    assert_eq!(under.base(), "https://proxy.example/registry");
    assert_eq!(under.origin(), "https://proxy.example");
    assert!(under.hands_out_tokens("https://proxy.example"));
    assert!(!under.hands_out_tokens("https://proxy.example/registry"));
    let session = crate::Session::pull(&under, "acme/app").unwrap();
    assert_eq!(
        session.url("/tags/list"),
        "https://proxy.example/registry/v2/acme/app/tags/list"
    );
    let deep = Registry::under("http://localhost:5000/a/b").unwrap();
    assert_eq!(deep.base(), "http://localhost:5000/a/b");
    assert_eq!(deep.origin(), "http://localhost:5000");
    // An origin alone is under nothing, as `at` reads it.
    let bare = Registry::under("https://registry.example").unwrap();
    assert_eq!(bare.base(), "https://registry.example");
    assert_eq!(bare.origin(), bare.base());
    for refused in [
        "registry.example/v2",
        "ftp://registry.example/a",
        "https://user@registry.example/a",
        "https://registry.example/a?b",
        "https://registry.example/a#b",
        "https://registry.example/a/../b",
        "https://registry.example/a/%2e%2e/b",
        "https://registry.example/a\\b",
        "https://registry.example/a b",
    ] {
        assert_eq!(
            Registry::under(refused)
                .map(|_| ())
                .map_err(|error| error.reason()),
            Err(Kind::BadUrl),
            "{refused}"
        );
    }
    // `at` still takes an origin alone.
    assert!(Registry::at("https://registry.example/registry").is_err());
    let at = Registry::at("https://registry.example").unwrap();
    assert_eq!(at.origin(), at.base());
}

#[test]
fn what_it_is_asked_with_is_its_callers() {
    let credentials = Credentials::new("robot", &Secret::new("hunter2".to_owned())).unwrap();
    assert_eq!(credentials.username(), "robot");
    let shown = format!("{credentials:?}");
    assert!(!shown.contains("hunter2") && !shown.contains("cm9ib3Q6aHVudGVyMg"));
    assert_eq!(
        credentials.basic().expose().as_str(),
        "Basic cm9ib3Q6aHVudGVyMg=="
    );
    assert_eq!(credentials.basic().redacted(), "Basic [REDACTED]");
    assert_eq!(credentials.name(), None);
    let named = Credentials::new("robot", &Secret::named("REGISTRY_TOKEN", "hunter2")).unwrap();
    assert_eq!(named.name(), Some("REGISTRY_TOKEN"));
    for (username, password) in [
        ("ro:bot", "hunter2"),
        ("ro\nbot", "pw"),
        ("robot", "hunter\r2"),
    ] {
        assert_eq!(
            Credentials::new(username, &Secret::new(password.to_owned()))
                .map(|_| ())
                .map_err(|error| error.reason()),
            Err(Kind::BadCredentials),
            "{username:?}"
        );
    }
    let limits = Limits::default()
        .manifest(usize::MAX)
        .tags(5)
        .page(0)
        .blob(9);
    let registry = Registry::at("https://registry.example")
        .unwrap()
        .credentials(credentials)
        .identified("agent/1")
        .limits(limits);
    assert_eq!(
        registry.credentials_given().map(Credentials::username),
        Some("robot")
    );
    assert_eq!(registry.agent(), Some("agent/1"));
    assert!(!format!("{registry:?}").contains("hunter2"));
    let timed = registry
        .clone()
        .clock(lunarlight_testkit::StoppedClock::default());
    assert!(format!("{timed:?}").contains("clock: Some(Clock)"));
    let read = registry.read_within();
    assert_eq!(read.most_manifest(), MOST_MANIFEST);
    assert_eq!(read.most_tags(), 5);
    assert_eq!(read.most_page(), 1);
    assert_eq!(read.most_blob(), 9);
    assert_eq!(Limits::default().manifest(10).most_manifest(), 10);
    assert_eq!(Limits::default().page(7).most_page(), 7);
    assert_eq!(Limits::default().most_blob(), MOST_BLOB);
    assert_eq!(Limits::default().most_tags(), MOST_TAGS);
    assert_eq!(Limits::default().most_page(), PAGE_TAGS);
    assert_eq!(Limits::default().most_referrers(), MOST_REFERRERS);
    assert_eq!(Limits::default().referrers(3).most_referrers(), 3);
    assert_eq!(Limits::new(), Limits::default());
    assert_eq!(Limits::default().most_page_bytes(), MOST_PAGE_BYTES);
    assert_eq!(Limits::default().page_bytes(5).most_page_bytes(), 5);
    // A manifest's bound is raised past the specification's only where
    // the caller lifts it, and to the number it names.
    assert!(!Limits::default().lifts_manifest_cap());
    let raised = Limits::default().manifest(16 << 20);
    assert_eq!(raised.most_manifest(), MOST_MANIFEST);
    let lifted = raised.manifest_cap_lifted();
    assert!(lifted.lifts_manifest_cap());
    assert_eq!(lifted.most_manifest(), 16 << 20);
    assert_eq!(
        Limits::default()
            .manifest_cap_lifted()
            .manifest(16 << 20)
            .most_manifest(),
        16 << 20
    );
    assert_eq!(lifted.manifest(9).most_manifest(), 9);
    assert_eq!(
        Limits::default().manifest(MOST_MANIFEST).most_manifest(),
        MOST_MANIFEST
    );
    assert_eq!(
        Limits::default()
            .manifest(MOST_MANIFEST.saturating_sub(1))
            .most_manifest(),
        MOST_MANIFEST.saturating_sub(1)
    );
}

#[test]
fn entries_and_pages_are_read_as_the_registry_is_told() {
    let registry = Registry::at("https://registry.example").unwrap();
    assert_eq!(registry.entry_reading(), EntryReading::Strict);
    assert_eq!(EntryReading::default(), EntryReading::Strict);
    assert_eq!(registry.paged_by(), PageBy::Link);
    assert_eq!(PageBy::default(), PageBy::Link);
    let told = registry
        .entries(EntryReading::Lenient)
        .page_by(PageBy::Last);
    assert_eq!(told.entry_reading(), EntryReading::Lenient);
    assert_eq!(told.paged_by(), PageBy::Last);
}

#[test]
fn each_answer_is_chosen_on_its_own() {
    let default = Answering::default();
    assert_eq!(default, Answering::new());
    assert!(!default.asks_challenge_scope());
    assert!(!default.hands_back_unchallenged());
    assert!(!default.hands_back_forbidden());
    let scoped = Answering::new().challenge_scope();
    assert!(scoped.asks_challenge_scope());
    assert!(!scoped.hands_back_unchallenged() && !scoped.hands_back_forbidden());
    let unchallenged = Answering::new().hand_back_unchallenged();
    assert!(unchallenged.hands_back_unchallenged());
    assert!(!unchallenged.asks_challenge_scope() && !unchallenged.hands_back_forbidden());
    let forbidden = Answering::new().hand_back_forbidden();
    assert!(forbidden.hands_back_forbidden());
    assert!(!forbidden.asks_challenge_scope() && !forbidden.hands_back_unchallenged());
    let registry = Registry::at("https://registry.example").unwrap();
    assert_eq!(registry.answering_with(), Answering::new());
    assert_eq!(registry.answering(forbidden).answering_with(), forbidden);
}
