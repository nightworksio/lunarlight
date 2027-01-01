use lunarlight_http::{Flow, Step, Validators};
use lunarlight_testkit::exchange::response;
use serde_json::Value;

use super::*;
use crate::api::{Api, Limits};
use crate::error::Kind;
use crate::relisted::Relisted;
use crate::testing::{asked, first, shown};

/// A page of GitHub's repositories holding `nodes`, ending at `cursor`
/// where there is a next.
fn hub_page(nodes: &[Value], cursor: Option<&str>) -> String {
    json!({"data": {"owner": {"repositories": {
        "nodes": nodes,
        "pageInfo": {"hasNextPage": cursor.is_some(), "endCursor": cursor},
    }}}})
    .to_string()
}

/// A repository as GitHub's GraphQL API describes one.
fn hub_node(id: u64, name: &str) -> Value {
    json!({
        "databaseId": id, "name": name, "nameWithOwner": format!("acme/{name}"),
        "description": "The app", "url": format!("https://github.com/acme/{name}"),
        "visibility": "PUBLIC", "isArchived": false, "isFork": false,
        "defaultBranchRef": {"name": "main"},
        "repositoryTopics": {"nodes": [{"topic": {"name": "rust"}}, {"topic": {"name": "web"}}]},
        "createdAt": "2026-01-01T00:00:00Z", "updatedAt": "2026-01-02T00:00:00Z",
    })
}

/// A project as GitLab's GraphQL API describes one.
fn lab_node(id: &str, path: &str) -> Value {
    json!({
        "id": id, "path": path, "fullPath": format!("group/{path}"), "description": "",
        "webUrl": format!("https://gitlab.com/group/{path}"), "visibility": "internal",
        "archived": true, "forkedFrom": {"id": "gid://gitlab/Project/1"},
        "repository": {"rootRef": "trunk"}, "topics": ["ops"],
        "createdAt": "2026-01-01T00:00:00Z", "updatedAt": null,
    })
}

#[test]
fn github_and_gitlab_ask_each_page_in_one_query() {
    let organization = Api::github().organization("acme").unwrap();
    let (url, body) = shown(&first(organization.repositories()));
    assert_eq!(url, "https://api.github.com/graphql");
    assert_eq!(
        body,
        json!({"query": GITHUB_QUERY, "variables": {
            "login": "acme", "first": 100, "after": null,
            "order": {"field": "NAME", "direction": "ASC"},
        }})
    );
    let user = Api::github().user("octo").unwrap();
    assert_eq!(
        shown(&first(user.repositories())).1["variables"]["login"],
        "octo"
    );
    let group = Api::gitlab().organization("group/sub").unwrap();
    let (url, body) = shown(&first(group.repositories()));
    assert_eq!(url, "https://gitlab.com/api/graphql");
    assert_eq!(
        body,
        json!({"query": GITLAB_QUERY, "variables": {
            "login": "group/sub", "first": 100, "after": null, "subgroups": false, "sort": null,
        }})
    );
    let deep = shown(&first(group.repositories().with_subgroups())).1;
    assert_eq!(deep["variables"]["subgroups"], true);
    // GitHub's owners hold no other owner, and its query names no subgroups.
    let flat = shown(&first(organization.repositories().with_subgroups())).1;
    assert_eq!(flat["variables"].get("subgroups"), None);
    let forgejo = Api::codeberg().user("ana").unwrap();
    assert_eq!(
        shown(&first(forgejo.repositories().with_subgroups())).0,
        "https://codeberg.org/api/v1/users/ana/repos?limit=50"
    );
}

