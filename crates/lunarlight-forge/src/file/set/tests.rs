use std::error::Error as _;

use lunarlight_http::UnansweredKind;
use lunarlight_secret::SecretText;
use lunarlight_testkit::exchange::{driven, response};
use serde_json::{Value, json};

use super::*;
use crate::api::Api;
use crate::testing::shown;

const BASE: &str = "https://gitlab.com/api/v4/projects/a%2Fb";

fn gitlab() -> Repository {
    Api::gitlab().repository("a/b").unwrap()
}

/// GitLab's answer of a file that holds `text`, last changed by `commit`.
fn held(text: &str, commit: &str) -> (u16, String) {
    let file = json!({
        "blob_id": "b", "last_commit_id": commit, "size": text.len(),
        "encoding": "base64", "content": super::super::encoded(text.as_bytes()),
    });
    (200, file.to_string())
}

fn absent() -> (u16, String) {
    (404, String::new())
}

fn made(commit: &str) -> (u16, String) {
    (201, json!({ "id": commit }).to_string())
}

/// What a function that fails with a text is wanted of each file.
type Told = Result<Wanted, &'static str>;

/// What a flow asked for and what it came to.
struct Ran {
    /// Each request, as its URL and its body.
    sent: Vec<(String, Value)>,
    /// The commits made, or why not all were.
    found: Result<Vec<String>, WriteError<&'static str>>,
}

/// Every request `flow` asks for, each handed the next of `answers`, and
/// what it came to.
fn ran<W: FnMut(&str, Option<&[u8]>) -> Told>(
    flow: &mut Writing<W, &'static str>,
    answers: &[(u16, String)],
) -> Ran {
    let mut given = answers
        .iter()
        .map(|(status, body)| response(*status, &[], body));
    let ran = driven(flow, &mut given);
    Ran {
        sent: ran.sent.iter().map(shown).collect(),
        found: ran.came.expect("the flow asks for more"),
    }
}

/// A function that wants each file to hold `text`.
fn holding(text: &'static str) -> impl FnMut(&str, Option<&[u8]>) -> Told {
    move |_, _| Ok(Wanted::Hold(text.as_bytes().to_vec()))
}

#[test]
fn each_file_is_read_and_asked_of_in_order_and_those_that_change_are_one_commit() {
    let mut handed = Vec::new();
    let wanted = |path: &str, held: Option<&[u8]>| -> Told {
        handed.push((path.to_owned(), held.map(<[u8]>::to_vec)));
        Ok(match path {
            "same" => Wanted::Hold(b"1".to_vec()),
            "dir/changed" => Wanted::Hold(b"3".to_vec()),
            "made" => Wanted::Hold(Vec::new()),
            "removed" | "never" => Wanted::Remove,
            _ => Wanted::Leave,
        })
    };
    let paths = [
        "same",
        "dir/changed",
        "made",
        "removed",
        "never",
        "left",
        "unmade",
    ];
    let mut flow = gitlab()
        .write_files("state", &paths, "Sync", wanted)
        .unwrap();
    let answers = [
        held("1", "r1"),
        held("2", "r2"),
        absent(),
        held("4", "r4"),
        absent(),
        held("6", "r6"),
        absent(),
        made("c1"),
    ];
    let Ran { sent, found } = ran(&mut flow, &answers);
    assert_eq!(found.unwrap(), ["c1"]);
    let read = |path: &str| {
        (
            format!("{BASE}/repository/files/{path}?ref=state"),
            Value::Null,
        )
    };
    let commit = json!({
        "branch": "state", "commit_message": "Sync",
        "actions": [
            { "action": "update", "file_path": "dir/changed", "content": "Mw==",
              "encoding": "base64", "last_commit_id": "r2" },
            { "action": "create", "file_path": "made", "content": "", "encoding": "base64" },
            { "action": "delete", "file_path": "removed", "last_commit_id": "r4" },
        ],
    });
    assert_eq!(
        sent,
        [
            read("same"),
            read("dir%2Fchanged"),
            read("made"),
            read("removed"),
            read("never"),
            read("left"),
            read("unmade"),
            (format!("{BASE}/repository/commits"), commit),
        ]
    );
    drop(flow);
    let bytes = |text: &str| Some(text.as_bytes().to_vec());
    let handed: Vec<(&str, Option<Vec<u8>>)> = handed
        .iter()
        .map(|(path, held)| (path.as_str(), held.clone()))
        .collect();
    assert_eq!(
        handed,
        [
            ("same", bytes("1")),
            ("dir/changed", bytes("2")),
            ("made", None),
            ("removed", bytes("4")),
            ("never", None),
            ("left", bytes("6")),
            ("unmade", None),
        ]
    );
}

