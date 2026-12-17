use super::*;

#[test]
fn the_newest_schema_a_server_lists_is_read() {
    let located = Located::read(
        br#"{"links":[
          {"rel":"http://nodeinfo.diaspora.software/ns/schema/2.0","href":"https://social.example/nodeinfo/2.0"},
          {"rel":"https://www.w3.org/ns/activitystreams#Application","href":"https://social.example/actor"},
          {"rel":"https://nodeinfo.diaspora.software/ns/schema/2.1","href":"https://social.example/nodeinfo/2.1"},
          {"rel":"http://nodeinfo.diaspora.software/ns/schema/3.0","href":"https://social.example/nodeinfo/3.0"},
          {"rel":"http://nodeinfo.diaspora.software/ns/schema/1.0"}
        ]}"#,
        Limits::default(),
    )
    .unwrap();
    assert_eq!(located.version(), "2.1");
    assert_eq!(located.href(), "https://social.example/nodeinfo/2.1");
    let request = located.fetch("tester/1.0", Limits::default());
    assert_eq!(
        request.url.expose().as_str(),
        "https://social.example/nodeinfo/2.1"
    );
    for (written, kind) in [
        (r#"{"links":[]}"#, "no_schema"),
        (r"{}", "no_schema"),
        (r#"{"links":{}}"#, "shape"),
        (r#"{"links":["x"]}"#, "shape"),
        (r#"{"links":[{"rel":1}]}"#, "shape"),
    ] {
        assert_eq!(
            Located::read(written.as_bytes(), Limits::default()).map_err(|e| e.kind()),
            Err(kind),
            "{written}"
        );
    }
    let discovery = discover("social.example", "tester/1.0", Limits::default());
    assert_eq!(
        discovery.url.expose().as_str(),
        "https://social.example/.well-known/nodeinfo"
    );
}

#[test]
fn a_document_is_read_for_what_every_version_says_alike() {
    let info = NodeInfo::read(
        br#"{"version":"2.0","software":{"name":"mastodon","version":"4.3.2"},
            "protocols":["activitypub"],"services":{"outbound":[],"inbound":[]},
            "usage":{"users":{"total":1200,"activeMonth":300,"activeHalfyear":700},"localPosts":56000},
            "openRegistrations":true,"metadata":{"nodeName":"Social"}}"#,
        Limits::default(),
    )
    .unwrap();
    assert_eq!(info.version, "2.0");
    assert_eq!(info.software.name, "mastodon");
    assert_eq!(info.software.version.as_deref(), Some("4.3.2"));
    assert_eq!(info.protocols, ["activitypub"]);
    assert_eq!(info.open_registrations, Some(true));
    assert_eq!(
        info.usage,
        Usage {
            users: Some(1200),
            active_half_year: Some(700),
            active_month: Some(300),
            local_posts: Some(56000),
        }
    );
    assert_eq!(info.node_name.as_deref(), Some("Social"));
    let old = NodeInfo::read(
        br#"{"version":"1.0","software":{"name":"diaspora"},"protocols":{"inbound":["diaspora"],"outbound":["diaspora","activitypub"]},"usage":{},"metadata":[]}"#,
        Limits::default(),
    )
    .unwrap();
    assert_eq!(old.protocols, ["diaspora", "activitypub"]);
    let one_side = NodeInfo::read(
        br#"{"version":"1.0","software":{"name":"x"},"protocols":{"outbound":["activitypub"]}}"#,
        Limits::default(),
    )
    .unwrap();
    assert_eq!(one_side.protocols, ["activitypub"]);
    assert_eq!(old.usage, Usage::default());
    assert_eq!(
        (old.node_name, old.software.version, old.open_registrations),
        (None, None, None)
    );
    for (written, kind) in [
        (r#"{"version":"2.1"}"#, "missing"),
        (r#"{"software":{"name":"x"}}"#, "missing"),
        (r#"{"version":"2.1","software":{}}"#, "missing"),
        (
            r#"{"version":"2.1","software":{"name":"x"},"protocols":"activitypub"}"#,
            "shape",
        ),
        (
            r#"{"version":"2.1","software":{"name":"x"},"protocols":{"inbound":"x"}}"#,
            "shape",
        ),
        (
            r#"{"version":"2.1","software":{"name":"x"},"protocols":[1]}"#,
            "shape",
        ),
        (
            r#"{"version":"2.1","software":{"name":"x"},"openRegistrations":"yes"}"#,
            "shape",
        ),
        (
            r#"{"version":"2.1","software":{"name":"x"},"usage":{"users":{"total":-1}}}"#,
            "shape",
        ),
        (
            r#"{"version":"2.1","software":{"name":"x"},"usage":{"localPosts":1.5}}"#,
            "shape",
        ),
        (
            r#"{"version":"2.1","software":{"name":"x"},"metadata":{"nodeName":1}}"#,
            "shape",
        ),
    ] {
        assert_eq!(
            NodeInfo::read(written.as_bytes(), Limits::default()).map_err(|e| e.kind()),
            Err(kind),
            "{written}"
        );
    }
}

#[test]
fn a_document_is_written_in_schema_2_1_and_reads_back_as_itself() {
    let info = NodeInfo {
        version: "2.1".to_owned(),
        software: Software {
            name: "relay".to_owned(),
            version: Some("1.0.0".to_owned()),
            repository: Some("https://code.example/relay".to_owned()),
            homepage: Some("https://relay.example".to_owned()),
        },
        protocols: vec!["activitypub".to_owned()],
        open_registrations: Some(false),
        usage: Usage {
            users: Some(3),
            active_half_year: None,
            active_month: Some(2),
            local_posts: Some(9),
        },
        node_name: Some("Relay".to_owned()),
    };
    let written = info.to_json();
    assert_eq!(
        NodeInfo::read(written.as_bytes(), Limits::default()),
        Ok(info)
    );
    let bare = NodeInfo {
        software: Software {
            name: "x".to_owned(),
            ..Software::default()
        },
        ..NodeInfo::default()
    };
    assert_eq!(
        bare.to_json(),
        r#"{"version":"2.1","software":{"name":"x"},"protocols":[],"services":{"inbound":[],"outbound":[]},"openRegistrations":false,"usage":{"users":{}},"metadata":{}}"#
    );
    assert_eq!(
        written,
        r#"{"version":"2.1","software":{"name":"relay","version":"1.0.0","repository":"https://code.example/relay","homepage":"https://relay.example"},"protocols":["activitypub"],"services":{"inbound":[],"outbound":[]},"openRegistrations":false,"usage":{"users":{"total":3,"activeMonth":2},"localPosts":9},"metadata":{"nodeName":"Relay"}}"#
    );
    let discovery = links("https://relay.example/nodeinfo/2.1");
    assert_eq!(
        discovery,
        r#"{"links":[{"rel":"http://nodeinfo.diaspora.software/ns/schema/2.1","href":"https://relay.example/nodeinfo/2.1"}]}"#
    );
    let located = Located::read(discovery.as_bytes(), Limits::default()).unwrap();
    assert_eq!(
        (located.version(), located.href()),
        ("2.1", "https://relay.example/nodeinfo/2.1")
    );
}

#[test]
fn a_server_s_own_metadata_follows_its_name_in_the_order_given() {
    let feeds = ["https://relay.example/a", "https://relay.example/b"];
    let named = NodeInfo {
        version: "2.1".to_owned(),
        software: Software {
            name: "relay".to_owned(),
            ..Software::default()
        },
        open_registrations: Some(false),
        node_name: Some("Relay".to_owned()),
        ..NodeInfo::default()
    };
    let metadata = [
        (
            "discovery",
            New::String("https://relay.example/.well-known/x"),
        ),
        ("feeds", New::strings(&feeds)),
        ("nodeName", New::String("Another")),
        ("discovery", New::String("https://elsewhere.example/")),
        (
            "nested",
            New::Object(vec![
                ("a", New::Number("1")),
                ("b", New::Raw("[true,null]")),
            ]),
        ),
    ];
    let written = named.to_json_with(&metadata);
    assert!(
        written.ends_with(
            r#""metadata":{"nodeName":"Relay","discovery":"https://relay.example/.well-known/x","feeds":["https://relay.example/a","https://relay.example/b"],"nested":{"a":1,"b":[true,null]}}}"#
        ),
        "{written}"
    );
    // What it says beside the name is read past, and the rest reads back.
    assert_eq!(
        NodeInfo::read(written.as_bytes(), Limits::default()),
        Ok(named.clone())
    );
    let unnamed = NodeInfo {
        node_name: None,
        ..named
    };
    assert!(
        unnamed
            .to_json_with(&metadata)
            .ends_with(r#""metadata":{"discovery":"https://relay.example/.well-known/x","feeds":["https://relay.example/a","https://relay.example/b"],"nested":{"a":1,"b":[true,null]}}}"#)
    );
    assert_eq!(unnamed.to_json_with(&[]), unnamed.to_json());
}
