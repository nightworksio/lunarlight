use lunarlight_testkit::exchange::{driven, response};

use super::*;
use crate::api::{Api, Limits};
use crate::testing::github;

fn etag(tag: &str) -> Validators {
    Validators::given(Some(tag), None)
}

fn page(tag: &str, body: &str) -> Response {
    response(200, &[("ETag", tag)], body)
}

fn unchanged() -> Response {
    response(304, &[], "")
}

type Found = Option<(Vec<String>, bool, Vec<String>, Vec<String>)>;

/// Each request asked: its URL and its `If-None-Match`.
type Sent = Vec<(String, Option<String>)>;

/// What `rechecking` finds over `answers`, the checks written by their
/// names and the validators by their tags, and each request it asked: its
/// URL and its `If-None-Match`.
fn read(
    rechecking: &mut Rechecking,
    answers: Vec<Response>,
) -> (Result<Option<Found>, Error>, Sent) {
    let ran = driven(rechecking, &mut answers.into_iter());
    let asked = ran
        .sent
        .iter()
        .map(|request| {
            let condition = request.headers.get("If-None-Match");
            (
                request.url.expose().to_string(),
                condition.map(|value| value.expose().to_string()),
            )
        })
        .collect();
    let Some(came) = ran.came else {
        panic!("the rechecking asked for more pages than were given: {asked:?}");
    };
    let tags = |validators: &[Validators]| -> Vec<String> {
        validators
            .iter()
            .map(|validators| validators.etag().unwrap_or_default().to_owned())
            .collect()
    };
    let found = came.map(|found| {
        found.map(|rechecked| match rechecked {
            Rechecked::Unchanged => None,
            Rechecked::Listed { listed, validators } => Some((
                listed
                    .items()
                    .iter()
                    .map(|check| check.name().to_owned())
                    .collect(),
                listed.whole(),
                tags(validators.runs()),
                tags(validators.statuses()),
            )),
        })
    });
    (found, asked)
}

const RUNS: &str = "https://api.github.com/repos/a/b/commits/c/check-runs?per_page=100";
const STATUS: &str = "https://api.github.com/repos/a/b/commits/c/status?per_page=100";

fn asked(url: &str, condition: Option<&str>) -> (String, Option<String>) {
    (url.to_owned(), condition.map(str::to_owned))
}

fn known() -> CheckValidators {
    CheckValidators::new(vec![etag("\"r1\"")], vec![etag("\"s1\"")])
}

const RUN: &str = r#"{"check_runs":[{"name":"build","status":"queued"}]}"#;
const NO_RUNS: &str = r#"{"check_runs":[]}"#;
const STATUSES: &str = r#"{"statuses":[{"context":"ci","state":"success"}]}"#;
const NO_STATUSES: &str = r#"{"statuses":[]}"#;

#[test]
fn checks_whose_listings_ended_with_the_pages_named_ask_for_none_past_them() {
    let github = Api::github().repository("a/b").unwrap();
    let checks = github.checks("c").unwrap();
    let mut rechecking = checks.relisted(known()).unwrap().ended();
    for _ in 0..2 {
        let (found, sent) = read(&mut rechecking, vec![unchanged(), unchanged()]);
        assert_eq!(found.unwrap(), Some(None));
        let each = [asked(RUNS, Some("\"r1\"")), asked(STATUS, Some("\"s1\""))];
        assert_eq!(sent, each);
    }
    let changed = vec![unchanged(), page("\"s2\"", STATUSES), page("\"r2\"", RUN)];
    let (found, sent) = read(&mut rechecking, changed);
    let names = vec!["build".to_owned(), "ci".to_owned()];
    let tags = |tag: &str| vec![tag.to_owned()];
    assert_eq!(
        found.unwrap(),
        Some(Some((names, true, tags("\"r2\""), tags("\"s2\""))))
    );
    assert_eq!(sent.len(), 3);
}

#[test]
fn checks_whose_pages_did_not_change_are_unchanged() {
    let github = Api::github().repository("a/b").unwrap();
    let mut rechecking = github.checks("c").unwrap().relisted(known()).unwrap();
    let answers = || {
        vec![
            unchanged(),
            page("\"r2\"", NO_RUNS),
            unchanged(),
            page("\"s2\"", NO_STATUSES),
        ]
    };
    for _ in 0..2 {
        let (found, sent) = read(&mut rechecking, answers());
        assert_eq!(found.unwrap(), Some(None));
        assert_eq!(
            sent,
            [
                asked(RUNS, Some("\"r1\"")),
                asked(&format!("{RUNS}&page=2"), None),
                asked(STATUS, Some("\"s1\"")),
                asked(&format!("{STATUS}&page=2"), None),
            ]
        );
    }
}