#[test]
fn where_nothing_changes_no_commit_is_made() {
    let wanted = |_: &str, held: Option<&[u8]>| -> Told {
        Ok(held.map_or(Wanted::Remove, |held| Wanted::Hold(held.to_vec())))
    };
    let mut flow = gitlab()
        .write_files("state", &["a", "b"], "Sync", wanted)
        .unwrap();
    let Ran { sent, found } = ran(&mut flow, &[held("1", "r1"), absent()]);
    assert_eq!(found.unwrap(), Vec::<String>::new());
    assert_eq!(sent.len(), 2);
}

#[test]
fn a_function_that_fails_stops_the_set_before_anything_is_written() {
    let wanted = |path: &str, _: Option<&[u8]>| -> Told {
        if path == "b" {
            Err("no template")
        } else {
            Ok(Wanted::Hold(b"new".to_vec()))
        }
    };
    let mut flow = gitlab()
        .write_files("state", &["a", "b", "c"], "Sync", wanted)
        .unwrap();
    let Ran { sent, found } = ran(&mut flow, &[absent(), absent(), absent(), made("c1")]);
    let failed = found.unwrap_err();
    assert!(
        matches!(&failed, WriteError::Wanted { path, error } if path == "b" && *error == "no template")
    );
    assert_eq!((failed.kind(), failed.path()), ("wanted", Some("b")));
    assert_eq!(failed.commits(), [] as [String; 0]);
    assert_eq!(
        failed.to_string(),
        "what `b` should hold was not told: no template"
    );
    let said = Says::said(&failed).json();
    assert!(said.contains("forge.write.untold"), "{said}");
    assert!(!said.contains("no template"), "{said}");
    // The file after it was not read, and nothing was committed.
    assert_eq!(sent.len(), 2);
}

/// The paths `0` to `count`, each a file that is not there.
fn fresh(count: usize) -> (Vec<String>, Vec<(u16, String)>) {
    let paths = (0..count).map(|at| format!("f{at}")).collect();
    (paths, vec![absent(); count])
}

#[test]
fn as_many_files_as_a_commit_takes_are_one_commit_with_the_message_alone() {
    let (paths, mut answers) = fresh(MOST_CHANGED);
    let paths: Vec<&str> = paths.iter().map(String::as_str).collect();
    answers.push(made("c1"));
    let mut flow = gitlab()
        .write_files("state", &paths, "Sync", holding("x"))
        .unwrap();
    let Ran { sent, found } = ran(&mut flow, &answers);
    assert_eq!(found.unwrap(), ["c1"]);
    assert_eq!(sent.len(), MOST_CHANGED + 1);
    let commit = &sent[MOST_CHANGED].1;
    assert_eq!(commit["commit_message"], "Sync");
    assert_eq!(commit["actions"].as_array().unwrap().len(), MOST_CHANGED);
}

#[test]
fn one_file_more_is_a_second_commit_and_each_says_which_it_is() {
    let (paths, mut answers) = fresh(MOST_CHANGED + 1);
    let paths: Vec<&str> = paths.iter().map(String::as_str).collect();
    answers.extend([made("c1"), made("c2")]);
    let mut flow = gitlab()
        .write_files("state", &paths, "Sync", holding("x"))
        .unwrap();
    let Ran { sent, found } = ran(&mut flow, &answers);
    assert_eq!(found.unwrap(), ["c1", "c2"]);
    let (first, second) = (&sent[MOST_CHANGED + 1].1, &sent[MOST_CHANGED + 2].1);
    assert_eq!(first["commit_message"], "Sync (1/2)");
    assert_eq!(second["commit_message"], "Sync (2/2)");
    let actions = |commit: &Value| commit["actions"].as_array().unwrap().clone();
    assert_eq!(actions(first).len(), MOST_CHANGED);
    assert_eq!(actions(first)[0]["file_path"], "f0");
    assert_eq!(
        actions(second),
        [json!({
            "action": "create", "file_path": "f100", "content": "eA==", "encoding": "base64",
        })]
    );
    // Started again, it reads and writes all of it again.
    let Ran { sent: again, found } = ran(&mut flow, &answers);
    assert_eq!(found.unwrap(), ["c1", "c2"]);
    assert_eq!(again, sent);
}