#[test]
fn github_s_repositories_are_read_page_by_page_by_their_cursor() {
    let mut second = hub_node(2, "tool");
    second["description"] = Value::Null;
    second["visibility"] = json!("INTERNAL");
    second["isArchived"] = json!(true);
    second["isFork"] = json!(true);
    second["defaultBranchRef"] = Value::Null;
    second["repositoryTopics"] = json!({"nodes": []});
    let mut third = hub_node(3, "secret");
    third["visibility"] = json!("SECRET");
    third["description"] = json!("");
    let organization = Api::github().organization("acme").unwrap();
    let (urls, found) = asked(
        organization.repositories(),
        &[
            (200, &hub_page(&[hub_node(1, "app")], Some("MQ"))),
            (200, &hub_page(&[second, third], None)),
        ],
    );
    assert_eq!(urls.len(), 2);
    let listed = found.unwrap().unwrap();
    assert!(listed.whole());
    let [app, tool, secret] = listed.items() else {
        panic!("three repositories are found");
    };
    assert_eq!((app.id(), app.name(), app.path()), (1, "app", "acme/app"));
    assert_eq!(app.description(), Some("The app"));
    assert_eq!(app.url(), "https://github.com/acme/app");
    assert_eq!(app.visibility(), Visibility::Public);
    assert!(!app.archived() && !app.fork());
    assert_eq!(app.default_branch(), Some("main"));
    assert_eq!(app.topics(), ["rust", "web"]);
    assert_eq!(
        app.created().map(|at| at.to_string()).as_deref(),
        Some("2026-01-01T00:00:00Z")
    );
    assert_eq!(
        app.updated().map(|at| at.to_string()).as_deref(),
        Some("2026-01-02T00:00:00Z")
    );
    assert_eq!(tool.visibility(), Visibility::Internal);
    assert!(tool.archived() && tool.fork());
    assert_eq!((tool.description(), tool.default_branch()), (None, None));
    assert_eq!(tool.topics(), [] as [&str; 0]);
    // A visibility no forge names yet is read as the least open.
    assert_eq!(secret.visibility(), Visibility::Private);
    assert_eq!(secret.description(), None);
    let mut flow = organization.repositories();
    flow.start();
    let page = hub_page(&[hub_node(1, "app")], Some("MQ"));
    let Step::Send(next) = flow.answer(response(200, &[], &page)).unwrap() else {
        panic!("the next page is not asked");
    };
    assert_eq!(shown(&next).1["variables"]["after"], "MQ");
}

#[test]
fn gitlab_s_projects_are_read_as_repositories() {
    let mut bare = lab_node("gid://gitlab/Project/8", "bare");
    for field in [
        "description",
        "visibility",
        "archived",
        "forkedFrom",
        "repository",
        "topics",
    ] {
        bare[field] = Value::Null;
    }
    bare["createdAt"] = Value::Null;
    let body = json!({"data": {"owner": {"repositories": {
        "nodes": [lab_node("gid://gitlab/Project/7", "app"), bare],
        "pageInfo": {"hasNextPage": false, "endCursor": null},
    }}}})
    .to_string();
    let group = Api::gitlab().organization("group").unwrap();
    let (_, found) = asked(group.repositories(), &[(200, &body)]);
    let listed = found.unwrap().unwrap();
    let [app, bare] = listed.items() else {
        panic!("two projects are found");
    };
    assert_eq!((app.id(), app.name(), app.path()), (7, "app", "group/app"));
    assert_eq!(app.url(), "https://gitlab.com/group/app");
    assert_eq!(app.visibility(), Visibility::Internal);
    assert!(app.archived() && app.fork());
    assert_eq!(app.description(), None);
    assert_eq!(app.default_branch(), Some("trunk"));
    assert_eq!(app.topics(), ["ops"]);
    assert_eq!(app.updated(), None);
    assert_eq!(bare.visibility(), Visibility::Private);
    assert!(!bare.archived() && !bare.fork());
    assert_eq!((bare.default_branch(), bare.created()), (None, None));
    assert_eq!(bare.topics(), [] as [&str; 0]);
}

