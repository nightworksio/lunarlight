use lunarlight_http::{Cursor, Response, Validators};
use lunarlight_testkit::exchange::{driven, response};

use super::*;
use crate::api::Api;
use crate::poll::sealed::Sealed as _;
use crate::testing::{asked, first, only, shown, split};

const GITHUB_PACKAGE: &str = r#"{
  "id": 197, "name": "app", "package_type": "container", "visibility": "public",
  "html_url": "https://github.com/orgs/acme/packages/container/package/app",
  "version_count": 3, "repository": {"id": 1, "full_name": "acme/app"},
  "created_at": "2026-01-01T00:00:00Z", "updated_at": "2026-01-02T00:00:00Z"
}"#;

const GITHUB_VERSION: &str = r#"{
  "id": 45, "name": "sha256:abc", "html_url": "https://github.com/orgs/acme/packages/container/app/45",
  "created_at": "2026-01-01T00:00:00Z", "updated_at": "2026-01-02T00:00:00Z",
  "metadata": {"package_type": "container", "container": {"tags": ["latest", "1.0"]}}
}"#;

const GITLAB_PACKAGE: &str = r#"{
  "id": 3, "name": "@acme/app", "version": "1.0.0", "package_type": "npm",
  "created_at": "2026-01-01T00:00:00.000Z", "project_path": "acme/app",
  "_links": {"web_path": "/acme/app/-/packages/3"}
}"#;

const FORGEJO_PACKAGE: &str = r#"{
  "id": 8, "type": "cargo", "name": "app", "version": "0.1.0",
  "html_url": "https://codeberg.org/acme/-/packages/cargo/app/0.1.0",
  "created_at": "2026-01-01T00:00:00Z", "repository": {"full_name": "acme/app"},
  "owner": {"login": "acme"}, "creator": {"login": "octo"}
}"#;

fn listed(forge: Forge, body: &str) -> Package {
    only(page(forge, format!("[{body}]").as_bytes()))
}

