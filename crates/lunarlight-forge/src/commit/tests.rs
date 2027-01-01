use super::*;
use crate::api::Api;
use crate::error::Kind;
use crate::testing::{answered, split};
use lunarlight_http::Flow;

const GITHUB_COMMIT: &str = r#"{
  "sha": "abc123", "html_url": "https://github.com/a/b/commit/abc123",
  "commit": {
    "message": "Fix it\n\nLonger.",
    "author": {"name": "Ada", "email": "ada@example.com", "date": "2026-01-01T00:00:00Z"},
    "committer": {"name": "GitHub", "email": "noreply@github.com", "date": "2026-01-01T00:01:00Z"}
  },
  "author": {"login": "ada", "type": "User"}, "committer": null,
  "parents": [{"sha": "p1"}, {"sha": "p2"}]
}"#;

const GITLAB_COMMIT: &str = r#"{
  "id": "def456", "short_id": "def4", "title": "Fix", "message": "Fix\n",
  "author_name": "Ada", "author_email": "ada@example.com", "authored_date": "2026-01-01T01:00:00.000+01:00",
  "committer_name": "Bob", "committer_email": "bob@example.com", "committed_date": "2026-01-01T00:00:00Z",
  "parent_ids": ["p1"], "web_url": "https://gitlab.com/g/p/-/commit/def456"
}"#;

#[test]
fn a_commit_is_read_as_github_and_forgejo_describe_it() {
    for forge in [Forge::GitHub, Forge::Forgejo] {
        let commit = one(forge, GITHUB_COMMIT.as_bytes()).unwrap().unwrap();
        assert_eq!(commit.sha(), "abc123");
        assert_eq!(commit.message(), "Fix it\n\nLonger.");
        let author = commit.author().unwrap();
        assert_eq!((author.name(), author.email()), ("Ada", "ada@example.com"));
        assert_eq!(
            author.at().map(|at| at.to_string()).as_deref(),
            Some("2026-01-01T00:00:00Z")
        );
        assert_eq!(commit.committer().map(Person::name), Some("GitHub"));
        assert_eq!(commit.login(), Some("ada"));
        assert_eq!(commit.author_account().map(Account::login), Some("ada"));
        assert_eq!(commit.committer_account(), None);
        assert_eq!(commit.parents(), ["p1", "p2"]);
        assert_eq!(commit.url(), Some("https://github.com/a/b/commit/abc123"));
    }
    let bare = r#"{"sha": "s", "commit": {"message": "m", "author": null, "committer": {"name": "n", "email": "e"}}, "author": null}"#;
    let commit = one(Forge::GitHub, bare.as_bytes()).unwrap().unwrap();
    assert_eq!(
        (commit.author(), commit.login(), commit.url()),
        (None, None, None)
    );
    assert_eq!(commit.committer().and_then(Person::at), None);
    assert_eq!(commit.parents(), [] as [String; 0]);
}

#[test]
fn a_commit_says_whether_its_signature_was_verified_where_the_forge_says() {
    let signed = r#"{"sha": "s", "commit": {"message": "m", "verification": {"verified": true, "reason": "valid"}}}"#;
    let unsigned = r#"{"sha": "s", "commit": {"message": "m", "verification": {"verified": false, "reason": "unsigned"}}}"#;
    let unsaid = r#"{"sha": "s", "commit": {"message": "m", "verification": null}}"#;
    for forge in [Forge::GitHub, Forge::Forgejo] {
        let read = |body: &str| one(forge, body.as_bytes()).unwrap().unwrap().verified();
        assert_eq!(read(signed), Some(true));
        assert_eq!(read(unsigned), Some(false));
        assert_eq!(read(unsaid), None);
        assert_eq!(read(GITHUB_COMMIT), None);
    }
    let gitlab = one(Forge::GitLab, GITLAB_COMMIT.as_bytes())
        .unwrap()
        .unwrap();
    assert_eq!(gitlab.verified(), None);
    let unread = r#"{"sha": "s", "commit": {"message": "m", "verification": {"verified": "yes"}}}"#;
    let refused = one(Forge::GitHub, unread.as_bytes()).unwrap_err();
    assert_eq!(refused.reason(), Kind::Malformed);
}

