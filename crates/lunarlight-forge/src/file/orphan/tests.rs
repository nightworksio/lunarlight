use lunarlight_http::Method;
use lunarlight_testkit::exchange::{self, response};
use serde_json::{Value, json};

use super::*;
use crate::api::Api;
use crate::file::Revision;
use crate::testing::{asked, first, shown};

fn github() -> Repository {
    Api::github().repository("a/b").unwrap()
}

fn gitlab() -> Repository {
    Api::gitlab().repository("a/b").unwrap()
}

fn forgejo() -> Repository {
    Api::codeberg().repository("a/b").unwrap()
}

/// A change that makes `a` and `dir/b`.
fn two() -> Change {
    Change::new("Start").create("a", "1").create("dir/b", "2")
}

/// Every request `flow` asks for, each handed the next of `answers`, as
/// its URL and its body, and what it found.
fn bodies(
    mut flow: Orphaning,
    answers: &[(u16, &str)],
) -> (Vec<(String, Value)>, Result<Committed, Error>) {
    let mut given = answers
        .iter()
        .map(|(status, body)| response(*status, &[], *body));
    let ran = exchange::driven(&mut flow, &mut given);
    let sent = ran.sent.iter().map(shown).collect();
    (sent, ran.came.expect("the flow asks for more"))
}

