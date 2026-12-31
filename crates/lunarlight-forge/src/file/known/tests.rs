use lunarlight_secret::withheld::Quoted;
use lunarlight_testkit::exchange::{self, response};
use serde_json::json;

use super::*;
use crate::api::Api;
use crate::testing::shown;

const H1: &str = "1111111111111111111111111111111111111111";
const C2: &str = "2222222222222222222222222222222222222222";
const C3: &str = "3333333333333333333333333333333333333333";

fn github() -> Repository {
    Api::github().repository("acme/app").unwrap()
}

/// Every request `flow` asks for, each handed the next of `answers`, and
/// what it found.
fn driven<F>(mut flow: F, answers: &[(u16, Value)]) -> (Vec<Request>, Result<Committed, Error>)
where
    F: Flow<Output = Committed, Error = Error>,
{
    let mut given = answers
        .iter()
        .map(|(status, body)| response(*status, &[], body.to_string()));
    let ran = exchange::driven(&mut flow, &mut given);
    (ran.sent, ran.came.expect("the flow asks for more"))
}

#[test]
fn files_name_themselves_and_show_none_of_what_they_hold() {
    let files = Files::new("m").hold("a", "s3cret").remove("b");
    assert_eq!((files.message(), files.len()), ("m", 2));
    assert!(!files.is_empty());
    assert!(Files::new("m").is_empty());
    let shown = format!("{files:?}");
    assert!(shown.contains("Some(6)") && !shown.contains("s3cret"));
}

#[test]
fn files_are_written_at_a_head_in_one_mutation() {
    let mut files = Files::new("Sync\n\nWhy").hold("a", "1").remove("b");
    for index in 0..200 {
        files = files.hold(&format!("many/{index}"), "");
    }
    let made = json!({ "data": { "createCommitOnBranch": { "commit": { "oid": C2 } } } });
    let flow = github().commit_at("main", &files, H1).unwrap();
    let (sent, found) = driven(flow, &[(200, made)]);
    assert_eq!(found.unwrap().commit(), C2);
    let [write] = sent.as_slice() else {
        panic!("one request: {sent:?}");
    };
    assert!(write.sealed && !write.repeatable);
    let (url, body) = shown(write);
    assert_eq!(url, "https://api.github.com/graphql");
    let input = &body["variables"]["input"];
    assert_eq!(input["expectedHeadOid"], H1);
    assert_eq!(input["branch"]["branchName"], "main");
    assert_eq!(
        input["message"],
        json!({ "headline": "Sync", "body": "Why" })
    );
    let changes = &input["fileChanges"];
    assert_eq!(changes["deletions"], json!([{ "path": "b" }]));
    assert_eq!(changes["additions"].as_array().unwrap().len(), 201);
    assert_eq!(
        changes["additions"][0],
        json!({ "path": "a", "contents": "MQ==" })
    );
}

#[test]
fn a_commit_at_a_head_the_branch_left_is_a_conflict() {
    let refused = |kind: &str| {
        let answer = json!({
            "data": { "createCommitOnBranch": null },
            "errors": [{ "type": kind, "message": "no" }],
        });
        let files = Files::new("m").hold("a", "1");
        let flow = github().commit_at("main", &files, H1).unwrap();
        driven(flow, &[(200, answer)]).1.unwrap_err().reason()
    };
    assert_eq!(refused("STALE_DATA"), Kind::Conflict);
    assert_eq!(refused("NOT_FOUND"), Kind::Missing);
    assert_eq!(refused("FORBIDDEN"), Kind::Declined);
}

/// The answer to the read of the repository and of its branch at `oid`.
fn at(oid: &str) -> Value {
    json!({ "data": { "repository": { "id": "R_1", "ref": { "target": { "oid": oid } } } } })
}

fn sha(sha: &str) -> (u16, Value) {
    (201, json!({ "sha": sha }))
}

/// What a tree replaced comes to where the move is answered `moved` and the
/// read after it, where there is one, `read`, each a status and a body.
fn moved(moved: (u16, Value), read: Option<(u16, Value)>) -> (usize, Result<Committed, Error>) {
    let files = Files::new("m").hold("a", "1");
    let flow = github().replace_tree("main", &files, H1).unwrap();
    // The branch may be read at another commit than the one it is at.
    let mut answers = vec![(200, at(C3)), sha("t1"), sha(C2), moved];
    answers.extend(read);
    let (sent, found) = driven(flow, &answers);
    (sent.len(), found)
}

fn refusal() -> Value {
    json!({ "data": { "updateRefs": null }, "errors": [{ "message": "no such move" }] })
}

