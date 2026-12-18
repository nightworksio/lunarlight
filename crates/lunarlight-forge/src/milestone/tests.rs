use super::*;
use crate::api::Api;
use crate::testing::{answered, first, shown};

const GITHUB_MILESTONE: &str = r#"{
  "number": 3, "id": 1002, "title": "1.0", "description": "The first", "state": "open",
  "open_issues": 4, "closed_issues": 8, "html_url": "https://github.com/a/b/milestone/3",
  "created_at": "2026-01-01T00:00:00Z", "updated_at": "2026-01-02T00:00:00Z",
  "closed_at": null, "due_on": "2026-03-31T07:00:00Z"
}"#;

const FORGEJO_MILESTONE: &str = r#"{
  "id": 7, "title": "1.0", "description": "", "state": "closed",
  "open_issues": 0, "closed_issues": 2, "created_at": "2026-01-01T00:00:00Z",
  "updated_at": null, "closed_at": "2026-02-01T00:00:00Z", "due_on": null
}"#;

const GITLAB_MILESTONE: &str = r#"{
  "id": 12, "iid": 3, "project_id": 1, "title": "1.0", "description": null,
  "state": "active", "due_date": "2026-03-31", "start_date": "2026-01-01",
  "web_url": "https://gitlab.com/g/p/-/milestones/3",
  "created_at": "2026-01-01T00:00:00.000Z", "updated_at": "2026-01-02T00:00:00.000Z"
}"#;

/// The milestone `body` describes: on GitLab, which reads one from a
/// listing, as the one it lists.
fn read(forge: Forge, body: &str) -> Milestone {
    let body = match forge {
        Forge::GitLab => format!("[{body}]"),
        Forge::GitHub | Forge::Forgejo => body.to_owned(),
    };
    one(forge, body.as_bytes()).unwrap().unwrap()
}

