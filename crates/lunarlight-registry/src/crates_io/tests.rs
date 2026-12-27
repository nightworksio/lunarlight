use super::*;

#[test]
fn a_crate_s_versions_are_asked_for_by_date() {
    assert_eq!(
        path("jiff", 30),
        "/crates/jiff/versions?per_page=30&sort=date"
    );
    assert_eq!(versions_path("a_b"), "/crates/a_b/versions");
    assert_eq!(
        page("jiff", "0.2.38"),
        "https://crates.io/crates/jiff/0.2.38"
    );
}

#[test]
fn a_page_leaves_out_the_yanked_and_names_the_next_by_its_query() {
    let body = br#"{
        "versions": [
            {"num": "0.2.38", "created_at": "2026-10-06T15:01:05.919581Z", "yanked": false},
            {"num": "0.2.37", "created_at": "2026-09-01T00:00:00Z", "yanked": true},
            {"num": "1.0.0-rc.1", "created_at": "2026-08-01T00:00:00Z", "yanked": false}
        ],
        "meta": {"total": 3, "next_page": "?per_page=2&sort=date&seek=abc"}
    }"#;
    let page = found(body).unwrap();
    let versions: Vec<&str> = page.found.iter().map(Release::version).collect();
    assert_eq!(versions, ["0.2.38", "1.0.0-rc.1"]);
    assert!(page.found[1].is_pre_release());
    assert_eq!(page.next.as_deref(), Some("?per_page=2&sort=date&seek=abc"));
    let last = br#"{"versions": [], "meta": {"next_page": null}}"#;
    assert_eq!(crate::crates_io::found(last).unwrap().next, None);
    let unpaged = br#"{"versions": []}"#;
    assert_eq!(crate::crates_io::found(unpaged).unwrap().next, None);
}

#[test]
fn a_page_reaches_back_to_its_earliest_version_yanked_or_not() {
    let body = br#"{"versions": [
        {"num": "0.2.38", "created_at": "2026-10-06T00:00:00Z", "yanked": false},
        {"num": "0.2.37", "created_at": "2026-09-01T00:00:00Z", "yanked": true}
    ]}"#;
    let oldest = found(body).unwrap().oldest;
    assert_eq!(oldest, "2026-09-01T00:00:00Z".parse().ok());
    let empty = found(br#"{"versions": []}"#).unwrap();
    assert_eq!(empty.oldest, None);
}

#[test]
fn a_page_that_names_its_next_as_no_query_or_lists_otherwise_is_refused() {
    for body in [
        r#"{"versions": [], "meta": {"next_page": "https://elsewhere.example/?a"}}"#,
        r#"{"versions": [{"num": "1.0.0", "created_at": "then", "yanked": false}]}"#,
        r#"{"versions": [{"num": "1.0.0", "created_at": "2026-01-01T00:00:00Z"}]}"#,
        "[]",
    ] {
        assert_eq!(
            found(body.as_bytes()).unwrap_err().reason(),
            Kind::Malformed,
            "{body}"
        );
    }
}

#[test]
fn an_owner_is_a_user_or_a_team_by_its_id() {
    assert_eq!(
        owner_id(br#"{"user": {"id": 3618, "login": "a"}}"#),
        Ok(3618)
    );
    assert_eq!(owner_id(br#"{"team": {"id": 8138}}"#), Ok(8138));
    assert_eq!(owner_id(b"{}").unwrap_err().reason(), Kind::Malformed);
    assert_eq!(owner_id(b"[]").unwrap_err().reason(), Kind::Malformed);
}

#[test]
fn an_owner_s_crates_are_listed_by_name_page_by_page() {
    let body = br#"{"crates": [{"id": "serde", "name": "serde"}, {"name": "serde_core"}],
        "meta": {"total": 5, "next_page": "?team_id=8138&per_page=2&page=2", "prev_page": null}}"#;
    let page = crates(body).unwrap();
    assert_eq!(page.counted, Some(5));
    let names: Vec<&str> = page.named.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["serde", "serde_core"]);
    assert_eq!(
        page.next.as_deref(),
        Some("?team_id=8138&per_page=2&page=2")
    );
    assert_eq!(
        crates(br#"{"crates": {}}"#).unwrap_err().reason(),
        Kind::Malformed
    );
}