#[test]
fn forgejo_lists_an_owner_s_repositories_through_its_rest_api() {
    let body = json!([
        {"id": 5, "name": "app", "full_name": "ana/app", "description": "", "html_url":
         "https://codeberg.org/ana/app", "private": false, "internal": false, "archived": false,
         "fork": true, "default_branch": "main", "topics": ["x"],
         "created_at": "2026-01-01T00:00:00Z", "updated_at": "2026-01-02T00:00:00Z"},
        {"id": 6, "name": "inner", "full_name": "ana/inner", "html_url":
         "https://codeberg.org/ana/inner", "private": false, "internal": true,
         "default_branch": "", "topics": null},
        {"id": 7, "name": "own", "full_name": "ana/own", "html_url":
         "https://codeberg.org/ana/own", "archived": true},
    ])
    .to_string();
    let owner = Api::codeberg().organization("ana").unwrap();
    let (urls, found) = asked(owner.repositories(), &[(200, &body), (200, "[]")]);
    assert_eq!(
        urls,
        [
            "GET https://codeberg.org/api/v1/orgs/ana/repos?limit=50",
            "GET https://codeberg.org/api/v1/orgs/ana/repos?limit=50&page=2",
        ]
    );
    let listed = found.unwrap().unwrap();
    let [app, inner, own] = listed.items() else {
        panic!("three repositories are found");
    };
    assert_eq!(
        (app.id(), app.path(), app.description()),
        (5, "ana/app", None)
    );
    assert_eq!(app.visibility(), Visibility::Public);
    assert!(app.fork() && !app.archived());
    assert_eq!(app.topics(), ["x"]);
    assert_eq!(inner.visibility(), Visibility::Internal);
    assert_eq!(inner.default_branch(), None);
    assert_eq!(inner.topics(), [] as [&str; 0]);
    assert_eq!(own.visibility(), Visibility::Private);
    assert!(own.archived());
}

