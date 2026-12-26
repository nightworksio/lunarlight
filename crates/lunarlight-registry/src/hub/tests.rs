use super::*;

#[test]
fn an_official_image_is_in_library_and_shown_under_its_own_name() {
    assert_eq!(
        path("library/caddy", 30, TagOrder::LastUpdated),
        "/namespaces/library/repositories/caddy/tags?page_size=30&ordering=last_updated"
    );
    assert_eq!(
        page("library/caddy", "2.11.7"),
        "https://hub.docker.com/_/caddy/tags?name=2.11.7"
    );
    assert_eq!(
        page("acme/app", "0.1.0"),
        "https://hub.docker.com/r/acme/app/tags?name=0.1.0"
    );
    assert_eq!(
        repositories_path("caddy", 100),
        "/namespaces/caddy/repositories?page_size=100"
    );
}

#[test]
fn a_tag_was_published_when_it_was_last_pushed_or_else_updated() {
    let body = br#"{"count": 3, "next": "https://hub.docker.com/v2/namespaces/acme/repositories/app/tags?page=2",
        "results": [
            {"name": "0.1.0", "tag_last_pushed": "2026-10-01T00:00:00Z", "last_updated": "2026-10-02T00:00:00Z"},
            {"name": "0.0.9", "last_updated": "2026-09-01T00:00:00Z"},
            {"name": "untimed", "tag_last_pushed": null}
        ]}"#;
    let page = found(body, TagOrder::LastUpdated).unwrap();
    let read: Vec<(&str, Option<String>)> = page
        .found
        .iter()
        .map(|release| {
            (
                release.version(),
                release.published().map(|at| at.to_string()),
            )
        })
        .collect();
    assert_eq!(
        read,
        [
            ("0.1.0", Some("2026-10-01T00:00:00Z".to_owned())),
            ("0.0.9", Some("2026-09-01T00:00:00Z".to_owned())),
            ("untimed", None),
        ]
    );
    // The listing is ordered by the update, never by the push before it.
    assert_eq!(page.oldest, "2026-09-01T00:00:00Z".parse().ok());
    assert_eq!(
        page.next.as_deref(),
        Some("https://hub.docker.com/v2/namespaces/acme/repositories/app/tags?page=2")
    );
    assert_eq!(
        crate::hub::found(
            br#"{"results": [{"name": "a", "last_updated": "soon"}]}"#,
            TagOrder::LastUpdated
        )
        .unwrap_err()
        .reason(),
        Kind::Malformed
    );
}

#[test]
fn a_page_reaches_back_by_its_updates_alone() {
    let pushed_long_ago = br#"{"results": [
        {"name": "2.0", "tag_last_pushed": "2020-01-01T00:00:00Z", "last_updated": "2026-10-02T00:00:00Z"},
        {"name": "1.9", "tag_last_pushed": "2026-10-01T00:00:00Z", "last_updated": "2026-10-01T00:00:00Z"}
    ]}"#;
    let page = found(pushed_long_ago, TagOrder::LastUpdated).unwrap();
    assert_eq!(page.oldest, "2026-10-01T00:00:00Z".parse().ok());
    let never_updated =
        br#"{"results": [{"name": "1.0", "tag_last_pushed": "2020-01-01T00:00:00Z"}]}"#;
    let page = found(never_updated, TagOrder::LastUpdated).unwrap();
    assert_eq!(page.oldest, None);
    assert_eq!(
        page.found[0].published(),
        "2020-01-01T00:00:00Z".parse().ok()
    );
}

#[test]
fn tags_listed_by_name_reach_back_to_no_moment() {
    assert_eq!(
        path("acme/app", 30, TagOrder::Name),
        "/namespaces/acme/repositories/app/tags?page_size=30&ordering=name"
    );
    let body =
        br#"{"next": "n", "results": [{"name": "1.0", "last_updated": "2020-01-01T00:00:00Z"}]}"#;
    let page = found(body, TagOrder::Name).unwrap();
    assert_eq!(page.oldest, None);
    assert_eq!(page.next.as_deref(), Some("n"));
    assert_eq!(page.found.len(), 1);
}

#[test]
fn an_order_is_found_by_the_name_docker_hub_takes() {
    assert_eq!(TagOrder::default(), TagOrder::LastUpdated);
    assert_eq!(TagOrder::named("last_updated"), Some(TagOrder::LastUpdated));
    assert_eq!(TagOrder::named("name"), Some(TagOrder::Name));
    assert_eq!(TagOrder::named("-name"), None);
    assert_eq!(TagOrder::nearest("nme"), Some(TagOrder::Name));
}

#[test]
fn an_exchange_answers_a_token_or_none() {
    assert_eq!(
        exchanged(br#"{"access_token": "jwt-1"}"#),
        Ok("jwt-1".to_owned())
    );
    for body in ["{}", r#"{"access_token": ""}"#, r#"{"access_token": null}"#] {
        assert_eq!(
            exchanged(body.as_bytes()).unwrap_err().reason(),
            Kind::NoToken,
            "{body}"
        );
    }
    assert_eq!(exchanged(b"[]").unwrap_err().reason(), Kind::Malformed);
}

#[test]
fn a_namespace_lists_its_repositories_with_whether_each_is_private() {
    let body = br#"{"count": 2, "next": null, "results": [
        {"name": "caddy", "namespace": "caddy", "is_private": false},
        {"name": "secret", "namespace": "caddy", "is_private": true},
        {"name": "older", "namespace": "caddy"}
    ]}"#;
    let page = repositories(body).unwrap();
    assert_eq!(
        page.named,
        [
            ("caddy/caddy".to_owned(), Some(false)),
            ("caddy/secret".to_owned(), Some(true)),
            ("caddy/older".to_owned(), None),
        ]
    );
    assert_eq!((page.counted, page.next), (Some(2), None));
    let uncounted = repositories(br#"{"results": []}"#).unwrap();
    assert_eq!(uncounted, Listing::default());
    assert_eq!(
        repositories(br#"{"results": [{"name": "a"}]}"#)
            .unwrap_err()
            .reason(),
        Kind::Malformed
    );
}
