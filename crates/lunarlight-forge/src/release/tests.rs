use lunarlight_http::{Headers, Request, Response};
use serde_json::json;

use super::*;
use crate::api::Api;
use lunarlight_http::{Flow, Step};

const GITHUB_RELEASE: &str = r#"{
  "id": 1, "tag_name": "v1.2.0", "name": "1.2.0", "body": "Notes", "draft": false,
  "prerelease": true, "html_url": "https://github.com/a/b/releases/tag/v1.2.0",
  "created_at": "2026-01-01T00:00:00Z", "published_at": "2026-01-01T00:05:00Z"
}"#;

const GITLAB_RELEASE: &str = r#"{
  "tag_name": "v2.0.0", "name": null, "description": "Notes",
  "created_at": "2026-01-01T00:00:00Z", "released_at": "2026-02-01T00:00:00Z",
  "upcoming_release": true,
  "_links": {"self": "https://gitlab.com/g/p/-/releases/v2.0.0"}
}"#;

fn shown(request: &Request) -> (String, Value) {
    let body = match request.body.as_slice() {
        [] => Value::Null,
        body => serde_json::from_slice(body).unwrap(),
    };
    (request.url.expose().to_string(), body)
}

fn found<F: Flow<Error = Error>>(mut flow: F, status: u16, body: &str) -> Result<F::Output, Error> {
    flow.start();
    match flow.answer(Response::new(status, Headers::new(), body))? {
        Step::Done(found) => Ok(found),
        Step::Send(request) => panic!("asked for {request}"),
    }
}

#[test]
fn a_release_is_read_as_each_forge_describes_it() {
    for forge in [Forge::GitHub, Forge::Forgejo] {
        let release = one(forge, GITHUB_RELEASE.as_bytes()).unwrap().unwrap();
        assert_eq!(release.tag(), "v1.2.0");
        assert_eq!(release.name(), Some("1.2.0"));
        assert_eq!(release.body(), Some("Notes"));
        assert!(!release.draft());
        assert_eq!(release.prerelease(), Some(true));
        assert_eq!(release.upcoming(), None);
        assert_eq!(release.url(), "https://github.com/a/b/releases/tag/v1.2.0");
        assert_eq!(
            release.created().map(|at| at.to_string()).as_deref(),
            Some("2026-01-01T00:00:00Z")
        );
        assert_eq!(
            release.published().map(|at| at.to_string()).as_deref(),
            Some("2026-01-01T00:05:00Z")
        );
    }
    let release = one(Forge::GitLab, GITLAB_RELEASE.as_bytes())
        .unwrap()
        .unwrap();
    assert_eq!(release.tag(), "v2.0.0");
    assert_eq!(release.name(), None);
    assert!(!release.draft());
    assert_eq!(release.prerelease(), None);
    assert_eq!(release.upcoming(), Some(true));
    assert_eq!(release.url(), "https://gitlab.com/g/p/-/releases/v2.0.0");
    let unsaid = GITLAB_RELEASE.replace("\"upcoming_release\": true,", "");
    let release = one(Forge::GitLab, unsaid.as_bytes()).unwrap().unwrap();
    assert_eq!(release.upcoming(), None);
    assert_eq!(
        release.published().map(|at| at.to_string()).as_deref(),
        Some("2026-02-01T00:00:00Z")
    );
    let draft = r#"{"tag_name": "v0", "html_url": "u", "draft": true, "published_at": null}"#;
    let release = one(Forge::GitHub, draft.as_bytes()).unwrap().unwrap();
    assert!(release.draft());
    assert_eq!(
        (release.created(), release.published(), release.prerelease()),
        (None, None, Some(false))
    );
}

