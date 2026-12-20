use super::*;

#[test]
fn an_account_is_read_as_each_place_writes_it() {
    for written in [
        "acct:ana@Social.Example",
        "@ana@social.example",
        "ana@social.example",
    ] {
        let account = Account::parse(written).unwrap();
        assert_eq!((account.user(), account.host()), ("ana", "social.example"));
        assert_eq!(account.uri(), "acct:ana@social.example");
    }
    let ported = Account::parse("acct:Ana.B-c_d@localhost:3000").unwrap();
    assert_eq!(
        (ported.user(), ported.host()),
        ("Ana.B-c_d", "localhost:3000")
    );
    for refused in [
        "",
        "ana",
        "@ana",
        "acct:@social.example",
        "ana@",
        "ana@social example",
        "ana@social..example",
        "ana@social.example:",
        "ana@social.example:123456",
        "ana@social.example:8x",
        "a/b@social.example",
        "a b@social.example",
        "ana@-social.example",
    ] {
        assert_eq!(
            Account::parse(refused).map_err(|e| e.kind()),
            Err("bad_resource"),
            "{refused}"
        );
    }
    let long = format!("{}@social.example", "a".repeat(MOST_RESOURCE));
    assert_eq!(
        Account::parse(&long).map_err(|e| e.kind()),
        Err("bad_resource")
    );
    assert_eq!(
        Resource::parse(&long).map_err(|e| e.kind()),
        Err("bad_resource")
    );
    let host = "@social.example";
    let longest = format!("{}{host}", "a".repeat(MOST_RESOURCE - host.len()));
    assert!(Account::parse(&longest).is_ok());
    let base = "https://social.example/";
    let longest = format!("{base}{}", "a".repeat(MOST_RESOURCE - base.len()));
    assert_eq!(
        Resource::parse(&longest).map(|resource| resource.uri().len()),
        Ok(MOST_RESOURCE)
    );
}

#[test]
fn a_resource_is_a_url_or_an_account_and_is_asked_of_its_host() {
    let url = Resource::parse("https://Social.example:8443/users/ana").unwrap();
    assert_eq!(url.host(), "social.example:8443");
    assert_eq!(url.uri(), "https://Social.example:8443/users/ana");
    assert_eq!(
        Resource::parse("http://social.example/u").unwrap().host(),
        "social.example"
    );
    for refused in [
        "https://ana:pw@social.example/",
        "https://@social.example/users/ana",
        "https://",
        "https:///x",
        "HTTP://\\x/",
        "https://192.0.2.7/u",
        "https://[::1]/u",
    ] {
        assert_eq!(
            Resource::parse(refused).map_err(|e| e.kind()),
            Err("bad_resource"),
            "{refused}"
        );
    }
    let account = Resource::parse("@ana@social.example").unwrap();
    assert_eq!(account.host(), "social.example");
    let request = request(
        &account,
        &[SELF, "http://webfinger.net/rel/profile-page"],
        "tester/1.0",
        Limits::default(),
    );
    assert_eq!(
        request.url.expose().as_str(),
        "https://social.example/.well-known/webfinger?resource=acct%3Aana%40social.example&rel=self&rel=http%3A%2F%2Fwebfinger.net%2Frel%2Fprofile-page"
    );
    assert_eq!(request.method, Method::Get);
    assert_eq!(request.most, Some(262_144));
    let accept = request.headers.get("accept").unwrap().expose().to_string();
    assert_eq!(accept, JRD_JSON);
}

#[test]
fn a_server_reads_the_resource_and_relations_it_is_asked_for() {
    let (resource, rels) = asked("resource=acct%3Aana%40social.example&rel=self&x=1").unwrap();
    assert_eq!(resource.uri(), "acct:ana@social.example");
    assert_eq!(rels, ["self"]);
    let (resource, rels) = asked("resource=acct:ana@social.example").unwrap();
    assert_eq!(
        resource,
        Resource::Account(Account::parse("ana@social.example").unwrap())
    );
    assert_eq!(rels, Vec::<String>::new());
    assert_eq!(asked("rel=self").map_err(|e| e.kind()), Err("missing"));
    assert_eq!(asked("").map_err(|e| e.kind()), Err("missing"));
    assert_eq!(
        asked("resource=acct:a@b.example&resource=acct:c@d.example").map_err(|e| e.kind()),
        Err("bad_resource")
    );
    assert_eq!(
        asked("resource=nobody").map_err(|e| e.kind()),
        Err("bad_resource")
    );
}