#[test]
fn a_commit_is_read_as_gitlab_describes_it() {
    let commit = one(Forge::GitLab, GITLAB_COMMIT.as_bytes())
        .unwrap()
        .unwrap();
    assert_eq!(commit.sha(), "def456");
    assert_eq!(commit.message(), "Fix\n");
    assert_eq!(
        commit
            .author()
            .and_then(Person::at)
            .map(|at| at.to_string())
            .as_deref(),
        Some("2026-01-01T00:00:00Z")
    );
    assert_eq!(
        commit.committer().map(Person::email),
        Some("bob@example.com")
    );
    assert_eq!(commit.login(), None);
    assert_eq!(commit.parents(), ["p1"]);
    let bare = r#"{"id": "s", "message": "m", "author_name": "Ada"}"#;
    let commit = one(Forge::GitLab, bare.as_bytes()).unwrap().unwrap();
    assert_eq!(
        commit
            .author()
            .map(|person| (person.name(), person.email())),
        Some(("Ada", ""))
    );
    assert_eq!((commit.committer(), commit.url()), (None, None));
    let only_mail = r#"{"id": "s", "message": "m", "committer_email": "c@example.com"}"#;
    let commit = one(Forge::GitLab, only_mail.as_bytes()).unwrap().unwrap();
    assert_eq!(commit.committer().map(Person::name), Some(""));
}

