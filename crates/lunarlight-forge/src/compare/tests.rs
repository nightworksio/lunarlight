use super::*;
use crate::api::Api;
use crate::error::Kind;
use crate::testing::{answered, asked, first, shown};

fn github() -> Repository {
    Api::github().repository("a/b").unwrap()
}

fn gitlab() -> Repository {
    Api::gitlab().project(7).unwrap()
}

fn forgejo() -> Repository {
    Api::codeberg().repository("a/b").unwrap()
}

#[test]
fn two_references_are_compared_where_each_forge_compares_them() {
    let url = |flow| shown(&first(flow)).0;
    assert_eq!(
        url(github().compare("main", "feature/a").unwrap()),
        "https://api.github.com/repos/a/b/compare/main...feature%2Fa?per_page=1"
    );
    assert_eq!(
        url(gitlab().compare("main", "feature/a").unwrap()),
        "https://gitlab.com/api/v4/projects/7/repository/compare?from=main&to=feature%2Fa"
    );
    assert_eq!(
        url(forgejo().compare("main", "c1").unwrap()),
        "https://codeberg.org/api/v1/repos/a/b/compare/main...c1?files=false&verification=false"
    );
    for refused in [
        github().compare("", "a"),
        github().compare("a", ".."),
        gitlab().compare("a", ""),
    ] {
        assert_eq!(refused.unwrap_err().reason(), Kind::BadName);
    }
}

#[test]
fn a_comparison_counts_the_commits_each_holds_past_the_other() {
    let hub = |ahead: u64, behind: u64| {
        let body = format!(
            r#"{{"status":"x","ahead_by":{ahead},"behind_by":{behind},"total_commits":{ahead}}}"#
        );
        answered(github().compare("a", "b").unwrap(), 200, &body)
            .unwrap()
            .unwrap()
    };
    assert_eq!(hub(2, 0).status(), Some(CompareStatus::Ahead));
    assert_eq!(hub(0, 3).status(), Some(CompareStatus::Behind));
    assert_eq!(hub(1, 1).status(), Some(CompareStatus::Diverged));
    assert_eq!(hub(0, 0).status(), Some(CompareStatus::Identical));
    assert_eq!((hub(2, 5).ahead(), hub(2, 5).behind()), (2, Some(5)));
    let lab = answered(
        gitlab().compare("a", "b").unwrap(),
        200,
        r#"{"commit":null,"commits":[{"id":"1"},{"id":"2"}],"diffs":[]}"#,
    )
    .unwrap()
    .unwrap();
    assert_eq!((lab.ahead(), lab.behind(), lab.status()), (2, None, None));
    let jo = answered(
        forgejo().compare("a", "b").unwrap(),
        200,
        r#"{"total_commits":4,"commits":[]}"#,
    )
    .unwrap()
    .unwrap();
    assert_eq!((jo.ahead(), jo.behind()), (4, None));
    assert_eq!(
        answered(github().compare("a", "b").unwrap(), 404, "").unwrap(),
        None
    );
    let unread = answered(
        github().compare("a", "b").unwrap(),
        200,
        r#"{"ahead_by":-1,"behind_by":0}"#,
    );
    assert_eq!(unread.unwrap_err().reason(), Kind::Malformed);
    let names: Vec<_> = CompareStatus::ALL
        .iter()
        .map(|status| status.name())
        .collect();
    assert_eq!(names, ["ahead", "behind", "diverged", "identical"]);
}