#[test]
fn an_answer_names_its_actor_by_its_self_link_of_activitypub_json() {
    let jrd = Jrd::read(
        br#"{
          "subject": "acct:ana@social.example",
          "aliases": ["https://social.example/@ana", "https://social.example/users/ana"],
          "properties": {"http://schema.org/name": null},
          "links": [
            {"rel": "http://webfinger.net/rel/profile-page", "type": "text/html", "href": "https://social.example/@ana"},
            {"rel": "self", "type": "text/html", "href": "https://social.example/@ana"},
            {"rel": "self", "type": "application/ld+json; profile=\"https://www.w3.org/ns/activitystreams\""},
            {"rel": "self", "type": "application/activity+json", "href": "https://social.example/users/ana"},
            {"rel": "http://ostatus.org/schema/1.0/subscribe", "template": "https://social.example/authorize_interaction?uri={uri}"}
          ]
        }"#,
        Limits::default(),
    )
    .unwrap();
    assert_eq!(jrd.subject(), Some("acct:ana@social.example"));
    assert_eq!(jrd.aliases().len(), 2);
    assert_eq!(jrd.links().len(), 5);
    assert_eq!(
        jrd.actor(lunarlight_http::MediaReading::Strict),
        Ok("https://social.example/users/ana")
    );
    let subscribe = &jrd.links()[4];
    assert_eq!(subscribe.rel(), "http://ostatus.org/schema/1.0/subscribe");
    assert_eq!(
        subscribe.template(),
        Some("https://social.example/authorize_interaction?uri={uri}")
    );
    assert_eq!((subscribe.kind(), subscribe.href()), (None, None));
    assert!(jrd.names(&Resource::parse("acct:ANA@social.example").unwrap()));
    assert!(jrd.names(&Resource::parse("https://social.example/users/ana").unwrap()));
    assert!(!jrd.names(&Resource::parse("https://social.example/USERS/ana").unwrap()));
    assert!(!jrd.names(&Resource::parse("acct:bo@social.example").unwrap()));
    assert_eq!(
        Jrd::read(b"{}", Limits::default())
            .unwrap()
            .actor(lunarlight_http::MediaReading::Lenient)
            .map_err(|e| e.kind()),
        Err("no_actor")
    );
}

#[test]
fn an_answer_whose_members_are_not_of_their_type_is_refused() {
    for (written, kind) in [
        (r#"{"subject": 1}"#, "shape"),
        (r#"{"aliases": "x"}"#, "shape"),
        (r#"{"aliases": [1]}"#, "shape"),
        (r#"{"links": {}}"#, "shape"),
        (r#"{"links": ["self"]}"#, "shape"),
        (r#"{"links": [{"href": "x"}]}"#, "missing"),
        (r#"{"links": [{"rel": "self", "href": 1}]}"#, "shape"),
        (r#"{"subject": "a", "subject": "b"}"#, "repeated"),
        ("[]", "not_object"),
    ] {
        assert_eq!(
            Jrd::read(written.as_bytes(), Limits::default()).map_err(|e| e.kind()),
            Err(kind),
            "{written}"
        );
    }
}

#[test]
fn an_actor_s_answer_is_written_and_reads_back_as_itself() {
    let account = Account::parse("ana@social.example").unwrap();
    let jrd = Jrd::of_actor(&account, "https://social.example/users/ana")
        .link(
            Link::new("http://webfinger.net/rel/profile-page")
                .typed("text/html")
                .to("https://social.example/@ana"),
        )
        .link(
            Link::new("http://ostatus.org/schema/1.0/subscribe")
                .templated("https://social.example/follow?uri={uri}"),
        );
    let written = jrd.to_json();
    assert_eq!(
        written,
        r#"{"subject":"acct:ana@social.example","aliases":["https://social.example/users/ana"],"links":[{"rel":"self","type":"application/activity+json","href":"https://social.example/users/ana"},{"rel":"http://webfinger.net/rel/profile-page","type":"text/html","href":"https://social.example/@ana"},{"rel":"http://ostatus.org/schema/1.0/subscribe","template":"https://social.example/follow?uri={uri}"}]}"#
    );
    assert_eq!(Jrd::read(written.as_bytes(), Limits::default()), Ok(jrd));
    assert_eq!(Jrd::default().to_json(), r#"{"links":[]}"#);
}