#[test]
fn a_commit_that_is_not_as_described_is_refused() {
    for (forge, body) in [
        (
            Forge::GitHub,
            GITHUB_COMMIT.replace("2026-01-01T00:00:00Z", "then"),
        ),
        (
            Forge::GitHub,
            GITHUB_COMMIT.replace("2026-01-01T00:01:00Z", "then"),
        ),
        (
            Forge::GitLab,
            GITLAB_COMMIT.replace("2026-01-01T01:00:00.000+01:00", "then"),
        ),
        (
            Forge::GitLab,
            GITLAB_COMMIT.replace("2026-01-01T00:00:00Z", "then"),
        ),
        (Forge::Forgejo, r#"{"sha": "s"}"#.to_owned()),
    ] {
        assert_eq!(
            one(forge, body.as_bytes()).unwrap_err().reason(),
            Kind::Malformed
        );
    }
    for forge in [Forge::GitHub, Forge::GitLab] {
        assert_eq!(page(forge, b"{}").unwrap_err().reason(), Kind::Malformed);
    }
    let (commits, listed, stamps) =
        split(page(Forge::GitLab, format!("[{GITLAB_COMMIT}]").as_bytes()).unwrap());
    assert_eq!((commits.len(), listed), (1, 1));
    // A commit is weighed by its sha alone, whatever its dates.
    assert_eq!(stamps, [(commits[0].sha().to_owned(), None)]);
    let (commits, listed, _) = split(
        page(
            Forge::GitHub,
            format!("[{GITHUB_COMMIT},{GITHUB_COMMIT}]").as_bytes(),
        )
        .unwrap(),
    );
    assert_eq!((commits.len(), listed), (2, 2));
}

#[test]
fn commits_are_listed_from_a_branch_and_read_where_each_forge_keeps_them() {
    for (api, all, from, sha) in [
        (
            Api::github(),
            "https://api.github.com/repos/a/b/commits?per_page=100",
            "https://api.github.com/repos/a/b/commits?per_page=100&sha=feature%2Fx",
            "https://api.github.com/repos/a/b/commits/feature%2Fx",
        ),
        (
            Api::gitlab(),
            "https://gitlab.com/api/v4/projects/a%2Fb/repository/commits?per_page=100",
            "https://gitlab.com/api/v4/projects/a%2Fb/repository/commits?per_page=100&ref_name=feature%2Fx",
            "https://gitlab.com/api/v4/projects/a%2Fb/repository/commits/feature%2Fx",
        ),
        (
            Api::codeberg(),
            "https://codeberg.org/api/v1/repos/a/b/commits?limit=50&stat=false&verification=false&files=false",
            "https://codeberg.org/api/v1/repos/a/b/commits?limit=50&stat=false&verification=false&files=false&sha=feature%2Fx",
            "https://codeberg.org/api/v1/repos/a/b/git/commits/feature%2Fx",
        ),
    ] {
        let repository = api.repository("a/b").unwrap();
        let url = |request: lunarlight_http::Request| request.url.expose().to_string();
        assert_eq!(url(repository.commits(None).unwrap().start()), all);
        assert_eq!(
            url(repository.commits(Some("feature/x")).unwrap().start()),
            from
        );
        assert_eq!(url(repository.commit("feature/x").unwrap().start()), sha);
    }
    let github = Api::github().repository("a/b").unwrap();
    assert_eq!(
        github.commits(Some("")).unwrap_err().reason(),
        Kind::BadName
    );
    assert_eq!(github.commit("..").unwrap_err().reason(), Kind::BadName);
    let commit = answered(github.commit("abc123").unwrap(), 200, GITHUB_COMMIT).unwrap();
    assert_eq!(
        commit.map(|commit| commit.sha().to_owned()).as_deref(),
        Some("abc123")
    );
    assert_eq!(
        answered(github.commit("abc123").unwrap(), 404, "").unwrap(),
        None
    );
}

#[test]
fn the_last_commit_that_changed_a_path_is_asked_of_each_forge_as_one_page_of_one() {
    for (api, asked) in [
        (
            Api::github(),
            "https://api.github.com/repos/a/b/commits?per_page=1&sha=feature%2Fx&path=state%2Fa+b.json",
        ),
        (
            Api::gitlab(),
            "https://gitlab.com/api/v4/projects/a%2Fb/repository/commits?per_page=1&ref_name=feature%2Fx&path=state%2Fa+b.json",
        ),
        (
            Api::codeberg(),
            "https://codeberg.org/api/v1/repos/a/b/commits?limit=1&stat=false&verification=false&files=false&sha=feature%2Fx&path=state%2Fa+b.json",
        ),
    ] {
        let repository = api.repository("a/b").unwrap();
        let mut last = repository
            .last_commit("feature/x", "state/a b.json")
            .unwrap();
        let request = last.start();
        assert_eq!(request.url.expose().as_str(), asked);
        assert_eq!(request.method, lunarlight_http::Method::Get);
    }
    let github = Api::github().repository("a/b").unwrap();
    for (reference, path, kind) in [
        ("", "a", Kind::BadName),
        ("main", "", Kind::BadPath),
        ("main", "a/../b", Kind::BadPath),
        ("main", "/a", Kind::BadPath),
        // The path is held first, as a file's is wherever it is read.
        ("", "", Kind::BadPath),
    ] {
        let refused = github.last_commit(reference, path).unwrap_err();
        assert_eq!(refused.reason(), kind, "{reference:?} {path:?}");
    }
}

#[test]
fn the_last_commit_is_the_first_listed_and_nothing_where_none_is() {
    let github = Api::github().repository("a/b").unwrap();
    let other = GITHUB_COMMIT.replace("abc123", "older");
    let listed = format!("[{GITHUB_COMMIT},{other}]");
    let last = answered(github.last_commit("main", "a").unwrap(), 200, &listed).unwrap();
    let last = last.unwrap();
    assert_eq!(last.sha(), "abc123");
    assert_eq!(
        last.committer()
            .and_then(Person::at)
            .map(|at| at.to_string())
            .as_deref(),
        Some("2026-01-01T00:01:00Z")
    );
    assert_eq!(
        answered(github.last_commit("main", "a").unwrap(), 200, "[]").unwrap(),
        None
    );
    assert_eq!(
        answered(github.last_commit("main", "a").unwrap(), 404, "").unwrap(),
        None
    );
    let gitlab = Api::gitlab().repository("a/b").unwrap();
    let listed = format!("[{GITLAB_COMMIT}]");
    let last = answered(gitlab.last_commit("main", "a").unwrap(), 200, &listed).unwrap();
    assert_eq!(
        last.map(|last| last.sha().to_owned()).as_deref(),
        Some("def456")
    );
    assert_eq!(
        answered(gitlab.last_commit("main", "a").unwrap(), 200, "[]").unwrap(),
        None
    );
    let forgejo = Api::codeberg().repository("a/b").unwrap();
    let last = answered(forgejo.last_commit("main", "a").unwrap(), 200, &listed);
    assert_eq!(last.unwrap_err().reason(), Kind::Malformed);
    // Every commit listed is read, so a page whose second is none is refused.
    let second = format!(r#"[{GITHUB_COMMIT},{{"sha": "s"}}]"#);
    for (repository, body) in [
        (&github, second.as_str()),
        (&github, "{}"),
        (&gitlab, "{}"),
        (&gitlab, r#"[{"id": 1}]"#),
    ] {
        let refused = answered(repository.last_commit("main", "a").unwrap(), 200, body);
        assert_eq!(refused.unwrap_err().reason(), Kind::Malformed, "{body}");
    }
    let refused = answered(github.last_commit("main", "a").unwrap(), 409, "{}");
    assert_eq!(refused.unwrap_err().reason(), Kind::Answered);
}

#[test]
fn a_commit_names_the_accounts_its_forge_tied_it_to() {
    let tied = GITHUB_COMMIT.replace(
        r#""committer": null"#,
        r#""committer": {"login": "web-flow", "id": 19864447, "type": "User"}"#,
    );
    let commit = one(Forge::GitHub, tied.as_bytes()).unwrap().unwrap();
    let committer = commit.committer_account().unwrap();
    assert_eq!(
        (committer.login(), committer.id()),
        ("web-flow", Some(19_864_447))
    );
    // GitHub writes an address of no account's as an empty object too.
    let untied = GITHUB_COMMIT.replace(r#"{"login": "ada", "type": "User"}"#, "{}");
    let commit = one(Forge::GitHub, untied.as_bytes()).unwrap().unwrap();
    assert_eq!((commit.author_account(), commit.login()), (None, None));
    let partly = GITHUB_COMMIT.replace(r#"{"login": "ada", "type": "User"}"#, r#"{"id": 1}"#);
    let refused = one(Forge::GitHub, partly.as_bytes()).unwrap_err();
    assert_eq!(refused.reason(), Kind::Malformed);
}

#[test]
fn a_pull_request_s_commits_are_listed_as_each_forge_lists_them() {
    for (api, url) in [
        (
            Api::github(),
            "https://api.github.com/repos/a/b/pulls/5/commits?per_page=100",
        ),
        (
            Api::gitlab(),
            "https://gitlab.com/api/v4/projects/a%2Fb/merge_requests/5/commits?per_page=100",
        ),
        (
            Api::codeberg(),
            "https://codeberg.org/api/v1/repos/a/b/pulls/5/commits?limit=50&verification=false&files=false",
        ),
    ] {
        let repository = api.repository("a/b").unwrap();
        let list = repository.pull_commits(5).unwrap();
        assert_eq!(crate::testing::first(list).url.expose().as_str(), url);
        let past = repository.pull_commits(crate::MOST_NUMBER + 1);
        assert_eq!(past.map(|_| ()).unwrap_err().reason(), Kind::BadName);
    }
}

/// `count` commits, as GitHub writes a page of them.
fn commits(count: usize) -> String {
    let one = r#"{"sha": "c", "commit": {"message": "m"}}"#;
    format!("[{}]", vec![one; count].join(","))
}

#[test]
fn a_pull_request_s_commits_are_whole_only_where_the_forge_lists_them_all() {
    let github = Api::github().repository("a/b").unwrap();
    for (last, whole) in [(49, true), (50, false)] {
        let (full, rest) = (commits(100), commits(last));
        let (sent, found) = crate::testing::asked(
            github.pull_commits(5).unwrap(),
            &[(200, full.as_str()), (200, &full), (200, &rest)],
        );
        assert_eq!(sent.len(), 3);
        let listed = found.unwrap().unwrap();
        assert_eq!(listed.items().len(), 200 + last);
        assert_eq!(listed.whole(), whole, "{last}");
    }
    // GitLab and Forgejo say how many there are.
    let one = r#"[{"id": "c", "message": "m"}]"#;
    for (said, whole) in [("1", true), ("2", false)] {
        let answer = lunarlight_testkit::exchange::response(200, &[("X-Total", said)], one);
        let list = Api::gitlab().repository("a/b").unwrap().pull_commits(5);
        let listed = crate::testing::found(list.unwrap(), answer).unwrap();
        assert_eq!(listed.unwrap().whole(), whole, "{said}");
    }
}