#[test]
fn a_milestone_is_read_as_each_forge_describes_it() {
    let milestone = read(Forge::GitHub, GITHUB_MILESTONE);
    assert_eq!(milestone.number(), 3);
    assert_eq!(
        (milestone.title(), milestone.description()),
        ("1.0", Some("The first"))
    );
    assert_eq!(milestone.state(), State::Open);
    assert_eq!(
        milestone.due().map(|due| due.to_string()).as_deref(),
        Some("2026-03-31")
    );
    assert_eq!(
        (milestone.open_issues(), milestone.closed_issues()),
        (Some(4), Some(8))
    );
    assert_eq!(milestone.url(), Some("https://github.com/a/b/milestone/3"));
    assert_eq!(
        milestone.created().map(|at| at.to_string()).as_deref(),
        Some("2026-01-01T00:00:00Z")
    );
    assert_eq!(
        milestone.updated().map(|at| at.to_string()).as_deref(),
        Some("2026-01-02T00:00:00Z")
    );
    assert_eq!(milestone.closed(), None);
    let late = GITHUB_MILESTONE.replace("2026-03-31T07:00:00Z", "2026-03-31T23:30:00-02:00");
    let milestone = read(Forge::GitHub, &late);
    assert_eq!(
        milestone.due().map(|due| due.to_string()).as_deref(),
        Some("2026-04-01")
    );
    let milestone = read(Forge::Forgejo, FORGEJO_MILESTONE);
    assert_eq!((milestone.number(), milestone.state()), (7, State::Closed));
    assert_eq!(
        (milestone.due(), milestone.url(), milestone.updated()),
        (None, None, None)
    );
    assert_eq!(milestone.description(), Some(""));
    assert_eq!(
        milestone.closed().map(|at| at.to_string()).as_deref(),
        Some("2026-02-01T00:00:00Z")
    );
    let milestone = read(Forge::GitLab, GITLAB_MILESTONE);
    assert_eq!((milestone.number(), milestone.state()), (3, State::Open));
    assert_eq!(
        milestone.due().map(|due| due.to_string()).as_deref(),
        Some("2026-03-31")
    );
    assert_eq!(
        (milestone.open_issues(), milestone.closed_issues()),
        (None, None)
    );
    assert_eq!((milestone.description(), milestone.closed()), (None, None));
    assert_eq!(
        milestone.url(),
        Some("https://gitlab.com/g/p/-/milestones/3")
    );
    let closed = read(Forge::GitLab, &GITLAB_MILESTONE.replace("active", "closed"));
    assert_eq!(closed.state(), State::Closed);
    let undue = GITLAB_MILESTONE.replace(r#""2026-03-31""#, "null");
    assert_eq!(read(Forge::GitLab, &undue).due(), None);
}

#[test]
fn a_milestone_that_is_not_as_described_is_refused() {
    for (forge, body) in [
        (
            Forge::GitHub,
            GITHUB_MILESTONE.replace(r#""number": 3,"#, ""),
        ),
        (
            Forge::GitHub,
            GITHUB_MILESTONE.replace("\"open\"", "\"active\""),
        ),
        (
            Forge::GitHub,
            GITHUB_MILESTONE.replace("2026-03-31T07:00:00Z", "2026-03-31"),
        ),
        (
            Forge::GitHub,
            GITHUB_MILESTONE.replace("2026-01-01T00:00:00Z", "then"),
        ),
        (
            Forge::GitHub,
            GITHUB_MILESTONE.replace("\"open_issues\": 4", "\"open_issues\": -4"),
        ),
        (Forge::Forgejo, FORGEJO_MILESTONE.replace(r#""id": 7,"#, "")),
        (
            Forge::Forgejo,
            FORGEJO_MILESTONE.replace("2026-02-01T00:00:00Z", "then"),
        ),
        (
            Forge::GitLab,
            GITLAB_MILESTONE.replace("\"active\"", "\"open\""),
        ),
        (
            Forge::GitLab,
            GITLAB_MILESTONE.replace("\"2026-03-31\"", "\"2026-3-31\""),
        ),
        (
            Forge::GitLab,
            GITLAB_MILESTONE.replace("\"2026-03-31\"", "\"2026-02-30\""),
        ),
        (
            Forge::GitLab,
            GITLAB_MILESTONE.replace("\"2026-03-31\"", "\"20260331\""),
        ),
        (
            Forge::GitLab,
            GITLAB_MILESTONE.replace("\"2026-03-31\"", "\"2026-03-31T00:00\""),
        ),
        (
            Forge::GitLab,
            GITLAB_MILESTONE.replace("\"2026-03-31\"", "\"2026-03-3a\""),
        ),
        (
            Forge::GitLab,
            GITLAB_MILESTONE.replace("\"2026-03-31\"", "\"2026/03/31\""),
        ),
        (
            Forge::GitLab,
            GITLAB_MILESTONE.replace("\"2026-03-31\"", "\"20260-3-31\""),
        ),
        (
            Forge::GitLab,
            GITLAB_MILESTONE.replace("\"2026-03-31\"", "\"2026-03-31T00:00:00Z\""),
        ),
        (
            Forge::GitLab,
            GITLAB_MILESTONE.replace("2026-01-02T00:00:00.000Z", "then"),
        ),
    ] {
        let refused = page(forge, format!("[{body}]").as_bytes()).unwrap_err();
        assert_eq!(refused.reason(), Kind::Malformed, "{body}");
    }
    assert_eq!(
        page(Forge::GitLab, b"{}").unwrap_err().reason(),
        Kind::Malformed
    );
    let (read, listed) = page(Forge::GitLab, format!("[{GITLAB_MILESTONE}]").as_bytes()).unwrap();
    assert_eq!((read.len(), listed), (1, 1));
    let (read, listed) = page(Forge::GitHub, format!("[{GITHUB_MILESTONE}]").as_bytes()).unwrap();
    assert_eq!((read.len(), listed), (1, 1));
}

#[test]
fn each_forge_lists_and_reads_its_milestones_as_it_asks_for_them() {
    let github = Api::github().repository("a/b").unwrap();
    let gitlab = Api::gitlab().repository("g/p").unwrap();
    let forgejo = Api::codeberg().repository("a/b").unwrap();
    let url = |flow| shown(&first(flow)).0;
    assert_eq!(
        url(github.milestones(Which::Open)),
        "https://api.github.com/repos/a/b/milestones?state=open&per_page=100"
    );
    assert_eq!(
        url(github.milestones(Which::All)),
        "https://api.github.com/repos/a/b/milestones?state=all&per_page=100"
    );
    assert_eq!(
        url(forgejo.milestones(Which::All)),
        "https://codeberg.org/api/v1/repos/a/b/milestones?state=all&limit=50"
    );
    assert_eq!(
        url(gitlab.milestones(Which::Open)),
        "https://gitlab.com/api/v4/projects/g%2Fp/milestones?state=active&per_page=100"
    );
    assert_eq!(
        url(gitlab.milestones(Which::All)),
        "https://gitlab.com/api/v4/projects/g%2Fp/milestones?per_page=100"
    );
    assert_eq!(
        shown(&first(github.milestone(3).unwrap())).0,
        "https://api.github.com/repos/a/b/milestones/3"
    );
    assert_eq!(
        shown(&first(gitlab.milestone(3).unwrap())).0,
        "https://gitlab.com/api/v4/projects/g%2Fp/milestones?iids%5B%5D=3"
    );
    let found = answered(
        gitlab.milestone(3).unwrap(),
        200,
        &format!("[{GITLAB_MILESTONE}]"),
    );
    assert_eq!(found.unwrap().map(|milestone| milestone.number()), Some(3));
    assert_eq!(
        answered(gitlab.milestone(3).unwrap(), 200, "[]").unwrap(),
        None
    );
    assert_eq!(
        answered(github.milestone(3).unwrap(), 404, "{}").unwrap(),
        None
    );
    let found = answered(forgejo.milestone(7).unwrap(), 200, FORGEJO_MILESTONE);
    assert_eq!(
        found.unwrap().map(|milestone| milestone.state()),
        Some(State::Closed)
    );
    let past = crate::MOST_NUMBER + 1;
    assert_eq!(github.milestone(past).unwrap_err().reason(), Kind::BadName);
}

#[test]
fn a_milestone_is_known_by_its_id_and_its_group() {
    let github = read(Forge::GitHub, GITHUB_MILESTONE);
    assert_eq!((github.id(), github.group()), (3, None));
    let forgejo = read(Forge::Forgejo, FORGEJO_MILESTONE);
    assert_eq!((forgejo.id(), forgejo.group()), (7, None));
    let project = read(Forge::GitLab, GITLAB_MILESTONE);
    assert_eq!((project.id(), project.group()), (12, None));
    let grouped = GITLAB_MILESTONE.replace(r#""project_id": 1,"#, r#""group_id": 5,"#);
    assert_eq!(read(Forge::GitLab, &grouped).group(), Some(5));
    let both =
        GITLAB_MILESTONE.replace(r#""project_id": 1,"#, r#""project_id": 1, "group_id": 5,"#);
    assert_eq!(read(Forge::GitLab, &both).group(), None);
    let unnumbered = GITLAB_MILESTONE.replace(r#""id": 12,"#, "");
    let refused = page(Forge::GitLab, format!("[{unnumbered}]").as_bytes()).unwrap_err();
    assert_eq!(refused.reason(), Kind::Malformed);
}

#[test]
fn a_milestone_is_read_by_its_id() {
    let github = Api::github().repository("a/b").unwrap();
    let gitlab = Api::gitlab().repository("g/p").unwrap();
    assert_eq!(
        shown(&first(github.milestone_by_id(3).unwrap())).0,
        "https://api.github.com/repos/a/b/milestones/3"
    );
    assert_eq!(
        shown(&first(gitlab.milestone_by_id(12).unwrap())).0,
        "https://gitlab.com/api/v4/projects/g%2Fp/milestones/12"
    );
    let found = answered(gitlab.milestone_by_id(12).unwrap(), 200, GITLAB_MILESTONE);
    assert_eq!(found.unwrap().map(|milestone| milestone.number()), Some(3));
    let found = answered(github.milestone_by_id(3).unwrap(), 200, GITHUB_MILESTONE);
    assert_eq!(found.unwrap().map(|milestone| milestone.id()), Some(3));
    assert_eq!(
        answered(gitlab.milestone_by_id(12).unwrap(), 404, "{}").unwrap(),
        None
    );
    let past = crate::MOST_NUMBER + 1;
    let refused = gitlab.milestone_by_id(past).unwrap_err();
    assert_eq!(refused.reason(), Kind::BadName);
}

#[test]
fn a_gitlab_group_lists_and_reads_its_own_milestones() {
    let group = Api::gitlab().organization("g/sub").unwrap();
    assert_eq!(
        listed(group.milestones(Which::Open).unwrap()),
        "https://gitlab.com/api/v4/groups/g%2Fsub/milestones?state=active&per_page=100"
    );
    assert_eq!(
        listed(group.milestones(Which::All).unwrap()),
        "https://gitlab.com/api/v4/groups/g%2Fsub/milestones?per_page=100"
    );
    assert_eq!(
        shown(&first(group.milestone(12).unwrap())).0,
        "https://gitlab.com/api/v4/groups/g%2Fsub/milestones/12"
    );
    let grouped = GITLAB_MILESTONE.replace(r#""project_id": 1,"#, r#""group_id": 5,"#);
    let found = answered(group.milestone(12).unwrap(), 200, &grouped).unwrap();
    assert_eq!(found.and_then(|milestone| milestone.group()), Some(5));
    let past = crate::MOST_NUMBER + 1;
    assert_eq!(group.milestone(past).unwrap_err().reason(), Kind::BadName);
    for owner in [
        Api::gitlab().user("root").unwrap(),
        Api::github().organization("acme").unwrap(),
        Api::codeberg().organization("acme").unwrap(),
    ] {
        assert_eq!(
            owner.milestones(Which::All).unwrap_err().reason(),
            Kind::Unsupported
        );
        assert_eq!(owner.milestone(1).unwrap_err().reason(), Kind::Unsupported);
    }
}

/// The URL of the first page `list` asks for.
fn listed(list: List<Milestone>) -> String {
    shown(&first(list)).0
}

#[test]
fn a_gitlab_group_s_milestones_are_relisted_by_their_pages_validators() {
    use lunarlight_http::{Flow, Step, Validators};
    use lunarlight_testkit::exchange::response;

    use crate::relisted::Relisted;

    let group = Api::gitlab().organization("g").unwrap();
    let known = vec![Validators::given(Some("\"1\""), None)];
    let mut relisting = group
        .milestones(Which::All)
        .unwrap()
        .relisted(known)
        .unwrap();
    let asked = relisting.start();
    assert_eq!(
        (
            asked.url.expose().as_str(),
            asked
                .headers
                .get("if-none-match")
                .map(|tag| tag.expose().to_string())
        ),
        (
            "https://gitlab.com/api/v4/groups/g/milestones?per_page=100",
            Some("\"1\"".to_owned())
        )
    );
    let Step::Send(past) = relisting.answer(response(304, &[], "")).unwrap() else {
        panic!("no page past those known is asked");
    };
    assert_eq!(
        (
            past.url.expose().as_str(),
            past.headers.get("if-none-match")
        ),
        (
            "https://gitlab.com/api/v4/groups/g/milestones?per_page=100&page=2",
            None
        )
    );
    let Step::Done(Some(Relisted::Unchanged)) = relisting.answer(response(200, &[], "[]")).unwrap()
    else {
        panic!("the milestones are not as they were");
    };
}