#[test]
fn a_release_that_is_not_as_described_is_refused() {
    for (forge, body) in [
        (
            Forge::GitHub,
            GITHUB_RELEASE.replace("2026-01-01T00:00:00Z", "then"),
        ),
        (
            Forge::GitHub,
            GITHUB_RELEASE.replace("2026-01-01T00:05:00Z", "then"),
        ),
        (
            Forge::GitLab,
            GITLAB_RELEASE.replace("2026-01-01T00:00:00Z", "then"),
        ),
        (
            Forge::GitLab,
            GITLAB_RELEASE.replace("2026-02-01T00:00:00Z", "then"),
        ),
        (Forge::GitLab, GITLAB_RELEASE.replace("_links", "links")),
    ] {
        assert_eq!(
            one(forge, body.as_bytes()).unwrap_err().reason(),
            Kind::Malformed,
            "{body}"
        );
    }
    for forge in [Forge::GitHub, Forge::GitLab] {
        assert_eq!(page(forge, b"{}").unwrap_err().reason(), Kind::Malformed);
    }
    let (releases, listed) = page(Forge::GitLab, format!("[{GITLAB_RELEASE}]").as_bytes()).unwrap();
    assert_eq!((releases.len(), listed), (1, 1));
}

#[test]
fn releases_are_listed_and_read_by_tag_where_each_forge_keeps_them() {
    for (api, all, tagged) in [
        (
            Api::github(),
            "https://api.github.com/repos/a/b/releases?per_page=100",
            "https://api.github.com/repos/a/b/releases/tags/v1%2Frc",
        ),
        (
            Api::gitlab(),
            "https://gitlab.com/api/v4/projects/a%2Fb/releases?per_page=100",
            "https://gitlab.com/api/v4/projects/a%2Fb/releases/v1%2Frc",
        ),
        (
            Api::codeberg(),
            "https://codeberg.org/api/v1/repos/a/b/releases?limit=50",
            "https://codeberg.org/api/v1/repos/a/b/releases/tags/v1%2Frc",
        ),
    ] {
        let repository = api.repository("a/b").unwrap();
        assert_eq!(shown(&repository.releases().start()).0, all);
        assert_eq!(
            shown(&repository.release("v1/rc").unwrap().start()).0,
            tagged
        );
    }
    let github = Api::github().repository("a/b").unwrap();
    assert_eq!(github.release("").unwrap_err().reason(), Kind::BadName);
    assert_eq!(found(github.release("v9").unwrap(), 404, "").unwrap(), None);
    assert!(
        found(github.release("v1.2.0").unwrap(), 200, GITHUB_RELEASE)
            .unwrap()
            .is_some()
    );
}

#[test]
fn a_release_is_published_as_each_forge_takes_one() {
    let release = NewRelease::new("v1.0.0")
        .target("main")
        .name("One")
        .body("Notes");
    let github = Api::github().repository("a/b").unwrap();
    assert_eq!(
        shown(
            &github
                .publish(&release.clone().draft().prerelease())
                .unwrap()
                .start()
        ),
        (
            "https://api.github.com/repos/a/b/releases".to_owned(),
            json!({"tag_name": "v1.0.0", "target_commitish": "main", "name": "One", "body": "Notes", "draft": true, "prerelease": true})
        )
    );
    let forgejo = Api::codeberg().repository("a/b").unwrap();
    assert_eq!(
        shown(&forgejo.publish(&NewRelease::new("v1")).unwrap().start()).1,
        json!({"tag_name": "v1", "draft": false, "prerelease": false})
    );
    let gitlab = Api::gitlab().repository("a/b").unwrap();
    assert_eq!(
        shown(&gitlab.publish(&release).unwrap().start()),
        (
            "https://gitlab.com/api/v4/projects/a%2Fb/releases".to_owned(),
            json!({"tag_name": "v1.0.0", "ref": "main", "name": "One", "description": "Notes"})
        )
    );
    for refused in [release.clone().draft(), release.clone().prerelease()] {
        assert_eq!(
            gitlab.publish(&refused).unwrap_err().reason(),
            Kind::Unsupported
        );
    }
    assert_eq!(
        github.publish(&NewRelease::new(" ")).unwrap_err().reason(),
        Kind::Empty
    );
    let published = found(gitlab.publish(&release).unwrap(), 201, GITLAB_RELEASE).unwrap();
    assert_eq!(published.tag(), "v2.0.0");
}