#[test]
fn an_owner_not_there_lists_nothing_and_a_page_not_as_described_is_refused() {
    let github = Api::github().organization("acme").unwrap();
    for body in [
        r#"{"data": {"owner": null}}"#,
        r#"{"data": {"owner": {"repositories": null}}}"#,
        r#"{"data": null}"#,
    ] {
        let (_, found) = asked(github.repositories(), &[(200, body)]);
        assert!(found.unwrap().is_none(), "{body}");
    }
    let refused = |forge: &Owner, node: Value| {
        let body = json!({"data": {"owner": {"repositories": {
            "nodes": [node], "pageInfo": {"hasNextPage": false},
        }}}})
        .to_string();
        asked(forge.repositories(), &[(200, &body)])
            .1
            .unwrap_err()
            .reason()
    };
    for (field, value) in [
        ("databaseId", Value::Null),
        ("databaseId", json!(9_007_199_254_740_992_u64)),
        ("url", Value::Null),
        ("isFork", Value::Null),
        ("createdAt", json!("then")),
    ] {
        let mut node = hub_node(1, "app");
        node[field] = value;
        assert_eq!(refused(&github, node), Kind::Malformed, "{field}");
    }
    let gitlab = Api::gitlab().organization("group").unwrap();
    for (field, value) in [
        ("id", json!("gid://gitlab/Group/1")),
        ("webUrl", Value::Null),
        ("updatedAt", json!("then")),
    ] {
        let mut node = lab_node("gid://gitlab/Project/1", "app");
        node[field] = value;
        assert_eq!(refused(&gitlab, node), Kind::Malformed, "{field}");
    }
    let uncursored = json!({"data": {"owner": {"repositories": {
        "nodes": [], "pageInfo": {"hasNextPage": true, "endCursor": null},
    }}}})
    .to_string();
    let (_, found) = asked(github.repositories(), &[(200, &uncursored)]);
    assert_eq!(found.unwrap_err().reason(), Kind::Malformed);
    let forgejo = Api::codeberg().user("ana").unwrap();
    let (_, found) = asked(forgejo.repositories(), &[(200, r#"[{"id": 1}]"#)]);
    assert_eq!(found.unwrap_err().reason(), Kind::Malformed);
}

#[test]
fn a_page_is_asked_for_as_many_as_the_limits_say() {
    let api = Api::github().limits(Limits::default().page(7));
    let variables = shown(&first(api.user("octo").unwrap().repositories())).1;
    assert_eq!(variables["variables"]["first"], 7);
    assert_eq!(
        Visibility::ALL.map(Visibility::name),
        ["public", "internal", "private"]
    );
    for (said, read) in [
        ("public", Visibility::Public),
        ("PUBLIC", Visibility::Public),
        ("Internal", Visibility::Internal),
        ("private", Visibility::Private),
        ("", Visibility::Private),
    ] {
        assert_eq!(Visibility::named(said), read, "{said}");
    }
    assert_eq!(Visibility::flagged(None, false), Visibility::Private);
    assert_eq!(Visibility::flagged(Some(true), true), Visibility::Private);
}

#[test]
fn each_forge_lists_in_the_orders_it_has() {
    let github = Api::github().organization("acme").unwrap();
    for (order, field, direction) in [
        (RepositoryOrder::ByName, "NAME", "ASC"),
        (RepositoryOrder::ByCreation, "CREATED_AT", "ASC"),
        (RepositoryOrder::Pushed, "PUSHED_AT", "DESC"),
    ] {
        let listed = github.repositories().ordered(order).unwrap();
        assert_eq!(
            shown(&first(listed)).1["variables"]["order"],
            json!({"field": field, "direction": direction})
        );
    }
    let gitlab = Api::gitlab().organization("group").unwrap();
    for (order, sort) in [
        (RepositoryOrder::ByName, "FULL_PATH_ASC"),
        (RepositoryOrder::Pushed, "ACTIVITY_DESC"),
    ] {
        let listed = gitlab.repositories().ordered(order).unwrap();
        assert_eq!(shown(&first(listed)).1["variables"]["sort"], sort);
    }
    let unordered = gitlab.repositories().ordered(RepositoryOrder::ByCreation);
    assert_eq!(unordered.unwrap_err().reason(), Kind::Unsupported);
    let forgejo = Api::codeberg().organization("ana").unwrap();
    let listed = forgejo
        .repositories()
        .ordered(RepositoryOrder::ByCreation)
        .unwrap();
    assert_eq!(
        shown(&first(listed)).0,
        "https://codeberg.org/api/v1/orgs/ana/repos?limit=50"
    );
    for order in [RepositoryOrder::ByName, RepositoryOrder::Pushed] {
        let refused = forgejo.repositories().ordered(order).unwrap_err();
        assert_eq!(refused.reason(), Kind::Unsupported);
    }
    let names: Vec<&str> = RepositoryOrder::ALL
        .iter()
        .map(|order| order.name())
        .collect();
    assert_eq!(names, ["by_name", "by_creation", "pushed"]);
}

#[test]
fn a_repository_says_whether_it_is_a_template_its_language_and_its_last_push() {
    let mut node = hub_node(1, "app");
    node["isTemplate"] = json!(true);
    node["primaryLanguage"] = json!({"name": "Rust"});
    node["pushedAt"] = json!("2026-01-03T00:00:00Z");
    let organization = Api::github().organization("acme").unwrap();
    let (_, found) = asked(
        organization.repositories(),
        &[(200, &hub_page(&[node, hub_node(2, "plain")], None))],
    );
    let found = found.unwrap().unwrap();
    let [app, plain] = found.items() else {
        panic!("two repositories are found");
    };
    assert!(app.template() && !plain.template());
    assert_eq!((app.language(), plain.language()), (Some("Rust"), None));
    assert_eq!(
        app.pushed().map(|at| at.to_string()).as_deref(),
        Some("2026-01-03T00:00:00Z")
    );
    assert_eq!(plain.pushed(), None);
    let mut project = lab_node("gid://gitlab/Project/9", "ops");
    project["lastActivityAt"] = json!("2026-01-04T00:00:00Z");
    let body = json!({"data": {"owner": {"repositories": {
        "nodes": [project],
        "pageInfo": {"hasNextPage": false, "endCursor": null},
    }}}})
    .to_string();
    let group = Api::gitlab().organization("group").unwrap();
    let (_, found) = asked(group.repositories(), &[(200, &body)]);
    let found = found.unwrap().unwrap();
    let ops = &found.items()[0];
    assert!(!ops.template());
    assert_eq!(ops.language(), None);
    assert_eq!(
        ops.pushed().map(|at| at.to_string()).as_deref(),
        Some("2026-01-04T00:00:00Z")
    );
    let body = json!([
        {"id": 5, "name": "app", "full_name": "ana/app", "html_url": "https://codeberg.org/ana/app",
         "template": true, "language": "Go"},
        {"id": 6, "name": "b", "full_name": "ana/b", "html_url": "https://codeberg.org/ana/b",
         "template": false, "language": ""},
    ])
    .to_string();
    let owner = Api::codeberg().organization("ana").unwrap();
    let (_, found) = asked(owner.repositories(), &[(200, &body), (200, "[]")]);
    let found = found.unwrap().unwrap();
    let [app, b] = found.items() else {
        panic!("two repositories are found");
    };
    assert!(app.template() && !b.template());
    assert_eq!((app.language(), b.language()), (Some("Go"), None));
    assert_eq!(app.pushed(), None);
}

#[test]
fn a_repository_says_its_custom_properties_where_its_listing_does() {
    let body = |more: &str| {
        format!(r#"[{{"id": 1, "name": "app", "full_name": "acme/app", "html_url": "u"{more}}}]"#)
    };
    let read = |more| listed(Forge::GitHub, body(more).as_bytes()).unwrap().0;
    let set =
        read(r#", "custom_properties": {"team": "core", "langs": ["rust", "ts"], "unset": null}"#);
    let expected = [
        ("langs".to_owned(), vec!["rust".to_owned(), "ts".to_owned()]),
        ("team".to_owned(), vec!["core".to_owned()]),
    ];
    assert_eq!(set[0].properties(), Some(&expected[..]));
    let none = read(r#", "custom_properties": {}"#);
    assert_eq!(none[0].properties(), Some(&[][..]));
    assert_eq!(read("")[0].properties(), None);
    let refused = body(r#", "custom_properties": {"team": 1}"#);
    let error = listed(Forge::GitHub, refused.as_bytes()).unwrap_err();
    assert_eq!(error.reason(), Kind::Malformed);
}

#[test]
fn a_github_organization_lists_its_repositories_custom_properties() {
    let organization = Api::github().organization("acme").unwrap();
    let body = json!([
        {"repository_id": 1, "repository_name": "app", "repository_full_name": "acme/app",
         "properties": [
            {"property_name": "tier", "value": "gold"},
            {"property_name": "teams", "value": ["core", "ops"]},
            {"property_name": "unset", "value": null},
         ]},
    ])
    .to_string();
    let (urls, found) = asked(organization.custom_properties().unwrap(), &[(200, &body)]);
    assert_eq!(
        urls,
        ["GET https://api.github.com/orgs/acme/properties/values?per_page=100"]
    );
    let found = found.unwrap().unwrap();
    let app = &found.items()[0];
    assert_eq!((app.id(), app.name(), app.path()), (1, "app", "acme/app"));
    assert_eq!(
        app.properties(),
        [
            ("tier".to_owned(), vec!["gold".to_owned()]),
            (
                "teams".to_owned(),
                vec!["core".to_owned(), "ops".to_owned()]
            ),
            ("unset".to_owned(), Vec::new()),
        ]
    );
    let refused = properties(Forge::GitHub, br#"[{"repository_id": 1}]"#);
    assert_eq!(refused.unwrap_err().reason(), Kind::Malformed);
    let refused = properties(
        Forge::GitHub,
        br#"[{"repository_id": 1, "repository_name": "a", "repository_full_name": "o/a",
             "properties": [{"property_name": "n", "value": 3}]}]"#,
    );
    assert_eq!(refused.unwrap_err().reason(), Kind::Malformed);
    for owner in [
        Api::github().user("octo").unwrap(),
        Api::gitlab().organization("g").unwrap(),
        Api::codeberg().organization("a").unwrap(),
    ] {
        assert_eq!(
            owner.custom_properties().unwrap_err().reason(),
            Kind::Unsupported
        );
    }
}

#[test]
fn forgejo_s_repositories_are_asked_again_by_each_page_s_validators() {
    let owner = Api::codeberg().organization("ana").unwrap();
    let given = vec![Validators::given(Some("\"1\""), None)];
    let mut flow = owner.repositories().relisted(given.clone()).unwrap();
    let first = flow.start();
    assert_eq!(
        first.url.expose().as_str(),
        "https://codeberg.org/api/v1/orgs/ana/repos?limit=50"
    );
    let condition = first.headers.get("If-None-Match");
    assert_eq!(
        condition.map(|value| value.expose().to_string()).as_deref(),
        Some("\"1\"")
    );
    let Step::Send(next) = flow.answer(response(304, &[], "")).unwrap() else {
        panic!("a page past the validators is asked");
    };
    assert!(next.url.expose().ends_with("&page=2"));
    let Step::Done(found) = flow.answer(response(200, &[], "[]")).unwrap() else {
        panic!("an empty page ends the listing");
    };
    assert!(matches!(found, Some(Relisted::Unchanged)));
    for graphed in [
        Api::github().organization("acme").unwrap(),
        Api::gitlab().organization("group").unwrap(),
    ] {
        let refused = graphed.repositories().relisted(given.clone()).unwrap_err();
        assert_eq!(refused.reason(), Kind::Unsupported);
    }
}
