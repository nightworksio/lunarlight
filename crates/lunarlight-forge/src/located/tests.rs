use super::*;
use crate::api::Api;
use crate::error::Kind;
use crate::testing::{asked, shown};
use lunarlight_http::Flow;

#[test]
fn an_owner_s_open_pulls_are_asked_where_each_forge_lists_them() {
    let url = |owner: Result<Owner, Error>| shown(&owner.unwrap().open_pulls().unwrap().start()).0;
    assert_eq!(
        url(Api::github().organization("acme")),
        "https://api.github.com/search/issues?q=is%3Apr+is%3Aopen+org%3Aacme&sort=updated&order=desc&per_page=100"
    );
    assert_eq!(
        url(Api::github().user("ana")),
        "https://api.github.com/search/issues?q=is%3Apr+is%3Aopen+user%3Aana&sort=updated&order=desc&per_page=100"
    );
    assert_eq!(
        url(Api::gitlab().organization("acme/sub")),
        "https://gitlab.com/api/v4/groups/acme%2Fsub/merge_requests?state=opened&scope=all&order_by=updated_at&sort=desc&per_page=100"
    );
    assert_eq!(
        url(Api::codeberg().organization("acme")),
        "https://codeberg.org/api/v1/repos/issues/search?type=pulls&state=open&owner=acme&limit=50"
    );
    let user = Api::gitlab().user("ana").unwrap();
    assert_eq!(user.open_pulls().unwrap_err().reason(), Kind::Unsupported);
}

/// A pull request as GitHub's search and Forgejo's issue search list one.
const FOUND: &str = r#"{"number": 5, "title": "t", "body": null, "state": "open",
  "html_url": "u", "node_id": "PR_kw", "user": {"login": "ana", "id": 11},
  "created_at": "2026-01-01T00:00:00Z", "updated_at": "2026-01-02T00:00:00Z",
  "draft": false, "author_association": "MEMBER",
  "pull_request": {"draft": true}"#;

#[test]
fn github_s_search_says_each_repository_by_its_url_and_counts_what_it_found() {
    let body = format!(
        r#"{{"total_count": 1200, "incomplete_results": false, "items": [
          {FOUND}, "repository_url": "https://api.github.com/repos/acme/app"}},
          {FOUND}, "repository_url": "https://api.github.com/repos/acme/"}},
          {FOUND}, "repository_url": "https://api.github.com/repos/acme/app/x"}},
          {FOUND}, "repository_url": "https://api.github.com/acme/app"}},
          {{"number": 6, "title": "an issue", "state": "open", "html_url": "u",
            "created_at": "2026-01-01T00:00:00Z", "repository_url": "x"}}]}}"#
    );
    let read = searched(Forge::GitHub, "acme", body.as_bytes()).unwrap();
    let items = read.items;
    assert_eq!((items.len(), read.listed), (4, 5));
    let owner = Api::github().organization("acme").unwrap();
    let (_, found) = asked(owner.open_pulls().unwrap(), &[(200, &body)]);
    let found = found.unwrap().unwrap();
    assert_eq!((found.total(), found.whole()), (Some(1200), false));
    let located = &items[0];
    assert_eq!(located.repository(), Some("acme/app"));
    assert_eq!(located.repository_id(), None);
    assert_eq!(located.item().number(), 5);
    assert!(located.item().draft());
    assert_eq!(located.item().node_id(), Some("PR_kw"));
    assert_eq!(located.item().association(), Some("MEMBER"));
    for unnamed in &items[1..] {
        assert_eq!(unnamed.repository(), None);
    }
    assert_eq!(items[1].clone().into_item().number(), 5);
    let unsaid = searched(Forge::GitHub, "acme", br#"{"items": []}"#).unwrap();
    assert_eq!((unsaid.items.len(), unsaid.listed), (0, 0));
    assert_eq!(
        searched(Forge::GitHub, "acme", b"[]")
            .err()
            .map(|e| e.reason()),
        Some(Kind::Malformed)
    );
}

#[test]
fn a_pull_request_github_s_search_finds_in_another_owner_s_repository_is_left_out() {
    let body = format!(
        r#"{{"total_count": 3, "items": [
          {FOUND}, "repository_url": "https://api.github.com/repos/Acme/app"}},
          {FOUND}, "repository_url": "https://api.github.com/repos/victim/app"}},
          {FOUND}, "repository_url": "https://api.github.com/repos/acme-labs/app"}}]}}"#
    );
    let owner = Api::github().organization("acme").unwrap();
    let (_, found) = asked(owner.open_pulls().unwrap(), &[(200, &body)]);
    let found = found.unwrap().unwrap();
    let paths: Vec<_> = found.items().iter().map(Located::repository).collect();
    assert_eq!(paths, [Some("Acme/app")]);
    assert_eq!((found.total(), found.whole()), (Some(3), true));
}

#[test]
fn forgejo_s_search_names_each_repository_and_gitlab_its_reference() {
    let body = format!(
        r#"[{FOUND}, "repository": {{"id": 9, "full_name": "acme/app"}}}},
           {FOUND}, "repository": {{"id": null}}}},
           {FOUND}}}]"#
    );
    let (items, listed) = page(Forge::Forgejo, body.as_bytes()).unwrap();
    assert_eq!((items.len(), listed), (3, 3));
    assert_eq!(
        (items[0].repository(), items[0].repository_id()),
        (Some("acme/app"), Some(9))
    );
    assert_eq!(
        (items[1].repository(), items[1].repository_id()),
        (None, None)
    );
    assert_eq!(items[2].repository(), None);
    let gitlab = r#"[
      {"iid": 5, "title": "t", "web_url": "u", "state": "opened", "created_at": "2026-01-01T00:00:00Z",
       "project_id": 70, "references": {"full": "acme/sub/app!5"}},
      {"iid": 6, "title": "t", "web_url": "u", "state": "opened", "created_at": "2026-01-01T00:00:00Z",
       "references": {"full": "no reference"}},
      {"iid": 7, "title": "t", "web_url": "u", "state": "opened", "created_at": "2026-01-01T00:00:00Z"}
    ]"#;
    let (items, listed) = page(Forge::GitLab, gitlab.as_bytes()).unwrap();
    assert_eq!(listed, 3);
    let read: Vec<_> = items
        .iter()
        .map(|item| {
            (
                item.repository(),
                item.repository_id(),
                item.item().number(),
            )
        })
        .collect();
    assert_eq!(
        read,
        [
            (Some("acme/sub/app"), Some(70), 5),
            (None, None, 6),
            (None, None, 7)
        ]
    );
    let late =
        r#"[{"iid": 5, "title": "t", "web_url": "u", "state": "opened", "created_at": "then"}]"#;
    assert_eq!(
        page(Forge::GitLab, late.as_bytes())
            .err()
            .map(|e| e.reason()),
        Some(Kind::Malformed)
    );
}

#[test]
fn a_listing_of_open_pulls_says_its_total() {
    let owner = Api::github().organization("acme").unwrap();
    let body = format!(
        r#"{{"total_count": 1, "items": [{FOUND}, "repository_url": "https://api.github.com/repos/acme/app"}}]}}"#
    );
    let (_, found) = asked(owner.open_pulls().unwrap(), &[(200, &body)]);
    let listed = found.unwrap().unwrap();
    assert_eq!((listed.items().len(), listed.total()), (1, Some(1)));
}
