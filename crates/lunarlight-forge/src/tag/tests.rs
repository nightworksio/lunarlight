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
    assert_eq!(read[0].commit(), Some(COMMIT_SHA));
    assert_eq!((read[0].message(), read[0].created()), (None, None));
    assert_eq!((read[0].committed(), read[0].object()), (None, None));
    let lab = format!(
        r#"[{{"name": "v2", "message": "Second\n", "target": "{TAG_SHA}", "commit": {{"id": "{COMMIT_SHA}", "committed_date": "2026-01-01T00:00:00Z"}}, "created_at": "2026-01-02T00:00:00.000Z", "protected": false}},
            {{"name": "v1", "message": "", "target": "{COMMIT_SHA}", "commit": {{"id": "{COMMIT_SHA}"}}, "created_at": null}}]"#
    );
    let read = listed(Forge::GitLab, &lab);
    assert_eq!((read[0].name(), read[0].commit()), ("v2", Some(COMMIT_SHA)));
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
        (read[0].message(), read[0].target()),
        (Some("Second"), &TagTarget::Unsaid(COMMIT_SHA.to_owned()))
    );
    assert_eq!(read[0].commit(), None);
    assert_eq!((read[1].message(), read[1].created()), (None, None));
    assert_eq!(read[0].object(), Some(TAG_SHA));
    // What Forgejo names as when the commit was made is when it was tagged.
    assert_eq!(
        time(read[0].created()).as_deref(),
        Some("2026-01-01T00:00:00Z")
    );
    assert_eq!(read[0].committed(), None);
    assert_eq!(read[1].commit(), Some(COMMIT_SHA));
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
    assert_eq!((tag.name(), tag.commit()), ("v1", Some(COMMIT_SHA)));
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
    assert_eq!(tag.commit(), Some(COMMIT_SHA));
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
    assert_eq!(
        (tag.commit(), tag.message()),
        (Some(COMMIT_SHA), Some("Outer"))
    );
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

/// Another object than a commit, of the kind `kind`.
fn other(kind: ObjectKind, id: &str) -> TagTarget {
    TagTarget::Object {
        kind,
        id: id.to_owned(),
    }
}

#[test]
fn a_chain_of_tags_is_followed_as_far_as_a_listing_s_pages_and_on_from_there() {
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
    let tag = found.unwrap().unwrap();
    assert_eq!(tag.target(), &other(ObjectKind::Tag, TAG_SHA));
    assert_eq!((tag.commit(), tag.message()), (None, Some("Outer")));
    let inner = object("Inner", "2026-03-01T00:00:00Z", "commit", COMMIT_SHA);
    let (urls, found) = asked(
        chained.complete_tag(&tag).unwrap().unwrap(),
        &[(200, &inner)],
    );
    assert_eq!(
        urls,
        [format!(
            "GET https://api.github.com/repos/a/b/git/tags/{TAG_SHA}"
        )]
    );
    let whole = found.unwrap().unwrap();
    assert_eq!(
        (whole.commit(), whole.message(), whole.object()),
        (Some(COMMIT_SHA), Some("Outer"), Some(OUTER_SHA))
    );
    assert_eq!(whole.created(), tag.created());
    assert!(chained.complete_tag(&whole).unwrap().is_none());
}

#[test]
fn a_tag_of_another_object_than_a_commit_is_found_with_it() {
    for kind in [ObjectKind::Blob, ObjectKind::Tree] {
        let bare = reference(kind.name(), TAG_SHA);
        let (urls, found) = asked(github().tag("v1").unwrap(), &[(200, &bare)]);
        assert_eq!(urls.len(), 1);
        let tag = found.unwrap().unwrap();
        assert_eq!((tag.name(), tag.target()), ("v1", &other(kind, TAG_SHA)));
        assert_eq!((tag.commit(), tag.object()), (None, None));
        assert_eq!(tag.target().id(), TAG_SHA);
        assert!(github().complete_tag(&tag).unwrap().is_none());
        let annotated = object("m", "2026-03-01T00:00:00Z", kind.name(), COMMIT_SHA);
        let (_, found) = asked(
            github().tag("v1").unwrap(),
            &[(200, &reference("tag", TAG_SHA)), (200, &annotated)],
        );
        let tag = found.unwrap().unwrap();
        assert_eq!(tag.target(), &other(kind, COMMIT_SHA));
        assert_eq!((tag.message(), tag.object()), (Some("m"), Some(TAG_SHA)));
        assert!(github().complete_tag(&tag).unwrap().is_none());
    }
}