#[test]
fn github_makes_a_root_commit_of_the_blobs_and_then_the_branch_at_it() {
    let flow = github().create_orphan_branch("state", &two()).unwrap();
    let answers = [
        (201, r#"{"sha":"b1"}"#),
        (201, r#"{"sha":"b2"}"#),
        (201, r#"{"sha":"t1"}"#),
        (201, r#"{"sha":"c1"}"#),
        (201, r#"{"ref":"refs/heads/state","object":{"sha":"c1"}}"#),
    ];
    let (sent, found) = bodies(flow, &answers);
    assert_eq!(found.unwrap().commit(), "c1");
    let base = "https://api.github.com/repos/a/b";
    let blob = |content: &str| json!({ "content": content, "encoding": "base64" });
    let entry = |path: &str, sha: &str| json!({ "path": path, "mode": "100644", "type": "blob", "sha": sha });
    assert_eq!(
        sent,
        [
            (format!("{base}/git/blobs"), blob("MQ==")),
            (format!("{base}/git/blobs"), blob("Mg==")),
            (
                format!("{base}/git/trees"),
                json!({ "tree": [entry("a", "b1"), entry("dir/b", "b2")] }),
            ),
            (
                format!("{base}/git/commits"),
                json!({ "message": "Start", "tree": "t1", "parents": [] }),
            ),
            (
                format!("{base}/git/refs"),
                json!({ "ref": "refs/heads/state", "sha": "c1" }),
            ),
        ]
    );
}

#[test]
fn github_makes_the_branch_of_one_file_through_its_git_data_api_too() {
    let change = Change::new("Start").create("a", "1");
    let flow = github().create_orphan_branch("feature/x", &change).unwrap();
    let answers = [
        (201, r#"{"sha":"b1"}"#),
        (201, r#"{"sha":"t1"}"#),
        (201, r#"{"sha":"c1"}"#),
        (201, "{}"),
    ];
    let (sent, found) = bodies(flow, &answers);
    assert_eq!(found.unwrap().commit(), "c1");
    let (url, body) = &sent[3];
    assert_eq!(url, "https://api.github.com/repos/a/b/git/refs");
    assert_eq!(body["ref"], "refs/heads/feature/x");
}

#[test]
fn of_two_on_github_the_one_whose_branch_is_there_is_a_conflict() {
    let flow = github().create_orphan_branch("state", &two()).unwrap();
    let answers = [
        (201, r#"{"sha":"b1"}"#),
        (201, r#"{"sha":"b2"}"#),
        (201, r#"{"sha":"t1"}"#),
        (201, r#"{"sha":"c1"}"#),
        (422, r#"{"message":"Reference already exists"}"#),
    ];
    let (_, found) = asked(flow, &answers);
    let refused = found.unwrap_err();
    assert_eq!(
        (refused.reason(), refused.status()),
        (Kind::Conflict, Some(422))
    );
}

#[test]
fn github_s_refusal_of_a_step_is_the_refusal_it_answers() {
    let empty = r#"{"message":"Git Repository is empty."}"#;
    let flow = github().create_orphan_branch("state", &two()).unwrap();
    let (sent, found) = asked(flow, &[(409, empty)]);
    assert_eq!(sent.len(), 1);
    let refused = found.unwrap_err();
    assert_eq!(
        (refused.reason(), refused.status()),
        (Kind::Answered, Some(409))
    );
    for at in 1..4 {
        let mut answers = vec![(201, r#"{"sha":"x"}"#); at];
        answers.push((500, ""));
        let flow = github().create_orphan_branch("state", &two()).unwrap();
        assert_eq!(
            asked(flow, &answers).1.unwrap_err().reason(),
            Kind::Answered
        );
        let mut answers = vec![(201, r#"{"sha":"x"}"#); at];
        answers.push((201, "[]"));
        let flow = github().create_orphan_branch("state", &two()).unwrap();
        assert_eq!(
            asked(flow, &answers).1.unwrap_err().reason(),
            Kind::Malformed
        );
    }
    let answers = [(201, r#"{"sha":"x"}"#); 4];
    let mut answers = answers.to_vec();
    answers.push((404, ""));
    let flow = github().create_orphan_branch("state", &two()).unwrap();
    assert_eq!(asked(flow, &answers).1.unwrap_err().reason(), Kind::Missing);
}

#[test]
fn gitlab_makes_the_branch_with_its_first_commit_in_an_empty_project() {
    let flow = gitlab().create_orphan_branch("state", &two()).unwrap();
    let answers = [
        (200, r#"{"id":1,"empty_repo":true}"#),
        (201, r#"{"id":"c1","short_id":"c1"}"#),
    ];
    let (sent, found) = bodies(flow, &answers);
    assert_eq!(found.unwrap().commit(), "c1");
    let base = "https://gitlab.com/api/v4/projects/a%2Fb";
    assert_eq!(sent[0], (base.to_owned(), Value::Null));
    let action = |path: &str, content: &str| json!({ "action": "create", "file_path": path, "content": content, "encoding": "base64" });
    assert_eq!(
        sent[1],
        (
            format!("{base}/repository/commits"),
            json!({
                "branch": "state",
                "commit_message": "Start",
                "actions": [action("a", "MQ=="), action("dir/b", "Mg==")],
            })
        )
    );
}

#[test]
fn forgejo_makes_the_branch_with_its_first_commit_in_an_empty_repository() {
    let base = "https://codeberg.org/api/v1/repos/a/b";
    let empty = r#"{"id":1,"empty":true}"#;
    let made = r#"{"commit":{"sha":"c1"}}"#;
    let flow = forgejo().create_orphan_branch("state", &two()).unwrap();
    let (sent, found) = bodies(flow, &[(200, empty), (201, made)]);
    assert_eq!(found.unwrap().commit(), "c1");
    assert_eq!(sent[0], (base.to_owned(), Value::Null));
    let file = |path: &str, content: &str| json!({ "operation": "create", "path": path, "content": content });
    assert_eq!(
        sent[1],
        (
            format!("{base}/contents"),
            json!({
                "branch": "state",
                "message": "Start",
                "files": [file("a", "MQ=="), file("dir/b", "Mg==")],
            })
        )
    );
    let one = Change::new("Start").create("a b", "1");
    let flow = forgejo().create_orphan_branch("state", &one).unwrap();
    let (sent, found) = bodies(flow, &[(200, empty), (201, made)]);
    assert_eq!(found.unwrap().commit(), "c1");
    assert_eq!(
        sent[1],
        (
            format!("{base}/contents/a%20b"),
            json!({ "branch": "state", "message": "Start", "content": "MQ==" })
        )
    );
    let mut flow = forgejo().create_orphan_branch("state", &one).unwrap();
    flow.start();
    let Step::Send(request) = flow.answer(response(200, &[], empty)).unwrap() else {
        panic!("the first commit is asked for");
    };
    assert_eq!(request.method, Method::Post);
}

#[test]
fn gitlab_and_forgejo_make_no_branch_with_no_history_where_a_commit_is() {
    let cases = [
        (gitlab(), r#"{"empty_repo":false}"#),
        (forgejo(), r#"{"empty":false}"#),
    ];
    for (repository, held) in cases {
        let flow = repository.create_orphan_branch("state", &two()).unwrap();
        let (sent, found) = asked(flow, &[(200, held)]);
        assert_eq!(sent.len(), 1);
        assert_eq!(found.unwrap_err().reason(), Kind::Unsupported);
        let read = |status: u16, body: &str| {
            let flow = repository.create_orphan_branch("state", &two()).unwrap();
            asked(flow, &[(status, body)]).1.unwrap_err()
        };
        assert_eq!(read(404, "").reason(), Kind::Missing);
        assert_eq!(read(200, "{}").reason(), Kind::Malformed);
        assert_eq!(read(200, "[]").reason(), Kind::Malformed);
        let failed = read(500, "");
        assert_eq!(
            (failed.reason(), failed.status()),
            (Kind::Answered, Some(500))
        );
        assert_eq!(read(403, "").reason(), Kind::Forbidden);
    }
}

#[test]
fn of_two_on_gitlab_or_forgejo_the_one_whose_file_is_there_is_a_conflict() {
    let cases = [
        (gitlab(), r#"{"empty_repo":true}"#, 400),
        (forgejo(), r#"{"empty":true}"#, 422),
    ];
    for (repository, empty, status) in cases {
        let flow = repository.create_orphan_branch("state", &two()).unwrap();
        let said = r#"{"message":"A file with this name already exists"}"#;
        let refused = asked(flow, &[(200, empty), (status, said)]).1.unwrap_err();
        assert_eq!(
            (refused.reason(), refused.status()),
            (Kind::Conflict, Some(status))
        );
        let flow = repository.create_orphan_branch("state", &two()).unwrap();
        let malformed = asked(flow, &[(200, empty), (201, "{}")]).1.unwrap_err();
        assert_eq!(malformed.reason(), Kind::Malformed);
    }
}

#[test]
fn a_change_a_branch_with_no_history_cannot_take_is_refused_before_anything_is_asked() {
    for repository in [github(), gitlab(), forgejo()] {
        let refused = |name: &str, change: &Change| {
            repository
                .create_orphan_branch(name, change)
                .unwrap_err()
                .reason()
        };
        let replaced = Change::new("m")
            .create("a", "1")
            .update("b", "2", Revision::new("r"));
        assert_eq!(refused("state", &replaced), Kind::Conflict);
        let removed = Change::new("m").delete("b", Revision::new("r"));
        assert_eq!(refused("state", &removed), Kind::Conflict);
        assert_eq!(refused("state", &Change::new("m")), Kind::Empty);
        assert_eq!(
            refused("state", &Change::new(" ").create("a", "1")),
            Kind::Empty
        );
        assert_eq!(refused("..", &two()), Kind::BadName);
        // GitHub refuses a name git gives no branch as it refuses a branch
        // that is there, so it is refused before.
        for name in ["state.lock", "a..b", "x~1", "a b", "a//b"] {
            assert_eq!(refused(name, &two()), Kind::BadName, "{name}");
        }
        assert_eq!(
            refused("state", &Change::new("m").create("/a", "1")),
            Kind::BadPath
        );
        let twice = Change::new("m").create("a", "1").create("a", "2");
        assert_eq!(refused("state", &twice), Kind::TooMany);
    }
}

#[test]
fn a_flow_started_again_asks_from_its_first_request() {
    let mut flow = github().create_orphan_branch("state", &two()).unwrap();
    flow.start();
    let _ = flow.answer(response(201, &[], r#"{"sha":"b0"}"#)).unwrap();
    let (url, body) = shown(&flow.start());
    assert_eq!(url, "https://api.github.com/repos/a/b/git/blobs");
    assert_eq!(body["content"], "MQ==");
    let _ = flow.answer(response(201, &[], r#"{"sha":"b1"}"#)).unwrap();
    let Step::Send(tree) = flow.answer(response(201, &[], r#"{"sha":"b2"}"#)).unwrap() else {
        panic!("the tree is asked for");
    };
    let (_, tree) = shown(&tree);
    let shas: Vec<&Value> = tree["tree"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| &entry["sha"])
        .collect();
    assert_eq!(shas, [&json!("b1"), &json!("b2")]);
    let mut flow = gitlab().create_orphan_branch("state", &two()).unwrap();
    let read = first(gitlab().create_orphan_branch("state", &two()).unwrap());
    let _ = flow.start();
    let _ = flow
        .answer(response(200, &[], r#"{"empty_repo":true}"#))
        .unwrap();
    assert_eq!(shown(&flow.start()), shown(&read));
}

#[test]
fn its_debug_shows_each_file_s_content_by_its_length_alone() {
    let change = Change::new("m").create("a", "the secret");
    let flow = github().create_orphan_branch("state", &change).unwrap();
    let shown = format!("{flow:?}");
    assert!(!shown.contains("the secret"), "{shown}");
    assert!(shown.contains("10 bytes"), "{shown}");
}