#[test]
fn a_package_is_read_as_each_forge_lists_it() {
    let package = listed(Forge::GitHub, GITHUB_PACKAGE);
    assert_eq!(
        (package.id(), package.name(), package.kind()),
        (197, "app", "container")
    );
    assert_eq!((package.version(), package.tags()), (None, &[][..]));
    assert_eq!(package.repository(), Some("acme/app"));
    assert_eq!(
        package.url(),
        Some("https://github.com/orgs/acme/packages/container/package/app")
    );
    assert_eq!(
        package.created().map(|at| at.to_string()).as_deref(),
        Some("2026-01-01T00:00:00Z")
    );
    assert_eq!(
        package.updated().map(|at| at.to_string()).as_deref(),
        Some("2026-01-02T00:00:00Z")
    );
    let package = listed(Forge::GitLab, GITLAB_PACKAGE);
    assert_eq!(
        (package.name(), package.kind(), package.version()),
        ("@acme/app", "npm", Some("1.0.0"))
    );
    assert_eq!(package.repository(), Some("acme/app"));
    assert_eq!(package.url(), Some("/acme/app/-/packages/3"));
    assert_eq!(package.updated(), None);
    let bare = r#"{"id": 3, "name": "a", "package_type": "npm"}"#;
    let package = listed(Forge::GitLab, bare);
    assert_eq!(
        (package.version(), package.url(), package.created()),
        (None, None, None)
    );
    let package = listed(Forge::Forgejo, FORGEJO_PACKAGE);
    assert_eq!(
        (package.id(), package.kind(), package.version()),
        (8, "cargo", Some("0.1.0"))
    );
    assert_eq!(package.repository(), Some("acme/app"));
    assert_eq!(package.updated(), None);
    for (forge, body) in [
        (
            Forge::GitHub,
            GITHUB_PACKAGE.replace("2026-01-02T00:00:00Z", "then"),
        ),
        (
            Forge::GitHub,
            GITHUB_PACKAGE.replace(r#""package_type": "container","#, ""),
        ),
        (
            Forge::GitLab,
            GITLAB_PACKAGE.replace("2026-01-01T00:00:00.000Z", "then"),
        ),
        (
            Forge::Forgejo,
            FORGEJO_PACKAGE.replace("2026-01-01T00:00:00Z", "then"),
        ),
        (
            Forge::Forgejo,
            FORGEJO_PACKAGE.replace(r#""type": "cargo","#, ""),
        ),
    ] {
        let refused = page(forge, format!("[{body}]").as_bytes()).unwrap_err();
        assert_eq!(refused.reason(), Kind::Malformed, "{body}");
    }
}

#[test]
fn a_github_package_s_versions_are_read_with_their_tags() {
    let (read, listed, stamps) = split(
        versions(
            Forge::GitHub,
            "container/app",
            format!("[{GITHUB_VERSION}]").as_bytes(),
        )
        .unwrap(),
    );
    assert_eq!(listed, 1);
    assert_eq!(
        stamps,
        [("45".to_owned(), Some("2026-01-01T00:00:00Z".to_owned()))]
    );
    let version = &read[0];
    assert_eq!(
        (version.id(), version.name(), version.kind()),
        (45, "app", "container")
    );
    assert_eq!(version.version(), Some("sha256:abc"));
    assert_eq!(version.tags(), ["latest", "1.0"]);
    assert_eq!(version.repository(), None);
    assert_eq!(
        version.updated().map(|at| at.to_string()).as_deref(),
        Some("2026-01-02T00:00:00Z")
    );
    let bare = r#"[{"id": 46, "name": "1.0.0"}]"#;
    let version = only(versions(Forge::GitHub, "npm/@acme/app", bare.as_bytes()));
    assert_eq!((version.name(), version.kind()), ("@acme/app", "npm"));
    assert_eq!(version.tags(), [] as [String; 0]);
    let untagged = r#"[{"id": 46, "name": "1.0.0", "metadata": {"package_type": "npm"}}]"#;
    let version = only(versions(Forge::GitHub, "npm/app", untagged.as_bytes()));
    assert_eq!(version.tags(), [] as [String; 0]);
    let version = only(versions(Forge::GitHub, "npm", bare.as_bytes()));
    assert_eq!((version.name(), version.kind()), ("", "npm"));
    for refused in [
        GITHUB_VERSION.replace("2026-01-01T00:00:00Z", "then"),
        GITHUB_VERSION.replace("2026-01-02T00:00:00Z", "then"),
    ] {
        let read = versions(
            Forge::GitHub,
            "container/app",
            format!("[{refused}]").as_bytes(),
        );
        assert_eq!(
            read.err().map(|error| error.reason()),
            Some(Kind::Malformed)
        );
    }
}

#[test]
fn each_forge_lists_an_owner_s_packages_where_it_keeps_them() {
    let acme = |api: Api| api.organization("acme").unwrap();
    let url = |flow| shown(&first(flow)).0;
    assert_eq!(
        url(acme(Api::github()).packages(Some("container")).unwrap()),
        "https://api.github.com/orgs/acme/packages?per_page=100&package_type=container"
    );
    assert_eq!(
        url(Api::github()
            .user("octo")
            .unwrap()
            .packages(Some("npm"))
            .unwrap()),
        "https://api.github.com/users/octo/packages?per_page=100&package_type=npm"
    );
    assert_eq!(
        url(acme(Api::gitlab()).packages(None).unwrap()),
        "https://gitlab.com/api/v4/groups/acme/packages?order_by=created_at&sort=desc&per_page=100"
    );
    assert_eq!(
        url(acme(Api::gitlab()).packages(Some("npm")).unwrap()),
        "https://gitlab.com/api/v4/groups/acme/packages?order_by=created_at&sort=desc&per_page=100&package_type=npm"
    );
    assert_eq!(
        url(acme(Api::codeberg()).packages(None).unwrap()),
        "https://codeberg.org/api/v1/packages/acme?limit=50"
    );
    assert_eq!(
        url(Api::codeberg()
            .user("octo")
            .unwrap()
            .packages(Some("cargo"))
            .unwrap()),
        "https://codeberg.org/api/v1/packages/octo?limit=50&type=cargo"
    );
    assert_eq!(
        url(acme(Api::github())
            .package_versions("npm", "@acme/app")
            .unwrap()),
        "https://api.github.com/orgs/acme/packages/npm/%40acme%2Fapp/versions?per_page=100"
    );
    let (_, found) = asked(
        acme(Api::github())
            .package_versions("container", "app")
            .unwrap(),
        &[(200, &format!("[{GITHUB_VERSION}]"))],
    );
    let found = found.unwrap().unwrap();
    assert_eq!(found.items()[0].name(), "app");
    let refused = |result: Result<List<Package>, Error>| result.unwrap_err().reason();
    assert_eq!(
        refused(acme(Api::github()).packages(None)),
        Kind::Unsupported
    );
    let root = Api::gitlab().user("root").unwrap();
    assert_eq!(refused(root.packages(Some("npm"))), Kind::Unsupported);
    assert_eq!(
        refused(acme(Api::gitlab()).package_versions("npm", "a")),
        Kind::Unsupported
    );
    assert_eq!(
        refused(acme(Api::codeberg()).package_versions("npm", "a")),
        Kind::Unsupported
    );
    assert_eq!(
        refused(acme(Api::github()).packages(Some(""))),
        Kind::BadName
    );
    assert_eq!(
        refused(acme(Api::github()).package_versions("a/b", "c")),
        Kind::BadName
    );
    assert_eq!(
        refused(acme(Api::github()).package_versions("..", "c")),
        Kind::BadName
    );
    assert_eq!(
        refused(acme(Api::github()).package_versions("npm", "")),
        Kind::BadName
    );
    let long = "a".repeat(crate::MOST_NAME + 1);
    let lengthy = Api::codeberg().user("a").unwrap();
    assert!(lengthy.packages(None).is_ok());
    assert_eq!(
        refused(Api::codeberg().user("a").unwrap().packages(Some(&long))),
        Kind::BadName
    );
}

#[test]
fn a_gitlab_project_lists_its_own_packages() {
    let gitlab = Api::gitlab().repository("g/p").unwrap();
    assert_eq!(
        shown(&first(gitlab.packages(Some("npm")).unwrap())).0,
        "https://gitlab.com/api/v4/projects/g%2Fp/packages?order_by=created_at&sort=desc&per_page=100&package_type=npm"
    );
    for elsewhere in [Api::github(), Api::codeberg()] {
        let repository = elsewhere.repository("a/b").unwrap();
        assert_eq!(
            repository.packages(None).unwrap_err().reason(),
            Kind::Unsupported
        );
    }
    assert_eq!(
        gitlab.packages(Some("")).unwrap_err().reason(),
        Kind::BadName
    );
}

#[test]
fn a_package_names_its_repository_s_id_and_who_may_see_it() {
    let package = listed(Forge::GitHub, GITHUB_PACKAGE);
    assert_eq!(package.repository_id(), Some(1));
    assert_eq!(package.visibility(), Some(Visibility::Public));
    let package = listed(
        Forge::GitLab,
        &GITLAB_PACKAGE.replace(r#""id": 3,"#, r#""id": 3, "project_id": 77,"#),
    );
    assert_eq!(
        (package.repository_id(), package.visibility()),
        (Some(77), None)
    );
    let package = listed(Forge::Forgejo, FORGEJO_PACKAGE);
    assert_eq!(
        (package.repository_id(), package.visibility()),
        (None, None)
    );
    for (said, seen) in [
        ("limited", Visibility::Internal),
        ("public", Visibility::Public),
        ("private", Visibility::Private),
        ("secret", Visibility::Private),
    ] {
        let owned = FORGEJO_PACKAGE
            .replace(
                r#""owner": {"login": "acme"}"#,
                &format!(r#""owner": {{"login": "acme", "visibility": "{said}"}}"#),
            )
            .replace(
                r#""full_name": "acme/app""#,
                r#""id": 5, "full_name": "acme/app""#,
            );
        let package = listed(Forge::Forgejo, &owned);
        assert_eq!(
            (package.repository_id(), package.visibility()),
            (Some(5), Some(seen)),
            "{said}"
        );
    }
}

#[test]
fn a_package_describes_the_repository_it_is_linked_to() {
    let whole = GITHUB_PACKAGE.replace(
        r#""repository": {"id": 1, "full_name": "acme/app"}"#,
        r#""repository": {"id": 1, "full_name": "acme/app", "private": true, "visibility": "internal",
            "topics": ["cli"], "custom_properties": {"team": "core"}}"#,
    );
    let package = listed(Forge::GitHub, &whole);
    let linked = package.linked().unwrap();
    assert_eq!((linked.name(), linked.path()), ("app", "acme/app"));
    assert_eq!(linked.visibility(), Some(Visibility::Internal));
    assert_eq!(package.visibility(), Some(Visibility::Public));
    assert_eq!(linked.topics(), Some(&["cli".to_owned()][..]));
    assert_eq!(
        linked.properties(),
        Some(&[("team".to_owned(), vec!["core".to_owned()])][..])
    );
    let grouped = GITLAB_PACKAGE.replace(r#""id": 3,"#, r#""id": 3, "project_id": 77,"#);
    let package = listed(Forge::GitLab, &grouped);
    let linked = package.linked().unwrap();
    assert_eq!((linked.id(), linked.path()), (Some(77), "acme/app"));
    assert_eq!((linked.visibility(), linked.topics()), (None, None));
    let flagged = FORGEJO_PACKAGE.replace(
        r#""repository": {"#,
        r#""repository": {"private": false, "internal": true, "#,
    );
    let package = listed(Forge::Forgejo, &flagged);
    assert_eq!(
        package.linked().and_then(RepositoryInfo::visibility),
        Some(Visibility::Internal)
    );
    let alone = r#"{"id": 3, "name": "a", "package_type": "npm", "project_id": 77}"#;
    let package = listed(Forge::GitLab, alone);
    assert_eq!((package.linked(), package.repository()), (None, None));
    assert_eq!(package.repository_id(), Some(77));
}

#[test]
fn a_package_is_weighed_by_its_id_and_when_it_was_published() {
    let body = format!("[{GITLAB_PACKAGE}]");
    let (packages, listed, stamps) = split(page(Forge::GitLab, body.as_bytes()).unwrap());
    assert_eq!((packages.len(), listed), (1, 1));
    assert_eq!(
        stamps,
        [("3".to_owned(), Some("2026-01-01T00:00:00Z".to_owned()))]
    );
    assert!(Package::by_made(Forge::GitHub));
    assert!(!Package::by_made(Forge::GitLab));
    assert!(!Package::by_made(Forge::Forgejo));
}

/// A page of versions, each its id and the day of January 2026 it was
/// published on, answered with the `ETag` `etag` and linking to a next page
/// where `more`.
fn published(etag: &str, more: bool, listed: &[(u64, u8)]) -> Response {
    let versions: Vec<String> = listed
        .iter()
        .map(|(id, day)| {
            format!(
                r#"{{"id": {id}, "name": "v{id}", "created_at": "2026-01-{day:02}T00:00:00Z"}}"#
            )
        })
        .collect();
    let next = r#"<https://api.github.com/orgs/acme/packages/container/app/versions?per_page=100&page=2>; rel="next""#;
    let mut headers = vec![("ETag", etag)];
    if more {
        headers.push(("Link", next));
    }
    response(200, &headers, format!("[{}]", versions.join(",")))
}

#[test]
fn a_github_package_s_versions_are_read_back_where_they_are_said_to_be_newest_first() {
    let versions = || {
        let owner = Api::github().organization("acme").unwrap();
        owner.package_versions("container", "app").unwrap()
    };
    let cursor = || {
        Cursor::new(
            Validators::given(Some("\"1\""), None),
            Some("2026-01-02T00:00:00Z".parse().unwrap()),
            vec!["2".to_owned()],
        )
    };
    let found = |list: List<Package>, answers: Vec<Response>| {
        let mut poll = list.read_back(cursor(), 4);
        let ran = driven(&mut poll, &mut answers.into_iter());
        let polled = ran.came.unwrap().unwrap().unwrap();
        let ids: Vec<u64> = polled.items().iter().map(Package::id).collect();
        (ran.sent, ids, polled.cut())
    };
    // The page that reaches what was read ends the poll.
    let (sent, ids, cut) = found(
        versions().newest_first(),
        vec![published("\"2\"", true, &[(3, 3), (2, 2)])],
    );
    assert_eq!((sent.len(), ids, cut), (1, vec![3], false));
    let asked = sent[0].headers.get("if-none-match").unwrap();
    assert_eq!(asked.expose().as_str(), "\"1\"");
    // A page of new versions alone is read past.
    let (sent, ids, _) = found(
        versions().newest_first(),
        vec![
            published("\"2\"", true, &[(5, 5), (4, 4)]),
            published("\"3\"", false, &[(3, 3), (2, 2), (1, 1)]),
        ],
    );
    assert_eq!((sent.len(), ids), (2, vec![5, 4, 3]));
    // Not said, the listing is read whole and asked with no validators.
    let (sent, ids, _) = found(
        versions(),
        vec![
            published("\"2\"", true, &[(3, 3), (2, 2)]),
            published("\"3\"", false, &[(4, 4)]),
        ],
    );
    assert_eq!((sent.len(), ids), (2, vec![3, 4]));
    assert!(sent[0].headers.get("if-none-match").is_none());
}
