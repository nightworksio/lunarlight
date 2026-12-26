use serde_json::{Value, json};

use super::*;
use crate::Visibility;

fn bytes(body: &Value) -> Vec<u8> {
    body.to_string().into_bytes()
}

#[test]
fn a_reference_made_is_named_as_each_forge_writes_it() {
    let read = |forge: Forge, reference: &str, said: &str| {
        let body = json!({
            "ref": reference, "ref_type": said,
            "repository": { "id": 7, "full_name": "acme/app" },
        });
        create(forge, &bytes(&body)).unwrap()
    };
    // GitHub writes the name alone, and Forgejo the reference in full.
    let tag = read(Forge::GitHub, "v1.0.0", "tag");
    assert_eq!((tag.tag(), tag.branch()), (Some("v1.0.0"), None));
    assert_eq!(tag.said(), "tag");
    assert_eq!((tag.repository(), tag.source().id()), ("acme/app", Some(7)));
    let tag = read(Forge::Forgejo, "refs/tags/v1.0.0", "tag");
    assert_eq!((tag.tag(), tag.branch()), (Some("v1.0.0"), None));
    let branch = read(Forge::GitHub, "feature/x", "branch");
    assert_eq!((branch.tag(), branch.branch()), (None, Some("feature/x")));
    let branch = read(Forge::Forgejo, "refs/heads/feature/x", "branch");
    assert_eq!((branch.tag(), branch.branch()), (None, Some("feature/x")));
    // A branch may be named as a tag's reference is, and the other way.
    let odd = read(Forge::GitHub, "refs/tags/x", "branch");
    assert_eq!(odd.branch(), Some("refs/tags/x"));
    let other = read(Forge::GitHub, "x", "repository");
    assert_eq!((other.tag(), other.branch()), (None, None));
    assert_eq!(other.said(), "repository");
    let unnamed = json!({ "ref": "x", "ref_type": "tag" });
    let refused = create(Forge::GitHub, &bytes(&unnamed)).unwrap_err();
    assert_eq!(refused.reason(), Kind::Malformed);
}

#[test]
fn a_package_is_read_under_the_name_of_its_event() {
    let package = json!({
        "name": "app", "package_type": "container", "html_url": "https://h/app",
        "package_version": { "version": "sha256:abc" },
    });
    for under in ["package", "registry_package"] {
        let mut body = json!({
            "action": "published", "repository": { "id": 7, "full_name": "acme/app" },
        });
        body[under] = package.clone();
        let event = super::package(Forge::GitHub, &bytes(&body)).unwrap();
        assert_eq!((event.name(), event.kind()), ("app", "container"));
        assert_eq!(event.version(), Some("sha256:abc"));
        assert_eq!(event.url(), Some("https://h/app"));
        assert_eq!(event.said(), "published");
        assert_eq!(event.source().and_then(RepositoryInfo::id), Some(7));
    }
    let bare = json!({
        "action": "updated",
        "package": { "name": "app", "package_type": "npm", "package_version": null },
    });
    let event = super::package(Forge::GitHub, &bytes(&bare)).unwrap();
    assert_eq!((event.source(), event.version()), (None, None));
    assert_eq!(event.url(), None);
    let without = json!({ "action": "published" });
    let refused = super::package(Forge::GitHub, &bytes(&without)).unwrap_err();
    assert_eq!(refused.reason(), Kind::Malformed);
}

#[test]
fn forgejo_names_the_repository_in_the_package() {
    let body = json!({
        "action": "created", "repository": null,
        "package": {
            "id": 8, "type": "cargo", "name": "app", "version": "0.1.0",
            "html_url": "https://c/app",
            "repository": { "id": 5, "full_name": "acme/app", "private": false },
        },
    });
    let event = package(Forge::Forgejo, &bytes(&body)).unwrap();
    assert_eq!((event.name(), event.kind()), ("app", "cargo"));
    assert_eq!((event.version(), event.said()), (Some("0.1.0"), "created"));
    assert_eq!(event.url(), Some("https://c/app"));
    let source = event.source().unwrap();
    assert_eq!(
        (source.path(), source.visibility()),
        ("acme/app", Some(Visibility::Public))
    );
}

#[test]
fn a_repository_is_read_as_it_is_after_the_event() {
    let body = json!({
        "action": "renamed", "changes": {},
        "repository": { "id": 7, "full_name": "acme/new", "archived": true },
    });
    let event = repository(Forge::GitHub, &bytes(&body)).unwrap();
    assert_eq!((event.repository(), event.said()), ("acme/new", "renamed"));
    assert_eq!(event.source().archived(), Some(true));
}

#[test]
fn an_installation_names_the_repositories_it_was_given_and_lost() {
    let body = json!({
        "action": "added",
        "installation": { "id": 4, "account": { "login": "acme", "id": 1 } },
        "repositories_added": [{ "id": 7, "name": "app", "full_name": "acme/app", "private": true }],
        "repositories_removed": [{ "id": 8, "name": "old", "full_name": "acme/old", "private": false }],
    });
    let event = installed(&bytes(&body)).unwrap();
    assert_eq!((event.installation().id(), event.said()), (4, "added"));
    let paths = |named: &[RepositoryInfo]| -> Vec<String> {
        named.iter().map(|one| one.path().to_owned()).collect()
    };
    assert_eq!(paths(event.added()), ["acme/app"]);
    assert_eq!(paths(event.removed()), ["acme/old"]);
    assert_eq!(event.added()[0].visibility(), Some(Visibility::Private));
    let bare = json!({ "action": "removed", "installation": { "id": 4 } });
    let event = installed(&bytes(&bare)).unwrap();
    assert_eq!(event.added(), []);
    assert_eq!(event.removed(), []);
    let nobody = json!({
        "action": "added", "installation": { "id": 4, "account": { "id": 42 } },
    });
    let refused = installed(&bytes(&nobody)).unwrap_err();
    assert_eq!(refused.reason(), Kind::Malformed);
}