#[test]
fn what_is_no_tag_of_git_s_is_malformed() {
    for answers in [
        vec![reference("note", TAG_SHA)],
        vec![reference("tag", "../x")],
        vec![
            reference("tag", TAG_SHA),
            object("m", "2026-03-01T00:00:00Z", "note", COMMIT_SHA),
        ],
        vec![
            reference("tag", TAG_SHA),
            object("m", "then", "commit", COMMIT_SHA),
        ],
    ] {
        let answers: Vec<(u16, &str)> = answers.iter().map(|one| (200, one.as_str())).collect();
        let (_, found) = asked(github().tag("v1").unwrap(), &answers);
        assert_eq!(found.unwrap_err().reason(), Kind::Malformed);
    }
}

#[test]
fn gitlab_s_tag_that_reaches_no_commit_is_not_of_the_one_it_names() {
    let read = |body: &str| listed(Forge::GitLab, body).remove(0);
    // A lightweight tag of a blob, beside the default branch's last commit.
    let bare = read(&format!(
        r#"[{{"name": "v1", "message": "", "target": "{TAG_SHA}", "commit": {{"id": "{COMMIT_SHA}", "committed_date": "2026-01-01T00:00:00Z"}}}}]"#
    ));
    assert_eq!(bare.target(), &TagTarget::Unsaid(TAG_SHA.to_owned()));
    assert_eq!(bare.target().id(), TAG_SHA);
    assert_eq!((bare.object(), bare.committed()), (None, None));
    // And where there is no such commit.
    let bare = read(&format!(
        r#"[{{"name": "v1", "target": "{TAG_SHA}", "commit": null}}]"#
    ));
    assert_eq!(bare.target(), &TagTarget::Unsaid(TAG_SHA.to_owned()));
    for tagged in [
        r#""message": "One""#,
        r#""created_at": "2026-01-02T00:00:00Z""#,
    ] {
        let annotated = read(&format!(
            r#"[{{"name": "v1", {tagged}, "target": "{TAG_SHA}", "commit": null}}]"#
        ));
        assert_eq!(annotated.target(), &other(ObjectKind::Tag, TAG_SHA));
        assert_eq!(annotated.object(), Some(TAG_SHA));
        assert!(gitlab().complete_tag(&annotated).unwrap().is_none());
        let annotated = read(&format!(
            r#"[{{"name": "v1", {tagged}, "target": "{TAG_SHA}", "commit": {{"id": "{COMMIT_SHA}"}}}}]"#
        ));
        assert_eq!(annotated.commit(), Some(COMMIT_SHA));
        assert_eq!(annotated.object(), Some(TAG_SHA));
    }
    let nothing = page(Forge::GitLab, br#"[{"name": "v1", "commit": null}]"#);
    assert_eq!(nothing.unwrap_err().reason(), Kind::Malformed);
}

#[test]
fn a_listed_tag_is_completed_by_no_more_than_is_missing() {
    let jo = format!(
        r#"[{{"name": "v2", "message": "Second", "id": "{TAG_SHA}", "commit": {{"sha": "{COMMIT_SHA}", "created": "2026-01-01T00:00:00Z"}}}},
            {{"name": "v1", "id": "{COMMIT_SHA}", "commit": {{"sha": "{COMMIT_SHA}"}}}}]"#
    );
    let read = listed(Forge::Forgejo, &jo);
    let said = object("Second", "2026-01-01T00:00:00Z", "commit", COMMIT_SHA);
    let flow = || forgejo().complete_tag(&read[0]).unwrap().unwrap();
    let (urls, found) = asked(flow(), &[(200, &said)]);
    let object_url = format!("GET https://codeberg.org/api/v1/repos/a/b/git/tags/{TAG_SHA}");
    assert_eq!(urls, [object_url]);
    let whole = found.unwrap().unwrap();
    assert_eq!(whole.commit(), Some(COMMIT_SHA));
    assert_eq!(whole.created(), read[0].created());
    assert!(forgejo().complete_tag(&whole).unwrap().is_none());
    assert!(forgejo().complete_tag(&read[1]).unwrap().is_none());
    // It reaches no commit, so the tag is all that is known of it.
    let (_, found) = asked(flow(), &[(400, "{}")]);
    assert_eq!(found.unwrap().as_ref(), Some(&read[0]));
    let (_, found) = asked(flow(), &[(404, "{}")]);
    assert_eq!(found.unwrap_err().reason(), Kind::Answered);

    let lab = format!(
        r#"[{{"name": "v1", "target": "{COMMIT_SHA}", "commit": {{"id": "{COMMIT_SHA}"}}}}]"#
    );
    let lab = listed(Forge::GitLab, &lab);
    assert!(gitlab().complete_tag(&lab[0]).unwrap().is_none());

    let hub = format!(r#"[{{"name": "v1", "commit": {{"sha": "{COMMIT_SHA}"}}}}]"#);
    let hub = listed(Forge::GitHub, &hub);
    let (urls, found) = asked(
        github().complete_tag(&hub[0]).unwrap().unwrap(),
        &[
            (200, &reference("commit", COMMIT_SHA)),
            (200, &commit("2026-02-01T00:00:00Z")),
        ],
    );
    assert_eq!(urls.len(), 2);
    let whole = found.unwrap().unwrap();
    assert!(github().complete_tag(&whole).unwrap().is_none());
    // A batch names the object, which is then all that is read.
    let batched = Tag {
        object: Some(TAG_SHA.to_owned()),
        ..hub[0].clone()
    };
    let mut flow = github().complete_tag(&batched).unwrap().unwrap();
    assert!(
        shown(&flow.start())
            .0
            .ends_with(&format!("/git/tags/{TAG_SHA}"))
    );
    let (urls, found) = asked(flow, &[(200, &said)]);
    assert_eq!(urls.len(), 1);
    assert_eq!(found.unwrap().unwrap().message(), Some("Second"));
    // One of a tag, not dated yet, is read from its first object too.
    let nested = Tag {
        target: other(ObjectKind::Tag, OUTER_SHA),
        ..batched.clone()
    };
    let mut flow = github().complete_tag(&nested).unwrap().unwrap();
    assert!(
        shown(&flow.start())
            .0
            .ends_with(&format!("/git/tags/{TAG_SHA}"))
    );
    // What names no object is not asked for.
    let unread = Tag {
        object: Some("../x".to_owned()),
        ..batched
    };
    let refused = github().complete_tag(&unread).unwrap_err();
    assert_eq!(refused.reason(), Kind::Malformed);
}

#[test]
fn an_annotated_tag_of_gitlab_s_is_its_word_until_it_is_confirmed() {
    let lab = format!(
        r#"[{{"name": "v2", "message": "Two", "target": "{TAG_SHA}", "commit": {{"id": "{COMMIT_SHA}", "committed_date": "2026-01-01T00:00:00Z"}}}},
            {{"name": "v1", "target": "{COMMIT_SHA}", "commit": {{"id": "{COMMIT_SHA}"}}}},
            {{"name": "v0", "message": "None", "target": "{TAG_SHA}", "commit": null}}]"#
    );
    let read = listed(Forge::GitLab, &lab);
    let words: Vec<bool> = read.iter().map(Tag::unconfirmed).collect();
    assert_eq!(words, [true, false, false]);
    for settled in &read[1..] {
        assert!(gitlab().confirm_tag(settled).unwrap().is_none());
    }
    let flow = || gitlab().confirm_tag(&read[0]).unwrap().unwrap();
    let commit = format!(r#"{{"id": "{OUTER_SHA}", "committed_date": "2025-01-01T00:00:00Z"}}"#);
    let (urls, found) = asked(flow(), &[(200, &commit)]);
    let url = format!("GET https://gitlab.com/api/v4/projects/g%2Fp/repository/commits/{TAG_SHA}");
    assert_eq!(urls, [url]);
    let tag = found.unwrap().unwrap();
    assert_eq!((tag.commit(), tag.unconfirmed()), (Some(OUTER_SHA), false));
    assert_eq!((tag.name(), tag.message()), ("v2", Some("Two")));
    assert_eq!(
        time(tag.committed()).as_deref(),
        Some("2025-01-01T00:00:00Z")
    );
    let none = r#"{"message": "404 Commit Not Found"}"#;
    let (_, found) = asked(flow(), &[(404, none)]);
    let tag = found.unwrap().unwrap();
    assert_eq!(tag.target(), &other(ObjectKind::Tag, TAG_SHA));
    assert_eq!((tag.committed(), tag.unconfirmed()), (None, false));
    assert_eq!((tag.object(), tag.message()), (Some(TAG_SHA), Some("Two")));
    // A project that is not shown says nothing of the tag, nor does another
    // refusal that says the same.
    for (status, body) in [
        (404, r#"{"message": "404 Project Not Found"}"#),
        (500, none),
    ] {
        let (_, found) = asked(flow(), &[(status, body)]);
        assert_eq!(found.unwrap_err().reason(), Kind::Answered);
    }
    let unread = Tag {
        object: Some("../x".to_owned()),
        ..read[0].clone()
    };
    let refused = gitlab().confirm_tag(&unread).unwrap_err();
    assert_eq!(refused.reason(), Kind::Malformed);
}

#[test]
fn a_refusal_of_a_tag_s_object_is_no_answer_but_on_forgejo() {
    let (_, found) = asked(
        github().tag("v1").unwrap(),
        &[(200, &reference("tag", TAG_SHA)), (400, "{}")],
    );
    assert_eq!(found.unwrap_err().reason(), Kind::Answered);
    let (_, found) = asked(forgejo().tag("v1").unwrap(), &[(400, "{}")]);
    assert_eq!(found.unwrap_err().reason(), Kind::Answered);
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
    assert_eq!(
        (tag.commit(), tag.message()),
        (Some(COMMIT_SHA), Some("One"))
    );
    assert_eq!((tag.object(), tag.committed()), (Some(TAG_SHA), None));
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
