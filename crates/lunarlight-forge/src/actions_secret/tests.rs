use serde_json::json;

use super::*;
use crate::api::Api;
use crate::testing::{answered, asked, first, shown};

fn github() -> Repository {
    Api::github().repository("a/b").unwrap()
}

fn gitlab() -> Repository {
    Api::gitlab().repository("g/p").unwrap()
}

fn forgejo() -> Repository {
    Api::codeberg().repository("a/b").unwrap()
}

fn value() -> Secret<String> {
    Secret::new("https://chat.example/hook/T0K3N".to_owned())
}

#[test]
fn the_key_a_github_secret_is_sealed_to_is_read() {
    assert_eq!(
        first(github().secret_key().unwrap()).url.expose().as_str(),
        "https://api.github.com/repos/a/b/actions/secrets/public-key"
    );
    let key = STANDARD.encode([7; 32]);
    let body = json!({ "key_id": "568250167242549743", "key": key }).to_string();
    let read = answered(github().secret_key().unwrap(), 200, &body);
    let read = read.unwrap().unwrap();
    assert_eq!(read.key_id(), "568250167242549743");
    assert_eq!(read.key(), &BoxPublicKey::from([7; 32]));
    for refused in [
        json!({ "key_id": "1", "key": STANDARD.encode([7; 31]) }).to_string(),
        json!({ "key_id": "1", "key": "not base64!" }).to_string(),
        json!({ "key": STANDARD.encode([7; 32]) }).to_string(),
    ] {
        let error = answered(github().secret_key().unwrap(), 200, &refused).unwrap_err();
        assert_eq!(error.reason(), Kind::Malformed, "{refused}");
    }
    for repository in [gitlab(), forgejo()] {
        assert_eq!(
            repository.secret_key().unwrap_err().reason(),
            Kind::Unsupported
        );
        assert_eq!(
            repository.secret("A").unwrap_err().reason(),
            Kind::Unsupported
        );
        assert_eq!(
            repository
                .put_sealed_secret("A", "1", b"x")
                .unwrap_err()
                .reason(),
            Kind::Unsupported
        );
    }
}

#[test]
fn a_secret_is_read_by_its_name_and_never_its_value() {
    assert_eq!(
        first(github().secret("HOOK URL").unwrap())
            .url
            .expose()
            .as_str(),
        "https://api.github.com/repos/a/b/actions/secrets/HOOK%20URL"
    );
    let read = answered(
        github().secret("HOOK").unwrap(),
        200,
        r#"{"name": "HOOK", "created_at": "2026-01-01T00:00:00Z", "updated_at": "2026-02-01T00:00:00Z"}"#,
    );
    let read = read.unwrap().unwrap();
    assert_eq!(read.name(), "HOOK");
    assert_eq!(
        read.created().map(|at| at.to_string()).as_deref(),
        Some("2026-01-01T00:00:00Z")
    );
    assert_eq!(
        read.updated().map(|at| at.to_string()).as_deref(),
        Some("2026-02-01T00:00:00Z")
    );
    assert_eq!(
        answered(github().secret("GONE").unwrap(), 404, "{}").unwrap(),
        None
    );
    assert_eq!(github().secret("..").unwrap_err().reason(), Kind::BadName);
    let refused = answered(
        github().secret("A").unwrap(),
        200,
        r#"{"name": "A", "created_at": "then"}"#,
    );
    assert_eq!(refused.unwrap_err().reason(), Kind::Malformed);
}

#[test]
fn secrets_are_listed_on_github_and_forgejo() {
    let (urls, found) = asked(
        github().secrets().unwrap(),
        &[(
            200,
            r#"{"total_count": 1, "secrets": [{"name": "A", "created_at": "2026-01-01T00:00:00Z"}]}"#,
        )],
    );
    assert_eq!(
        urls,
        ["GET https://api.github.com/repos/a/b/actions/secrets?per_page=100"]
    );
    assert_eq!(found.unwrap().unwrap().items()[0].name(), "A");
    let (urls, found) = asked(
        forgejo().secrets().unwrap(),
        &[
            (
                200,
                r#"[{"name": "B", "created_at": "2026-01-01T00:00:00Z"}]"#,
            ),
            (200, "[]"),
        ],
    );
    assert_eq!(
        urls[0],
        "GET https://codeberg.org/api/v1/repos/a/b/actions/secrets?limit=50"
    );
    let found = found.unwrap().unwrap();
    assert_eq!(
        (found.items()[0].name(), found.items()[0].updated()),
        ("B", None)
    );
    assert_eq!(gitlab().secrets().unwrap_err().reason(), Kind::Unsupported);
    assert_eq!(
        page(Forge::GitHub, b"[]").unwrap_err().reason(),
        Kind::Malformed
    );
}

#[test]
fn a_sealed_value_is_put_on_github_in_base64_in_a_sealed_body() {
    let request = first(
        github()
            .put_sealed_secret("HOOK", "568", &[1, 2, 3])
            .unwrap(),
    );
    assert!(request.sealed);
    assert_eq!(request.method, Method::Put);
    assert_eq!(
        shown(&request),
        (
            "https://api.github.com/repos/a/b/actions/secrets/HOOK".to_owned(),
            json!({ "encrypted_value": "AQID", "key_id": "568" })
        )
    );
    for (key_id, sealed) in [("", &[1_u8][..]), ("1", &[][..])] {
        let error = github().put_sealed_secret("A", key_id, sealed).unwrap_err();
        assert_eq!(error.reason(), Kind::Empty);
    }
    let error = github().put_sealed_secret("", "1", b"x").unwrap_err();
    assert_eq!(error.reason(), Kind::BadName);
    let done = answered(github().put_sealed_secret("A", "1", b"x").unwrap(), 204, "");
    assert_eq!(done.unwrap(), ());
}