#[test]
fn a_tree_is_replaced_by_the_files_alone() {
    let files = Files::new("Sync\n\nWhy")
        .hold("a", "one\n")
        .hold("b", [0xff, 0x00])
        .remove("gone")
        .hold("c", "\u{feff}é")
        .hold("d", "a\0b");
    let flow = github().replace_tree("feature/x", &files, H1).unwrap();
    let done = json!({ "data": { "updateRefs": { "clientMutationId": null } } });
    let answers = [
        (200, at(H1)),
        sha("b1"),
        sha("d1"),
        sha("t1"),
        sha(C2),
        (200, done),
    ];
    let (sent, found) = driven(flow, &answers);
    assert_eq!(found.unwrap().commit(), C2);
    let bodies: Vec<(String, Value)> = sent.iter().map(shown).collect();
    let urls: Vec<&str> = bodies.iter().map(|(url, _)| url.as_str()).collect();
    assert_eq!(
        urls,
        [
            "https://api.github.com/graphql",
            "https://api.github.com/repos/acme/app/git/blobs",
            "https://api.github.com/repos/acme/app/git/blobs",
            "https://api.github.com/repos/acme/app/git/trees",
            "https://api.github.com/repos/acme/app/git/commits",
            "https://api.github.com/graphql",
        ]
    );
    let sealed: Vec<bool> = sent.iter().map(|request| request.sealed).collect();
    assert_eq!(sealed, [false, true, true, true, false, false]);
    let repeatable: Vec<bool> = sent.iter().map(|request| request.repeatable).collect();
    assert_eq!(repeatable, [true, false, false, false, false, false]);
    assert_eq!(bodies[0].1["query"], moving::READ);
    assert_eq!(
        bodies[0].1["variables"],
        json!({ "owner": "acme", "name": "app", "ref": "refs/heads/feature/x" })
    );
    assert_eq!(
        bodies[1].1,
        json!({ "content": "/wA=", "encoding": "base64" })
    );
    assert_eq!(
        bodies[3].1,
        json!({ "tree": [
            { "path": "a", "mode": "100644", "type": "blob", "content": "one\n" },
            { "path": "b", "mode": "100644", "type": "blob", "sha": "b1" },
            { "path": "c", "mode": "100644", "type": "blob", "content": "\u{feff}é" },
            { "path": "d", "mode": "100644", "type": "blob", "sha": "d1" },
        ] })
    );
    assert_eq!(
        bodies[4].1,
        json!({ "message": "Sync\n\nWhy", "tree": "t1", "parents": [H1] })
    );
    assert_eq!(bodies[5].1["query"], moving::MOVE);
    assert_eq!(
        bodies[5].1["variables"],
        json!({ "input": { "repositoryId": "R_1", "refUpdates": [{
            "name": "refs/heads/feature/x", "beforeOid": H1, "afterOid": C2, "force": false,
        }] } })
    );
}

#[test]
fn a_move_refused_is_told_by_where_the_branch_is() {
    let kind = |read: Value| {
        let (asked, found) = moved((200, refusal()), Some((200, read)));
        assert_eq!(asked, 5);
        found.map_err(|error| (error.reason(), error.said().map(Quoted::to_string)))
    };
    assert_eq!(kind(at(C3)), Err((Kind::Conflict, None)));
    let said = Some("no such move".to_owned());
    assert_eq!(kind(at(H1)), Err((Kind::Declined, said.clone())));
    // A client that sent the move twice finds the branch at the commit.
    assert_eq!(kind(at(C2)).unwrap().commit(), C2);
    let gone = json!({ "data": { "repository": { "id": "R_1", "ref": null } } });
    assert_eq!(kind(gone), Err((Kind::Missing, None)));
    // A read that says nothing of the branch leaves what GitHub said.
    let unseen = json!({ "data": { "repository": null }, "errors": [{ "type": "FORBIDDEN" }] });
    assert_eq!(kind(unseen), Err((Kind::Declined, said.clone())));
    let failed = json!({ "errors": [{ "type": "RATE_LIMITED" }] });
    assert_eq!(kind(failed), Err((Kind::Declined, said)));
}

#[test]
fn a_move_not_said_to_be_made_is_told_by_where_the_branch_is() {
    // An answer that is no refusal may come after the branch moved: each is
    // followed by the read, and stands only where that finds the head.
    for (status, body, kind) in [
        (502, json!({ "message": "Bad Gateway" }), Kind::Answered),
        (403, json!({ "message": "no" }), Kind::Forbidden),
        (
            200,
            json!({ "errors": [{ "type": "RATE_LIMITED" }] }),
            Kind::RateLimited,
        ),
        (
            200,
            json!({ "data": { "updateRefs": null } }),
            Kind::Malformed,
        ),
        (
            200,
            json!({ "data": { "updateRefs": [] } }),
            Kind::Malformed,
        ),
        (200, json!({ "data": null }), Kind::Malformed),
        (
            200,
            json!({ "errors": [{ "message": "no" }] }),
            Kind::Declined,
        ),
    ] {
        let found = |read: (u16, Value)| {
            let (asked, found) = moved((status, body.clone()), Some(read));
            assert_eq!(asked, 5, "{body}");
            found.map_err(|error| error.reason())
        };
        assert_eq!(found((200, at(C2))).unwrap().commit(), C2, "{body}");
        assert_eq!(found((200, at(C3))), Err(Kind::Conflict), "{body}");
        assert_eq!(found((200, at(H1))), Err(kind), "{body}");
        // Neither is known, so the first answer stands and not the read's.
        let down = json!({ "message": "down" });
        assert_eq!(found((401, down)), Err(kind), "{body}");
    }
}

