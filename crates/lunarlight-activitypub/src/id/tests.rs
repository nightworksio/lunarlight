use super::*;

const KEY: &str = "https://social.example/users/ana#main-key";
const ANA: &str = "https://social.example/users/ana";

#[test]
fn a_key_is_read_from_its_document_without_its_fragment() {
    assert_eq!(document_of(KEY), ANA);
    assert_eq!(document_of(ANA), ANA);
    assert_eq!(
        document_of("https://a.example/k#a#b"),
        "https://a.example/k"
    );
}

#[test]
fn an_id_has_an_origin_only_where_it_is_the_url_the_parser_reads() {
    let ids = Ids::new();
    for (id, read) in [
        (KEY, "https://social.example"),
        (ANA, "https://social.example"),
        (
            "https://xn--bcher-kva.example/u?x=1#k",
            "https://xn--bcher-kva.example",
        ),
        ("https://a-b.example/users/%61na", "https://a-b.example"),
    ] {
        assert_eq!(ids.origin(id).as_deref(), Some(read), "{id}");
    }
    for id in [
        "https://social.example",
        "http://social.example/users/ana",
        "https://Social.example/users/ana",
        "https://social.example:443/users/ana",
        "https://social.example:8443/users/ana",
        "https://ana@social.example/users/ana",
        "https://:pw@social.example/users/ana",
        "https://@social.example/users/ana",
        "https://social.example\\evil/users/ana",
        "https://soc\tial.example/users/ana",
        "https://social.example/users/../admin",
        "https://social.example/./users/ana",
        "https://a.example/x/%2E%2E/y",
        "https://a.example/%2e%2e/b",
        "https://social.example/users/ana x",
        "https://bücher.example/",
        "https://1572395042/users/ana",
        "https://93.184.216.042/users/ana",
        "https://0x5db8d822/users/ana",
        "https://93.184.216.34/users/ana",
        "https://[2606:4700::1111]/users/ana",
        "https://social.example./users/ana",
        "https://a..b/users/ana",
        "https:///users/ana",
        "social.example/users/ana",
        "mailto:ana@social.example",
    ] {
        assert_eq!(ids.origin(id), None, "{id}");
    }
}

#[test]
fn an_id_host_is_held_to_the_host_name_grammar_and_not_the_parsers() {
    let ids = Ids::new();
    let longest = format!("https://{}.example/users/ana", "a".repeat(63));
    assert_eq!(
        ids.origin(&longest),
        Some(format!("https://{}.example", "a".repeat(63)))
    );
    let longer = format!("https://{}.example/users/ana", "a".repeat(64));
    let whole = format!("https://{}a/users/ana", "a.".repeat(127));
    for id in [
        "https://social_media.example/users/ana",
        "https://_dmarc.social.example/users/ana",
        "https://-social.example/users/ana",
        "https://social-.example/users/ana",
        "https://soc~ial.example/users/ana",
        longer.as_str(),
        whole.as_str(),
    ] {
        assert_eq!(ids.origin(id), None, "{id}");
    }
}

#[test]
fn ids_on_one_origin_are_the_same_origin_and_others_are_not() {
    let ids = Ids::new();
    assert!(ids.same_origin(KEY, ANA));
    assert!(!ids.same_origin(KEY, "https://other.example/users/ana"));
    assert!(!ids.same_origin("https://Social.example/x", "https://Social.example/y"));
    assert!(!ids.same_origin("nothing", "nothing"));
}

#[test]
fn a_server_under_test_may_be_taken_at_plain_http_and_a_port() {
    let local = "http://localhost:3000/users/ana";
    assert_eq!(Ids::new().origin(local), None);
    assert_eq!(Ids::new().with_http().origin(local), None);
    assert_eq!(Ids::new().with_ports().origin(local), None);
    let testing = Ids::new().with_http().with_ports();
    assert!(testing.http() && testing.ports());
    assert!(!Ids::new().http() && !Ids::new().ports());
    assert_eq!(
        testing.origin(local).as_deref(),
        Some("http://localhost:3000")
    );
    assert_eq!(
        testing.origin("http://localhost/users/ana").as_deref(),
        Some("http://localhost")
    );
    // A default port is written away by the parser, so it is still refused.
    assert_eq!(testing.origin("http://localhost:80/users/ana"), None);
    assert_eq!(testing.origin("ftp://localhost/users/ana"), None);
    assert!(!testing.same_origin(local, "http://localhost:3001/users/ana"));
    assert_eq!(Ids::default(), Ids::new());
}

#[test]
fn an_authority_is_the_host_and_any_port() {
    let ids = Ids::new().with_ports();
    let url = ids.url("https://a.example:8443/x").unwrap();
    assert_eq!(authority_of(&url), "a.example:8443");
    let url = ids.url("https://a.example/x").unwrap();
    assert_eq!(authority_of(&url), "a.example");
}
