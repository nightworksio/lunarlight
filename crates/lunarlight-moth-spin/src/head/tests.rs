use super::*;

/// A `GET` of `target` sent over HTTPS to `notes.example`, with `fields`.
fn head(target: Option<&str>, fields: &[(&str, &[u8])]) -> Head {
    Head {
        method: "GET".to_owned(),
        scheme: Some("https".to_owned()),
        authority: Some("notes.example".to_owned()),
        target: target.map(str::to_owned),
        fields: fields
            .iter()
            .map(|(name, value)| ((*name).to_owned(), value.to_vec()))
            .collect(),
    }
}

#[test]
fn a_request_is_its_method_its_whole_uri_its_fields_and_its_body() {
    let fields: &[(&str, &[u8])] = &[
        ("accept", b"text/plain"),
        ("x-many", b"one"),
        ("x-many", b"two"),
    ];
    let mut sent = head(Some("/notes/1?full=yes"), fields);
    sent.method = "PATCH".to_owned();
    let request = sent.request(b"body".to_vec()).unwrap();
    assert_eq!(request.method(), Method::PATCH);
    assert_eq!(request.uri(), "https://notes.example/notes/1?full=yes");
    assert_eq!(request.uri().path(), "/notes/1");
    assert_eq!(request.headers()["accept"], "text/plain");
    let many: Vec<_> = request.headers().get_all("x-many").iter().collect();
    assert_eq!(many, ["one", "two"]);
    assert_eq!(request.body(), b"body");
}

#[test]
fn the_client_spin_names_is_put_beside_the_request() {
    let sent = head(None, &[("spin-client-addr", b"192.0.2.7:52341")]);
    let request = sent.request(Vec::new()).unwrap();
    let peer = request.extensions().get::<Peer>().copied();
    assert_eq!(peer.map(Peer::subject).as_deref(), Some("192.0.2.7"));
    let request = head(None, &[]).request(Vec::new()).unwrap();
    assert_eq!(request.extensions().get::<Peer>(), None);
}

#[test]
fn a_head_is_told_from_every_other_method() {
    let mut sent = head(None, &[]);
    assert!(!sent.is_head());
    sent.method = "HEAD".to_owned();
    assert!(sent.is_head());
    sent.method = "head".to_owned();
    assert!(!sent.is_head());
}

#[test]
fn a_method_of_the_request_s_own_is_kept() {
    let mut sent = head(None, &[]);
    sent.method = "PURGE".to_owned();
    let request = sent.request(Vec::new()).unwrap();
    assert_eq!(request.method().as_str(), "PURGE");
}

#[test]
fn a_request_without_a_host_field_gains_one_of_its_authority() {
    let request = head(Some("/"), &[]).request(Vec::new()).unwrap();
    assert_eq!(request.headers()[HOST], "notes.example");
    assert_eq!(request.headers().get_all(HOST).iter().count(), 1);
    let named = head(Some("/"), &[("Host", b"other.example")]);
    let request = named.request(Vec::new()).unwrap();
    let hosts: Vec<_> = request.headers().get_all(HOST).iter().collect();
    assert_eq!(hosts, ["other.example"]);
}

#[test]
fn a_request_the_host_names_no_scheme_or_authority_of_is_its_target_alone() {
    let mut sent = head(Some("/a?b=c"), &[]);
    sent.scheme = None;
    let request = sent.request(Vec::new()).unwrap();
    assert_eq!(request.uri(), "/a?b=c");
    assert_eq!(request.uri().scheme(), None);
    assert_eq!(request.headers()[HOST], "notes.example");
    let mut sent = head(Some("/a"), &[]);
    sent.authority = None;
    let request = sent.request(Vec::new()).unwrap();
    assert_eq!(request.uri(), "/a");
    assert!(!request.headers().contains_key(HOST));
}

#[test]
fn a_request_with_no_target_is_one_of_the_root() {
    let request = head(None, &[]).request(Vec::new()).unwrap();
    assert_eq!(request.uri(), "https://notes.example/");
}

#[test]
fn a_request_that_is_no_http_request_is_refused_by_what_is_wrong() {
    let mut sent = head(None, &[]);
    sent.method = "GET POST".to_owned();
    assert_eq!(sent.request(Vec::new()).err(), Some(Unreceived::Method));
    assert_eq!(
        head(Some("/a b"), &[]).request(Vec::new()).err(),
        Some(Unreceived::Target)
    );
    let mut sent = head(None, &[]);
    sent.scheme = Some("not a scheme".to_owned());
    assert_eq!(sent.request(Vec::new()).err(), Some(Unreceived::Target));
    let mut sent = head(None, &[]);
    sent.authority = Some("a b".to_owned());
    assert_eq!(sent.request(Vec::new()).err(), Some(Unreceived::Target));
    // An authority that is no URI's is still read as a field where the host
    // names no scheme, and a field holds no line end.
    let mut sent = head(None, &[]);
    sent.scheme = None;
    sent.authority = Some("a\nb".to_owned());
    assert_eq!(sent.request(Vec::new()).err(), Some(Unreceived::Field));
    let fields: &[(&str, &[u8])] = &[("bad name", b"x")];
    assert_eq!(
        head(None, fields).request(Vec::new()).err(),
        Some(Unreceived::Field)
    );
    let fields: &[(&str, &[u8])] = &[("x-line", b"a\nb")];
    assert_eq!(
        head(None, fields).request(Vec::new()).err(),
        Some(Unreceived::Field)
    );
}

#[test]
fn a_refusal_names_what_was_wrong_and_never_quotes_it() {
    assert_eq!(
        Unreceived::Method.to_string(),
        "its method is no method's name"
    );
    assert_eq!(
        Unreceived::Target.to_string(),
        "its scheme, its authority or its target is no part of a URI"
    );
    assert_eq!(
        Unreceived::Field.to_string(),
        "a field's name or value is none a request holds"
    );
}

#[test]
fn a_head_shows_its_method_and_the_names_of_its_fields_alone() {
    let sent = head(
        Some("/?token=tok-4f9a"),
        &[("authorization", b"Bearer tok-4f9a")],
    );
    let shown = format!("{sent:?}");
    assert_eq!(
        shown,
        "Head { method: \"GET\", fields: [\"authorization\"], .. }"
    );
}