#[test]
fn a_value_is_put_on_forgejo_and_gitlab_as_it_is_in_a_sealed_body() {
    let request = first(forgejo().put_secret("HOOK", &value()).unwrap());
    assert!(request.sealed);
    assert_eq!(request.method, Method::Put);
    assert_eq!(
        shown(&request),
        (
            "https://codeberg.org/api/v1/repos/a/b/actions/secrets/HOOK".to_owned(),
            json!({ "data": "https://chat.example/hook/T0K3N" })
        )
    );
    let (urls, done) = asked(
        forgejo().put_secret("HOOK", &value()).unwrap(),
        &[(201, "")],
    );
    assert_eq!((urls.len(), done.unwrap()), (1, ()));
    let (urls, done) = asked(
        forgejo().put_secret("HOOK", &value()).unwrap(),
        &[(404, "{}")],
    );
    assert_eq!((urls.len(), done.unwrap_err().reason()), (1, Kind::Missing));
    assert_eq!(
        github().put_secret("A", &value()).unwrap_err().reason(),
        Kind::Unsupported
    );
    assert_eq!(
        forgejo().put_secret("..", &value()).unwrap_err().reason(),
        Kind::BadName
    );
}

#[test]
fn a_gitlab_secret_is_a_masked_variable_replaced_or_made() {
    let put = || gitlab().put_secret("HOOK", &value()).unwrap();
    let (urls, done) = asked(put(), &[(200, "{}")]);
    assert_eq!(
        urls,
        ["PUT https://gitlab.com/api/v4/projects/g%2Fp/variables/HOOK"]
    );
    assert_eq!(done.unwrap(), ());
    let (urls, done) = asked(put(), &[(404, "{}"), (201, "{}")]);
    assert_eq!(
        urls,
        [
            "PUT https://gitlab.com/api/v4/projects/g%2Fp/variables/HOOK",
            "POST https://gitlab.com/api/v4/projects/g%2Fp/variables",
        ]
    );
    assert_eq!(done.unwrap(), ());
    let (_, refused) = asked(put(), &[(404, "{}"), (404, "{}")]);
    assert_eq!(refused.unwrap_err().reason(), Kind::Missing);
    let (_, refused) = asked(put(), &[(403, "{}")]);
    assert_eq!(refused.unwrap_err().reason(), Kind::Forbidden);
    let mut flow = put();
    let replaced = flow.start();
    assert!(replaced.sealed);
    assert_eq!(
        shown(&replaced).1,
        json!({ "value": "https://chat.example/hook/T0K3N", "masked": true, "raw": true, "protected": false })
    );
    let Step::Send(made) = flow
        .answer(lunarlight_testkit::exchange::response(404, &[], "{}"))
        .unwrap()
    else {
        panic!("a variable not there is made");
    };
    assert!(made.sealed);
    assert_eq!(
        shown(&made).1,
        json!({ "key": "HOOK", "value": "https://chat.example/hook/T0K3N", "masked": true, "raw": true, "protected": false })
    );
    assert!(!format!("{flow:?}").contains("T0K3N"));
}

/// The value is in the body, which is bytes: bound to hosts, it holds each
/// request that carries it by its name and hosts, kept beside the body.
#[test]
fn a_value_bound_to_hosts_holds_every_request_it_is_put_with() {
    use lunarlight_http::Flow as _;
    use lunarlight_testkit::exchange::{response, sent};

    let hook: Secret<String> = Secret::named("CHAT_HOOK", "https://chat.example/hook/T0K3N");
    let bound = hook.clone().only_to(["codeberg.org"]).unwrap();
    let names = |request: &Request| -> Vec<Option<String>> {
        let held = request.carries.iter();
        held.map(|held| held.name().map(str::to_owned)).collect()
    };
    let here = first(forgejo().put_secret("HOOK", &bound).unwrap());
    assert_eq!(names(&here), [Some("CHAT_HOOK".to_owned())]);
    assert_eq!(here.misdirected(), None);

    // GitLab is another host: neither the replacing nor the making is sent.
    let mut put = gitlab().put_secret("HOOK", &bound).unwrap();
    let replacing = put.start();
    assert_eq!(names(&replacing), [Some("CHAT_HOOK".to_owned())]);
    assert_eq!(replacing.misdirected().unwrap().host(), Some("gitlab.com"));
    let making = sent(put.answer(response(404, &[], "{}")).unwrap()).unwrap();
    assert_eq!(names(&making), [Some("CHAT_HOOK".to_owned())]);
    assert_eq!(making.misdirected().unwrap().host(), Some("gitlab.com"));

    // A value bound to nothing holds its requests to nothing.
    let free = first(forgejo().put_secret("HOOK", &hook).unwrap());
    assert_eq!(free.carries, Vec::<lunarlight_secret::Carried>::new());
}