#[test]
fn a_move_said_to_be_made_is_not_read_for() {
    let done = json!({ "data": { "updateRefs": { "clientMutationId": null } } });
    let (asked, found) = moved((200, done), None);
    assert_eq!((asked, found.unwrap().commit()), (4, C2));
}

#[test]
fn a_tree_is_not_replaced_in_a_repository_not_there() {
    let files = Files::new("m").hold("a", "1");
    let gone = json!({ "data": { "repository": null }, "errors": [
        { "type": "NOT_FOUND", "path": ["repository"] },
    ] });
    let flow = github().replace_tree("main", &files, H1).unwrap();
    let (sent, found) = driven(flow, &[(200, gone)]);
    assert_eq!(
        (sent.len(), found.unwrap_err().reason()),
        (1, Kind::Missing)
    );
    let flow = github().replace_tree("main", &files, H1).unwrap();
    let (_, found) = driven(flow, &[(200, at(H1)), (422, json!({ "message": "no" }))]);
    assert_eq!(found.unwrap_err().reason(), Kind::Answered);
}

#[test]
fn a_flow_started_again_begins_again() {
    let files = Files::new("m").hold("a", [0xff]);
    let mut flow = github().replace_tree("main", &files, H1).unwrap();
    let read = flow.start();
    for body in [at(H1), json!({ "sha": "b1" })] {
        assert!(matches!(
            flow.answer(response(200, &[], body.to_string())),
            Ok(Step::Send(_))
        ));
    }
    assert_eq!(shown(&flow.start()), shown(&read));
    let Ok(Step::Send(blob)) = flow.answer(response(200, &[], at(H1).to_string())) else {
        panic!("the repository read leads to the blob");
    };
    assert!(shown(&blob).0.ends_with("/git/blobs"));
}

#[test]
fn files_are_refused_before_anything_is_asked() {
    let files = || Files::new("m").hold("a", "1");
    let kinds = |repository: &Repository, branch: &str, files: &Files, head: &str| {
        let at = repository.commit_at(branch, files, head).err();
        let tree = repository.replace_tree(branch, files, head).err();
        [at, tree].map(|refused| refused.map(|error| error.reason()))
    };
    let both = |kind: Kind| [Some(kind), Some(kind)];
    let on = github();
    assert_eq!(kinds(&on, "main", &files(), H1), [None, None]);
    assert_eq!(kinds(&on, "", &files(), H1), both(Kind::BadName));
    for head in ["", "main", "1111111", &H1.to_uppercase().replace('1', "A")] {
        assert_eq!(kinds(&on, "main", &files(), head), both(Kind::BadName));
    }
    assert_eq!(kinds(&on, "main", &Files::new("m"), H1), both(Kind::Empty));
    let blank = Files::new(" ").hold("a", "1");
    assert_eq!(kinds(&on, "main", &blank, H1), both(Kind::Empty));
    let twice = files().remove("a");
    assert_eq!(kinds(&on, "main", &twice, H1), both(Kind::TooMany));
    let out = files().hold("../b", "1");
    assert_eq!(kinds(&on, "main", &out, H1), both(Kind::BadPath));
    // A tree of no file is none GitHub makes, though a commit may remove one.
    let gone = Files::new("m").remove("a");
    assert_eq!(kinds(&on, "main", &gone, H1), [None, Some(Kind::Empty)]);
    for api in [Api::gitlab(), Api::codeberg()] {
        let other = api.repository("acme/app").unwrap();
        assert_eq!(kinds(&other, "main", &files(), H1), both(Kind::Unsupported));
    }
}

#[test]
fn a_tree_of_more_files_than_one_request_names_is_made_on_the_one_before() {
    let mut files = Files::new("m");
    for index in 0..=MOST_TREE_ENTRIES {
        files = files.hold(&format!("many/{index}"), "");
    }
    let flow = github().replace_tree("main", &files, H1).unwrap();
    let done = json!({ "data": { "updateRefs": { "clientMutationId": null } } });
    let answers = [(200, at(H1)), sha("t1"), sha("t2"), sha(C2), (200, done)];
    let (sent, found) = driven(flow, &answers);
    assert_eq!(found.unwrap().commit(), C2);
    let bodies: Vec<(String, Value)> = sent.iter().map(shown).collect();
    let (_, first) = &bodies[1];
    assert_eq!(first["tree"].as_array().unwrap().len(), MOST_TREE_ENTRIES);
    assert!(first.get("base_tree").is_none());
    let (url, second) = &bodies[2];
    assert!(url.ends_with("/git/trees"));
    assert_eq!(second["base_tree"], "t1");
    assert_eq!(
        second["tree"],
        json!([{ "path": "many/1000", "mode": "100644", "type": "blob", "content": "" }])
    );
    assert_eq!(bodies[3].1["tree"], "t2");
}
