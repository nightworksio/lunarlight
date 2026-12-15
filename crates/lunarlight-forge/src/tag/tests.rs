use super::*;
use crate::api::{Api, Limits};
use crate::testing::{asked, first, shown};

const COMMIT_SHA: &str = "c0ffee0000000000000000000000000000000001";
const TAG_SHA: &str = "7a90000000000000000000000000000000000002";
const OUTER_SHA: &str = "7a90000000000000000000000000000000000003";

fn github() -> Repository {
    Api::github().repository("a/b").unwrap()
}

fn gitlab() -> Repository {
    Api::gitlab().repository("g/p").unwrap()
}

fn forgejo() -> Repository {
    Api::codeberg().repository("a/b").unwrap()
}

fn listed(forge: Forge, body: &str) -> Vec<Tag> {
    page(forge, body.as_bytes())
        .unwrap()
        .into_iter()
        .map(|(stamp, tag)| {
            let tag = tag.unwrap();
            assert_eq!((stamp.id(), stamp.at()), (tag.name(), None));
            tag
        })
        .collect()
}

/// `at`, written as RFC 3339 writes it.
fn time(at: Option<jiff::Timestamp>) -> Option<String> {
    at.map(|at| at.to_string())
}

#[test]
fn each_forge_lists_its_tags() {
    let hub = format!(
        r#"[{{"name": "v1.0.0", "commit": {{"sha": "{COMMIT_SHA}", "url": "u"}}, "zipball_url": "z"}}]"#
    );
    let read = listed(Forge::GitHub, &hub);
    assert_eq!(read[0].name(), "v1.0.0");
    assert_eq!(read[0].commit(), COMMIT_SHA);
    assert_eq!((read[0].message(), read[0].created()), (None, None));
    assert_eq!((read[0].committed(), read[0].object()), (None, None));
    let lab = format!(
        r#"[{{"name": "v2", "message": "Second\n", "target": "{TAG_SHA}", "commit": {{"id": "{COMMIT_SHA}", "committed_date": "2026-01-01T00:00:00Z"}}, "created_at": "2026-01-02T00:00:00.000Z", "protected": false}},
            {{"name": "v1", "message": "", "target": "{COMMIT_SHA}", "commit": {{"id": "{COMMIT_SHA}"}}, "created_at": null}}]"#
    );
    let read = listed(Forge::GitLab, &lab);
    assert_eq!((read[0].name(), read[0].commit()), ("v2", COMMIT_SHA));
    assert_eq!(read[0].message(), Some("Second\n"));
    assert_eq!(
        read[0].created().map(|at| at.to_string()).as_deref(),
        Some("2026-01-02T00:00:00Z")
    );
    assert_eq!((read[1].message(), read[1].created()), (None, None));
    assert_eq!(read[0].object(), Some(TAG_SHA));
    assert_eq!(
        time(read[0].committed()).as_deref(),
        Some("2026-01-01T00:00:00Z")
    );
    assert_eq!((read[1].object(), read[1].committed()), (None, None));
    let jo = format!(
        r#"[{{"name": "v2", "message": "Second", "id": "{TAG_SHA}", "commit": {{"sha": "{COMMIT_SHA}", "created": "2026-01-01T00:00:00Z"}}}},
            {{"name": "v1", "message": "the commit's own", "id": "{COMMIT_SHA}", "commit": {{"sha": "{COMMIT_SHA}"}}}}]"#
    );
    let read = listed(Forge::Forgejo, &jo);
    assert_eq!(
        (read[0].message(), read[0].commit()),
        (Some("Second"), COMMIT_SHA)
    );
    assert_eq!((read[1].message(), read[1].created()), (None, None));
    assert_eq!(read[0].object(), Some(TAG_SHA));
    assert_eq!(
        time(read[0].committed()).as_deref(),
        Some("2026-01-01T00:00:00Z")
    );
    assert_eq!((read[1].object(), read[1].committed()), (None, None));
    for (forge, body) in [
        (Forge::GitHub, r#"{"name": "v1"}"#),
        (Forge::GitHub, r#"[{"name": "v1"}]"#),
        (
            Forge::GitLab,
            r#"[{"name": "v1", "commit": {"id": "c"}, "created_at": "then"}]"#,
        ),
        (
            Forge::Forgejo,
            r#"[{"name": "v1", "commit": {"sha": "c"}}]"#,
        ),
        (
            Forge::GitLab,
            r#"[{"name": "v1", "commit": {"id": "c", "committed_date": "then"}}]"#,
        ),
        (
            Forge::Forgejo,
            r#"[{"name": "v1", "id": "c", "commit": {"sha": "c", "created": "then"}}]"#,
        ),
    ] {
        assert_eq!(
            page(forge, body.as_bytes()).unwrap_err().reason(),
            Kind::Malformed
        );
    }
}

#[test]
fn a_listing_asks_each_forge_where_it_keeps_its_tags() {
    assert_eq!(
        shown(&first(github().tags())).0,
        "https://api.github.com/repos/a/b/tags?per_page=100"
    );
    assert_eq!(
        shown(&first(gitlab().tags())).0,
        "https://gitlab.com/api/v4/projects/g%2Fp/repository/tags?per_page=100"
    );
    assert_eq!(
        shown(&first(forgejo().tags())).0,
        "https://codeberg.org/api/v1/repos/a/b/tags?limit=50"
    );
}

fn reference(kind: &str, sha: &str) -> String {
    format!(r#"{{"ref": "refs/tags/v1", "object": {{"type": "{kind}", "sha": "{sha}"}}}}"#)
}

fn object(message: &str, date: &str, kind: &str, sha: &str) -> String {
    format!(
        r#"{{"tag": "v1", "message": "{message}", "tagger": {{"name": "n", "date": "{date}"}}, "object": {{"type": "{kind}", "sha": "{sha}"}}}}"#
    )
}

fn commit(date: &str) -> String {
    format!(
        r#"{{"sha": "{COMMIT_SHA}", "committer": {{"name": "n", "date": "{date}"}}, "message": "m"}}"#
    )
}

#[test]
fn github_follows_a_tag_s_reference_to_its_commit() {
    let (urls, found) = asked(
        github().tag("v1").unwrap(),
        &[
            (200, &reference("commit", COMMIT_SHA)),
            (200, &commit("2026-02-01T00:00:00Z")),
        ],
    );
    assert_eq!(
        urls,
        [
            "GET https://api.github.com/repos/a/b/git/ref/tags/v1".to_owned(),
            format!("GET https://api.github.com/repos/a/b/git/commits/{COMMIT_SHA}")
        ]
    );
    let tag = found.unwrap().unwrap();
    assert_eq!((tag.name(), tag.commit()), ("v1", COMMIT_SHA));
    assert_eq!(
        (tag.message(), tag.created(), tag.object()),
        (None, None, None)
    );
    assert_eq!(
        time(tag.committed()).as_deref(),
        Some("2026-02-01T00:00:00Z")
    );
    let (_, found) = asked(
        github().tag("v1").unwrap(),
        &[
            (200, &reference("commit", COMMIT_SHA)),
            (200, r#"{"sha": "c"}"#),
        ],
    );
    assert_eq!(found.unwrap().unwrap().committed(), None);
    let (_, found) = asked(
        github().tag("v1").unwrap(),
        &[
            (200, &reference("commit", COMMIT_SHA)),
            (200, &commit("then")),
        ],
    );
    assert_eq!(found.unwrap_err().reason(), Kind::Malformed);
    let (_, found) = asked(
        github().tag("v1").unwrap(),
        &[(200, &reference("commit", "abc"))],
    );
    assert_eq!(found.unwrap_err().reason(), Kind::Malformed);
    let annotated = object("Release one", "2026-03-01T00:00:00Z", "commit", COMMIT_SHA);
    let (urls, found) = asked(
        github().tag("v1").unwrap(),
        &[(200, &reference("tag", TAG_SHA)), (200, &annotated)],
    );
    assert_eq!(
        urls[1],
        format!("GET https://api.github.com/repos/a/b/git/tags/{TAG_SHA}")
    );
    let tag = found.unwrap().unwrap();
    assert_eq!(tag.commit(), COMMIT_SHA);
    assert_eq!(tag.message(), Some("Release one"));
    assert_eq!((tag.object(), tag.committed()), (Some(TAG_SHA), None));
    assert_eq!(
        tag.created().map(|at| at.to_string()).as_deref(),
        Some("2026-03-01T00:00:00Z")
    );
    let outer = object("Outer", "2026-03-02T00:00:00Z", "tag", TAG_SHA);
    let inner = object("Inner", "2026-03-01T00:00:00Z", "commit", COMMIT_SHA);
    let (urls, found) = asked(
        github().tag("v1").unwrap(),
        &[
            (200, &reference("tag", OUTER_SHA)),
            (200, &outer),
            (200, &inner),
        ],
    );
    assert_eq!(urls.len(), 3);
    let tag = found.unwrap().unwrap();
    assert_eq!((tag.commit(), tag.message()), (COMMIT_SHA, Some("Outer")));
    assert_eq!(tag.object(), Some(OUTER_SHA));
    assert_eq!(
        tag.created().map(|at| at.to_string()).as_deref(),
        Some("2026-03-02T00:00:00Z")
    );
    let blank = object("  ", "2026-03-01T00:00:00Z", "commit", COMMIT_SHA);
    let (_, found) = asked(
        github().tag("v1").unwrap(),
        &[(200, &reference("tag", TAG_SHA)), (200, &blank)],
    );
    assert_eq!(found.unwrap().unwrap().message(), None);
    let untagged =
        format!(r#"{{"message": "m", "object": {{"type": "commit", "sha": "{COMMIT_SHA}"}}}}"#);
    let (_, found) = asked(
        github().tag("v1").unwrap(),
        &[(200, &reference("tag", TAG_SHA)), (200, &untagged)],
    );
    assert_eq!(found.unwrap().unwrap().created(), None);
}

#[test]
fn a_chain_of_tags_is_followed_as_far_as_a_listing_s_pages() {
    let chained = Api::github()
        .limits(Limits::default().pages(2))
        .repository("a/b")
        .unwrap();
    let outer = object("Outer", "2026-03-02T00:00:00Z", "tag", TAG_SHA);
    let (urls, found) = asked(
        chained.tag("v1").unwrap(),
        &[
            (200, &reference("tag", OUTER_SHA)),
            (200, &outer),
            (200, &outer),
        ],
    );
    assert_eq!(urls.len(), 3);
    assert_eq!(found.unwrap_err().reason(), Kind::Malformed);
    let tree = reference("tree", TAG_SHA);
    let (_, found) = asked(github().tag("v1").unwrap(), &[(200, &tree)]);
    assert_eq!(found.unwrap_err().reason(), Kind::Malformed);
    let blob = object("m", "2026-03-01T00:00:00Z", "blob", COMMIT_SHA);
    let (_, found) = asked(
        github().tag("v1").unwrap(),
        &[(200, &reference("tag", TAG_SHA)), (200, &blob)],
    );
    assert_eq!(found.unwrap_err().reason(), Kind::Malformed);
    let undated = object("m", "then", "commit", COMMIT_SHA);
    let (_, found) = asked(
        github().tag("v1").unwrap(),
        &[(200, &reference("tag", TAG_SHA)), (200, &undated)],
    );
    assert_eq!(found.unwrap_err().reason(), Kind::Malformed);
    let unnamed = reference("tag", "../x");
    let (_, found) = asked(github().tag("v1").unwrap(), &[(200, &unnamed)]);
    assert_eq!(found.unwrap_err().reason(), Kind::Malformed);
}

#[test]
fn gitlab_and_forgejo_read_a_tag_as_they_list_it() {
    let lab = format!(
        r#"{{"name": "v1", "message": "One", "commit": {{"id": "{COMMIT_SHA}"}}, "created_at": "2026-01-02T00:00:00Z"}}"#
    );
    let (urls, found) = asked(gitlab().tag("release/v1").unwrap(), &[(200, &lab)]);
    assert_eq!(
        urls,
        ["GET https://gitlab.com/api/v4/projects/g%2Fp/repository/tags/release%2Fv1"]
    );
    assert_eq!(found.unwrap().unwrap().message(), Some("One"));
    let light = format!(
        r#"{{"name": "v1", "message": "c", "id": "{COMMIT_SHA}", "commit": {{"sha": "{COMMIT_SHA}"}}}}"#
    );
    let (urls, found) = asked(forgejo().tag("release/v1").unwrap(), &[(200, &light)]);
    assert_eq!(
        urls,
        ["GET https://codeberg.org/api/v1/repos/a/b/tags/release/v1"]
    );
    assert_eq!(found.unwrap().unwrap().message(), None);
    let annotated = format!(
        r#"{{"name": "v1", "message": "One", "id": "{TAG_SHA}", "commit": {{"sha": "{COMMIT_SHA}", "created": "2026-01-01T00:00:00Z"}}}}"#
    );
    let tagged = object("One", "2026-03-01T00:00:00Z", "commit", COMMIT_SHA);
    let (urls, found) = asked(
        forgejo().tag("v1").unwrap(),
        &[(200, &annotated), (200, &tagged)],
    );
    assert_eq!(
        urls[1],
        format!("GET https://codeberg.org/api/v1/repos/a/b/git/tags/{TAG_SHA}")
    );
    let tag = found.unwrap().unwrap();
    assert_eq!((tag.commit(), tag.message()), (COMMIT_SHA, Some("One")));
    assert_eq!(tag.object(), Some(TAG_SHA));
    assert_eq!(
        time(tag.committed()).as_deref(),
        Some("2026-01-01T00:00:00Z")
    );
    assert_eq!(
        tag.created().map(|at| at.to_string()).as_deref(),
        Some("2026-03-01T00:00:00Z")
    );
    let named = format!(
        r#"{{"name": "v1", "message": "One", "id": "a/../b", "commit": {{"sha": "{COMMIT_SHA}"}}}}"#
    );
    let (_, found) = asked(forgejo().tag("v1").unwrap(), &[(200, &named)]);
    assert_eq!(found.unwrap_err().reason(), Kind::Malformed);
    let unread = r#"{"name": "v1", "commit": {"id": "c"}, "created_at": "then"}"#;
    let (_, found) = asked(gitlab().tag("v1").unwrap(), &[(200, unread)]);
    assert_eq!(found.unwrap_err().reason(), Kind::Malformed);
    let undated = format!(
        r#"{{"name": "v1", "id": "{TAG_SHA}", "commit": {{"sha": "{COMMIT_SHA}", "created": "then"}}}}"#
    );
    let (_, found) = asked(forgejo().tag("v1").unwrap(), &[(200, &undated)]);
    assert_eq!(found.unwrap_err().reason(), Kind::Malformed);
}

#[test]
fn a_tag_not_there_is_nothing_and_a_refusal_is_said() {
    for repository in [github(), gitlab(), forgejo()] {
        let (_, found) = asked(repository.tag("v1").unwrap(), &[(404, "{}")]);
        assert_eq!(found.unwrap(), None);
        let (_, found) = asked(repository.tag("v1").unwrap(), &[(403, "{}")]);
        assert_eq!(found.unwrap_err().reason(), Kind::Forbidden);
    }
    let (_, found) = asked(
        github().tag("v1").unwrap(),
        &[(200, &reference("tag", TAG_SHA)), (404, "{}")],
    );
    assert_eq!(found.unwrap_err().reason(), Kind::Answered);
}

#[test]
fn a_tag_started_again_is_read_from_its_name() {
    let mut flow = github().tag("v1").unwrap();
    flow.start();
    flow.answer(lunarlight_testkit::exchange::response(
        200,
        &[],
        reference("tag", TAG_SHA),
    ))
    .unwrap();
    assert!(shown(&flow.start()).0.ends_with("/git/ref/tags/v1"));
    let (_, found) = asked(flow, &[(404, "{}")]);
    assert_eq!(found.unwrap(), None);
}

#[test]
fn a_tag_s_name_that_names_nothing_is_refused() {
    let long = "a".repeat(crate::MOST_NAME + 1);
    for name in ["", "a//b", "a/..", "./a", &long] {
        assert_eq!(
            github().tag(name).unwrap_err().reason(),
            Kind::BadName,
            "{name}"
        );
        assert_eq!(
            forgejo().tag(name).unwrap_err().reason(),
            Kind::BadName,
            "{name}"
        );
    }
    for name in ["", "..", &long] {
        assert_eq!(
            gitlab().tag(name).unwrap_err().reason(),
            Kind::BadName,
            "{name}"
        );
    }
    assert_eq!(
        shown(&first(github().tag("a b/c").unwrap())).0,
        "https://api.github.com/repos/a/b/git/ref/tags/a%20b/c"
    );
}