#[test]
fn a_commit_refused_names_the_commits_made_before_it() {
    let (paths, mut answers) = fresh(MOST_CHANGED + 1);
    let paths: Vec<&str> = paths.iter().map(String::as_str).collect();
    answers.extend([
        made("c1"),
        (
            400,
            r#"{"message":"A file with this name already exists"}"#.to_owned(),
        ),
    ]);
    let mut flow = gitlab()
        .write_files("state", &paths, "Sync", holding("x"))
        .unwrap();
    let found = ran(&mut flow, &answers).found;
    let refused = found.unwrap_err();
    assert_eq!(refused.kind(), "conflict");
    assert_eq!(refused.commits(), ["c1"]);
    // The second commit wrote one file alone, so the conflict is of it.
    assert_eq!(refused.path(), Some("f100"));
    assert!(
        refused.to_string().ends_with(", after 1 commits were made")
            && Says::said(&refused).id() == "forge.write.refused",
        "{refused}"
    );
    assert!(
        matches!(refused, WriteError::Refused { error, .. } if error.reason() == Kind::Conflict)
    );
}

#[test]
fn a_conflict_of_a_commit_of_several_files_names_none_the_forge_did_not() {
    let mut flow = gitlab()
        .write_files("state", &["a", "b"], "Sync", holding("x"))
        .unwrap();
    let conflict = (
        400,
        r#"{"message":"changed since you started editing it"}"#.to_owned(),
    );
    let found = ran(&mut flow, &[absent(), held("1", "r1"), conflict.clone()]).found;
    let refused = found.unwrap_err();
    assert_eq!((refused.kind(), refused.path()), ("conflict", None));
    assert_eq!(refused.commits(), [] as [String; 0]);
    // What is no conflict names no file, though one alone was written.
    let mut flow = gitlab()
        .write_files("state", &["a"], "Sync", holding("x"))
        .unwrap();
    let forbidden = (403, r#"{"message":"403 Forbidden"}"#.to_owned());
    let found = ran(&mut flow, &[absent(), forbidden]).found;
    assert_eq!(found.unwrap_err().path(), None);
    let mut flow = gitlab()
        .write_files("state", &["a"], "Sync", holding("x"))
        .unwrap();
    let found = ran(&mut flow, &[absent(), conflict]).found;
    assert_eq!(found.unwrap_err().path(), Some("a"));
}

#[test]
fn a_read_refused_stops_the_set() {
    let mut flow = gitlab()
        .write_files("state", &["a", "b"], "Sync", holding("x"))
        .unwrap();
    let Ran { sent, found } = ran(&mut flow, &[absent(), (500, String::new())]);
    let refused = found.unwrap_err();
    assert!(matches!(&refused, WriteError::Refused { commits, .. } if commits.is_empty()));
    assert_ne!(refused.kind(), "wanted");
    assert_eq!(sent.len(), 2);
}

#[test]
fn where_nothing_answers_the_commits_made_before_are_named() {
    let (paths, _) = fresh(MOST_CHANGED + 1);
    let paths: Vec<&str> = paths.iter().map(String::as_str).collect();
    let mut flow = gitlab()
        .write_files("state", &paths, "Sync", holding("x"))
        .unwrap();
    flow.start();
    for _ in 0..=MOST_CHANGED {
        let (status, body) = absent();
        assert!(matches!(
            flow.answer(response(status, &[], body)),
            Ok(Step::Send(_))
        ));
    }
    let broken = || HttpError::new(UnansweredKind::Broken, &SecretText::plain(BASE), "hung up");
    assert_eq!(flow.unanswered(broken()).commits(), [] as [String; 0]);
    let (status, body) = made("c1");
    assert!(matches!(
        flow.answer(response(status, &[], body)),
        Ok(Step::Send(_))
    ));
    let unanswered = flow.unanswered(broken());
    assert_eq!(unanswered.commits(), ["c1"]);
    assert_eq!(unanswered.kind(), Error::unanswered(broken()).kind());
    let plain: WriteError<&str> = broken().into();
    assert_eq!(plain.commits(), [] as [String; 0]);
    assert_eq!(plain.kind(), unanswered.kind());
}

#[test]
fn an_error_names_what_it_came_from() {
    let wanted = WriteError::Wanted {
        path: "a".to_owned(),
        error: std::fmt::Error,
    };
    assert_eq!(
        wanted.source().map(ToString::to_string),
        Some(std::fmt::Error.to_string())
    );
    let refused: WriteError<std::fmt::Error> = WriteError::Refused {
        error: Box::new(Error::new(Kind::Conflict)),
        commits: Vec::new(),
    };
    let named = Error::new(Kind::Conflict).to_string();
    assert_eq!(refused.source().map(ToString::to_string), Some(named));
    assert_eq!(
        refused.to_string(),
        format!("{}, after 0 commits were made", Error::new(Kind::Conflict))
    );
}

#[test]
fn a_set_no_forge_is_asked_for_is_refused_before_anything_is_read() {
    let refused = |branch: &str, paths: &[&str], message: &str| {
        let flow = gitlab().write_files(branch, paths, message, holding("x"));
        flow.map(|_| ()).unwrap_err().reason()
    };
    assert_eq!(refused("state", &[], "Sync"), Kind::Empty);
    assert_eq!(refused("state", &["a"], " \n"), Kind::Empty);
    assert_eq!(refused("state", &["a", "b", "a"], "Sync"), Kind::TooMany);
    assert_eq!(refused("state", &["a", "../b"], "Sync"), Kind::BadPath);
    assert_eq!(refused("", &["a"], "Sync"), Kind::BadName);
    // A branch no commit is written on is refused before a file is read,
    // and any other name that holds a dot is taken.
    assert_eq!(refused(".", &["a"], "Sync"), Kind::BadName);
    assert_eq!(refused("..", &["a"], "Sync"), Kind::BadName);
    assert_eq!(refused("..", &[], "Sync"), Kind::BadName);
    for name in ["...", ".a", "a.", "a..b"] {
        let flow = gitlab().write_files(name, &["a"], "Sync", holding("x"));
        let first = shown(&flow.unwrap().start()).0;
        assert_eq!(first, format!("{BASE}/repository/files/a?ref={name}"));
    }
    let (paths, _) = fresh(MOST_WRITTEN + 1);
    let paths: Vec<&str> = paths.iter().map(String::as_str).collect();
    assert_eq!(refused("state", &paths, "Sync"), Kind::TooMany);
    let most = gitlab().write_files("state", &paths[..MOST_WRITTEN], "Sync", holding("x"));
    assert_eq!(most.unwrap().paths().count(), MOST_WRITTEN);
}

#[test]
fn a_file_changes_only_where_what_is_wanted_is_not_what_it_holds() {
    let file = |text: &str| {
        Some(File {
            path: "a".to_owned(),
            sha: "b".to_owned(),
            revision: Revision::new("r1"),
            content: text.as_bytes().to_vec(),
            etag: None,
        })
    };
    let hold = |text: &str| Wanted::Hold(text.as_bytes().to_vec());
    let came = |was, wanted| {
        changed("a", was, wanted).map(|kept| {
            let path = kept.path().to_owned();
            match kept {
                Kept::Made(_, to) => (path, Some(to), None),
                Kept::Replaced(_, to, at) => (path, Some(to), Some(at)),
                Kept::Removed(_, at) => (path, None, Some(at)),
            }
        })
    };
    let at = Some(Revision::new("r1"));
    assert_eq!(came(file("1"), Wanted::Leave), None);
    assert_eq!(came(None, Wanted::Leave), None);
    assert_eq!(came(None, Wanted::Remove), None);
    assert_eq!(came(file("1"), hold("1")), None);
    assert_eq!(came(file(""), hold("")), None);
    assert_eq!(
        came(None, hold("")),
        Some(("a".to_owned(), Some(Vec::new()), None))
    );
    assert_eq!(
        came(file("1"), hold("2")),
        Some(("a".to_owned(), Some(b"2".to_vec()), at.clone()))
    );
    assert_eq!(
        came(file("1"), hold("")),
        Some(("a".to_owned(), Some(Vec::new()), at.clone()))
    );
    assert_eq!(
        came(file("1"), Wanted::Remove),
        Some(("a".to_owned(), None, at))
    );
}

#[test]
fn a_commit_says_which_it_is_only_where_there_are_several() {
    assert_eq!(message_of("Sync", 0, 0), "Sync");
    assert_eq!(message_of("Sync", 0, 1), "Sync");
    assert_eq!(message_of("Sync", 0, 2), "Sync (1/2)");
    assert_eq!(message_of("Sync", 2, 3), "Sync (3/3)");
}

#[test]
fn what_a_file_comes_to_hold_is_never_shown() {
    assert_eq!(
        format!("{:?}", Wanted::Hold(b"hunter2".to_vec())),
        "Hold(7 bytes)"
    );
    assert_eq!(format!("{:?}", Wanted::Leave), "Leave");
    assert_eq!(format!("{:?}", Wanted::Remove), "Remove");
    let mut flow = gitlab()
        .write_files("state", &["a"], "Sync", holding("hunter2"))
        .unwrap();
    flow.start();
    let (status, body) = absent();
    assert!(flow.answer(response(status, &[], body)).is_ok());
    let shown = format!("{flow:?}");
    assert!(
        shown.contains("branch: \"state\"") && shown.contains("\"a\""),
        "{shown}"
    );
    assert!(
        !shown.contains("hunter2") && !shown.contains("aHVudGVy"),
        "{shown}"
    );
}
