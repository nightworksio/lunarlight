use lunarlight_testkit::exchange::response;

use super::*;
use crate::testing::{answered, asked, first, found};

fn told(scopes: &[&str]) -> TokenScopes {
    TokenScopes::Told(scopes.iter().map(|scope| (*scope).to_owned()).collect())
}

fn github(status: u16, headers: &[(&str, &str)]) -> Result<TokenScopes, Error> {
    found(
        Api::github().token_scopes().unwrap(),
        response(status, headers, "{}"),
    )
}

#[test]
fn a_github_token_s_scopes_are_its_header_s() {
    for (written, scopes) in [
        ("repo, user", told(&["repo", "user"])),
        ("read:user,user:email", told(&["read:user", "user:email"])),
        (" repo\t", told(&["repo"])),
        ("", told(&[])),
        ("  ", told(&[])),
    ] {
        let read = github(200, &[("x-oauth-scopes", written)]);
        assert_eq!(read.unwrap(), scopes, "{written:?}");
    }
    let (sent, _) = asked(Api::github().token_scopes().unwrap(), &[(200, "{}")]);
    assert_eq!(sent, ["GET https://api.github.com/user"]);
}

#[test]
fn a_token_github_tells_nothing_of_is_told_from_one_with_no_scopes() {
    assert_eq!(github(200, &[]).unwrap(), TokenScopes::Untold);
    // An app installation's token is no account's.
    assert_eq!(github(403, &[]).unwrap(), TokenScopes::Untold);
    let scoped = github(403, &[("X-OAuth-Scopes", "repo")]);
    assert_eq!(scoped.unwrap(), told(&["repo"]));
    assert_eq!(TokenScopes::Untold.told(), None);
    assert_eq!(told(&[]).told(), Some(&[][..]));
}

#[test]
fn a_header_sent_twice_is_one_list() {
    let twice = [("X-OAuth-Scopes", "read:user"), ("X-OAuth-Scopes", "repo")];
    assert_eq!(github(200, &twice).unwrap(), told(&["read:user", "repo"]));
    let hidden = [("X-OAuth-Scopes", ""), ("X-OAuth-Scopes", "repo")];
    assert_eq!(github(200, &hidden).unwrap_err().reason(), Kind::Malformed);
}

#[test]
fn a_header_that_is_no_list_of_scopes_is_refused() {
    for written in [
        "repo,,user",
        "repo,",
        ",repo",
        "repo user",
        "\"repo\"",
        "re\\po",
        "r\u{e9}po",
        "re\tpo",
    ] {
        let refused = github(200, &[("X-OAuth-Scopes", written)]).unwrap_err();
        assert_eq!(
            (refused.reason(), refused.detail()),
            (Kind::Malformed, Some("X-OAuth-Scopes")),
            "{written:?}"
        );
        assert!(!refused.to_string().contains("po"), "{refused}");
    }
}

#[test]
fn a_token_that_is_refused_has_no_scopes_told() {
    let limited = [("x-ratelimit-remaining", "0")];
    for (status, headers, kind) in [
        (401, &[][..], Kind::Unauthorized),
        (403, &limited[..], Kind::RateLimited),
        (404, &[][..], Kind::Answered),
        (500, &[][..], Kind::Answered),
    ] {
        assert_eq!(github(status, headers).unwrap_err().reason(), kind);
    }
}

#[test]
fn a_gitlab_token_s_scopes_are_what_it_says_of_itself() {
    let asked = || Api::gitlab().token_scopes().unwrap();
    assert_eq!(
        first(asked()).url.expose().as_str(),
        "https://gitlab.com/api/v4/personal_access_tokens/self"
    );
    let read = |body: &str| answered(asked(), 200, body).unwrap();
    assert_eq!(
        read(r#"{"name": "n", "scopes": ["read_user", "api"]}"#),
        told(&["read_user", "api"])
    );
    for untold in [
        // An older GitLab names no granular scopes, and a token has one of
        // the two.
        r#"{"name": "n", "scopes": []}"#,
        r#"{"name": "n", "scopes": ["granular"], "granular_scopes":
            [{"access": "user", "permissions": ["read_job"]}]}"#,
    ] {
        assert_eq!(read(untold), TokenScopes::Untold, "{untold}");
    }
    assert_eq!(answered(asked(), 404, "{}").unwrap(), TokenScopes::Untold);
    for (status, body, kind) in [
        (401, "{}", Kind::Unauthorized),
        (403, "{}", Kind::Forbidden),
        (200, r#"{"name": "n"}"#, Kind::Malformed),
        (
            200,
            r#"{"name": "n", "scopes": ["api"], "expires_at": "2027-02-30"}"#,
            Kind::Malformed,
        ),
    ] {
        let refused = answered(asked(), status, body).unwrap_err();
        assert_eq!(refused.reason(), kind, "{status}");
    }
}

#[test]
fn forgejo_tells_a_token_nothing_of_its_scopes() {
    let refused = Api::codeberg().token_scopes().map(|_| ()).unwrap_err();
    assert_eq!(refused.reason(), Kind::Unsupported);
}

#[test]
fn a_token_is_within_the_scopes_a_caller_takes() {
    let taken = ["read:user", "user:email"];
    assert!(told(&["read:user"]).within(&taken));
    assert!(told(&[]).within(&taken));
    assert!(!told(&["read:user", "repo"]).within(&taken));
    assert!(!TokenScopes::Untold.within(&taken));
}