#[test]
fn check_runs_that_changed_read_the_statuses_whole() {
    let github = Api::github().repository("a/b").unwrap();
    let mut rechecking = github.checks("c").unwrap().relisted(known()).unwrap();
    let (found, sent) = read(
        &mut rechecking,
        vec![page("\"r2\"", RUN), page("\"s2\"", STATUSES)],
    );
    let names = vec!["build".to_owned(), "ci".to_owned()];
    let tags = |tag: &str| vec![tag.to_owned()];
    assert_eq!(
        found.unwrap(),
        Some(Some((names, true, tags("\"r2\""), tags("\"s2\""))))
    );
    assert_eq!(sent, [asked(RUNS, Some("\"r1\"")), asked(STATUS, None)]);
}

#[test]
fn statuses_that_changed_read_the_check_runs_whole() {
    let github = Api::github().repository("a/b").unwrap();
    let mut rechecking = github.checks("c").unwrap().relisted(known()).unwrap();
    let (found, sent) = read(
        &mut rechecking,
        vec![
            unchanged(),
            page("\"r9\"", NO_RUNS),
            page("\"s2\"", STATUSES),
            page("\"r2\"", RUN),
        ],
    );
    let names = vec!["build".to_owned(), "ci".to_owned()];
    let tags = |tag: &str| vec![tag.to_owned()];
    assert_eq!(
        found.unwrap(),
        Some(Some((names, true, tags("\"r2\""), tags("\"s2\""))))
    );
    assert_eq!(
        sent,
        [
            asked(RUNS, Some("\"r1\"")),
            asked(&format!("{RUNS}&page=2"), None),
            asked(STATUS, Some("\"s1\"")),
            asked(RUNS, None),
        ]
    );
}

#[test]
fn no_commit_is_found_by_its_first_listing_and_lists_nothing_after_it() {
    let github = Api::github().repository("a/b").unwrap();
    let mut rechecking = github.checks("c").unwrap().relisted(known()).unwrap();
    let (found, _) = read(&mut rechecking, vec![response(404, &[], "")]);
    assert_eq!(found.unwrap(), None);
    let (found, sent) = read(
        &mut rechecking,
        vec![
            unchanged(),
            page("\"r9\"", NO_RUNS),
            response(404, &[], ""),
            page("\"r2\"", RUN),
        ],
    );
    let names = vec!["build".to_owned()];
    assert_eq!(
        found.unwrap(),
        Some(Some((names, true, vec!["\"r2\"".to_owned()], Vec::new())))
    );
    assert_eq!(sent.len(), 4);
    let (refused, _) = read(&mut rechecking, vec![response(403, &[], "")]);
    assert_eq!(refused.unwrap_err().reason(), crate::Kind::Forbidden);
}

#[test]
fn elsewhere_the_statuses_alone_are_asked_again() {
    let gitlab = Api::gitlab().repository("a/b").unwrap();
    let statuses =
        "https://gitlab.com/api/v4/projects/a%2Fb/repository/commits/c/statuses?per_page=100";
    let mut rechecking = gitlab.checks("c").unwrap().relisted(known()).unwrap();
    let (found, sent) = read(&mut rechecking, vec![unchanged(), page("\"s2\"", "[]")]);
    assert_eq!(found.unwrap(), Some(None));
    assert_eq!(
        sent,
        [
            asked(statuses, Some("\"s1\"")),
            asked(&format!("{statuses}&page=2"), None),
        ]
    );
    let (found, _) = read(&mut rechecking, vec![response(404, &[], "")]);
    assert_eq!(found.unwrap(), None);
    let job = r#"[{"name":"test","status":"failed"}]"#;
    let mut whole = gitlab
        .pipeline_checks("c", 6)
        .unwrap()
        .relisted(CheckValidators::default())
        .unwrap();
    let (found, sent) = read(&mut whole, vec![page("\"p\"", job)]);
    assert_eq!(
        found.unwrap(),
        Some(Some((
            vec!["test".to_owned()],
            true,
            Vec::new(),
            vec!["\"p\"".to_owned()]
        )))
    );
    assert_eq!(sent[0].1, None);
}

#[test]
fn checks_stopped_by_the_limits_are_not_whole() {
    let mut rechecking = github(Limits::default().page(1).pages(1))
        .checks("c")
        .unwrap()
        .relisted(CheckValidators::default())
        .unwrap();
    let (found, _) = read(
        &mut rechecking,
        vec![page("\"r\"", RUN), page("\"s\"", STATUSES)],
    );
    let (names, whole, _, _) = found.unwrap().unwrap().unwrap();
    assert_eq!((names.len(), whole), (2, false));
    let validators = known();
    assert_eq!(
        (validators.runs().len(), validators.statuses().len()),
        (1, 1)
    );
}