#[test]
fn a_pull_request_s_files_are_read_into_one_status() {
    let hub = r#"[{"filename":"a","status":"added"},
        {"filename":"b","status":"renamed","previous_filename":"old"},
        {"filename":"c","status":"changed","previous_filename":""},
        {"filename":"d","status":"removed"},{"filename":"e","status":"bent"}]"#;
    let (urls, found) = asked(github().changed_files(3).unwrap(), &[(200, hub)]);
    assert_eq!(
        urls,
        ["GET https://api.github.com/repos/a/b/pulls/3/files?per_page=100"]
    );
    let files: Vec<_> = found
        .unwrap()
        .unwrap()
        .into_items()
        .into_iter()
        .map(|file| {
            (
                file.path().to_owned(),
                file.previous().map(str::to_owned),
                file.status(),
                file.said().to_owned(),
            )
        })
        .collect();
    let owned = |path: &str, previous: Option<&str>, status, said: &str| {
        (
            path.to_owned(),
            previous.map(str::to_owned),
            status,
            said.to_owned(),
        )
    };
    assert_eq!(
        files,
        [
            owned("a", None, FileStatus::Added, "added"),
            owned("b", Some("old"), FileStatus::Renamed, "renamed"),
            owned("c", None, FileStatus::Changed, "changed"),
            owned("d", None, FileStatus::Removed, "removed"),
            owned("e", None, FileStatus::Other, "bent"),
        ]
    );
    let jo = r#"[{"filename":"a","status":"changed"},{"filename":"b","status":"deleted"}]"#;
    let (urls, found) = asked(
        forgejo().changed_files(3).unwrap(),
        &[(200, jo), (200, "[]")],
    );
    assert_eq!(
        urls[0],
        "GET https://codeberg.org/api/v1/repos/a/b/pulls/3/files?limit=50"
    );
    let statuses: Vec<_> = found
        .unwrap()
        .unwrap()
        .items()
        .iter()
        .map(ChangedFile::status)
        .collect();
    assert_eq!(statuses, [FileStatus::Modified, FileStatus::Removed]);
}

#[test]
fn as_many_files_as_github_lists_are_never_all_it_changes() {
    let within = crate::Limits::default().pages(40).items(4_000);
    let whole = |api: Api, last: usize| {
        let mut flow = api
            .limits(within)
            .repository("a/b")
            .unwrap()
            .changed_files(3)
            .unwrap();
        let ran = lunarlight_testkit::exchange::driven(
            &mut flow,
            &mut (0..30).map(|page| {
                let held = if page == 29 { last } else { 100 };
                let file = r#"{"filename":"a","status":"added"}"#;
                let body = format!("[{}]", vec![file; held].join(","));
                let link = if page == 29 {
                    "<x>; rel=\"prev\""
                } else {
                    "<https://api.github.com/x?page=2>; rel=\"next\""
                };
                lunarlight_testkit::exchange::response(200, &[("Link", link)], body)
            }),
        );
        let found = ran.came.unwrap().unwrap().unwrap();
        (found.items().len(), found.whole())
    };
    assert_eq!(MOST_GITHUB_FILES, 3_000);
    assert_eq!(whole(Api::github(), 100), (3_000, false));
    assert_eq!(whole(Api::github(), 99), (2_999, true));
}

#[test]
fn a_merge_request_s_diffs_are_read_by_their_flags() {
    let lab = r#"[{"old_path":"a","new_path":"a","new_file":true},
        {"old_path":"x","new_path":"y","renamed_file":true},
        {"old_path":"z","new_path":"z","deleted_file":true},
        {"old_path":"m","new_path":"m"}]"#;
    let (urls, found) = asked(gitlab().changed_files(3).unwrap(), &[(200, lab)]);
    assert_eq!(
        urls,
        ["GET https://gitlab.com/api/v4/projects/7/merge_requests/3/diffs?per_page=100"]
    );
    let files: Vec<_> = found
        .unwrap()
        .unwrap()
        .items()
        .iter()
        .map(|file| {
            (
                file.path().to_owned(),
                file.previous().map(str::to_owned),
                file.said().to_owned(),
            )
        })
        .collect();
    assert_eq!(
        files,
        [
            ("a".to_owned(), None, "added".to_owned()),
            ("y".to_owned(), Some("x".to_owned()), "renamed".to_owned()),
            ("z".to_owned(), None, "removed".to_owned()),
            ("m".to_owned(), None, "modified".to_owned()),
        ]
    );
}

#[test]
fn a_pull_request_past_the_most_number_is_not_asked_and_each_file_status_is_named() {
    let past = github().changed_files(crate::MOST_NUMBER + 1).unwrap_err();
    assert_eq!(past.reason(), Kind::BadName);
    let names: Vec<_> = FileStatus::ALL.iter().map(|status| status.name()).collect();
    assert_eq!(
        names,
        [
            "added",
            "removed",
            "modified",
            "renamed",
            "copied",
            "changed",
            "unchanged",
            "other"
        ]
    );
}
