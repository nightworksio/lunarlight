use lunarlight_testkit::pairs;

use super::*;

/// The directory of the example deployment, whose `host.json` names `api`.
const DEPLOY: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/deploy");

/// What the prefix is where a `host.json` names `prefix`.
fn names(prefix: &str) -> String {
    format!(r#"{{"version":"2.0","extensions":{{"http":{{"routePrefix":{prefix}}}}}}}"#)
}

#[test]
fn a_prefix_guards_where_it_is_a_word_and_no_function_s_name() {
    let functions = || ["nightly", "errands"].into_iter();
    for guarded in ["api", "/api/", "api/v1", "nightly/v1", "/hooks/", " hooks "] {
        assert_eq!(guarding(guarded, functions()), Ok(()), "{guarded}");
    }
    for open in ["", "/", "//", " ", " / ", "{tenant}", "a{tenant}"] {
        assert_eq!(
            guarding(open, functions()),
            Err(PrefixError::Open),
            "{open}"
        );
    }
    let named = PrefixError::Named("nightly".to_owned());
    for name in ["Nightly", "/nightly/"] {
        assert_eq!(guarding(name, functions()), Err(named.clone()), "{name}");
    }
}

#[test]
fn a_host_json_names_the_prefix_or_leaves_it_at_api() {
    assert_eq!(written(&names(r#""v1""#), None), Ok("v1".to_owned()));
    assert_eq!(written(&names(r#""""#), None), Ok(String::new()));
    assert_eq!(written(r#"{"version":"2.0"}"#, None), Ok("api".to_owned()));
    let marked = format!("\u{feff}{}", names(r#""v1""#));
    assert_eq!(written(&marked, None), Ok("v1".to_owned()));
    // As the Functions host reads its settings: whatever the case, and with a
    // key that holds the parting of two.
    let cased = r#"{"Extensions":{"HTTP":{"routeprefix":""}}}"#;
    assert_eq!(written(cased, None), Ok(String::new()));
    let flat = r#"{"extensions:http":{"routePrefix":""}}"#;
    assert_eq!(written(flat, None), Ok(String::new()));
    let listed = r#"{"extensions":[{"http":{"routePrefix":""}}]}"#;
    assert_eq!(written(listed, None), Ok("api".to_owned()));
}

#[test]
fn a_host_json_is_read_with_its_comments_as_the_functions_host_reads_it() {
    let commented = r#"{
        // "extensions": { "http": { "routePrefix": "api" } },
        "version": "2.0", /* none of its own */
        "extensions": { "http": { "routePrefix": "", } },
    }"#;
    assert_eq!(written(commented, None), Ok(String::new()));
}

#[test]
fn a_host_json_that_cannot_be_believed_names_none() {
    let twice = r#"{"extensions":{"http":{"routePrefix":"api","RoutePrefix":""}}}"#;
    for unread in ["", "[]", "{", twice, &names("null"), &names("7")] {
        assert_eq!(written(unread, None), Err(PrefixError::Unread), "{unread}");
    }
}

#[test]
fn a_profile_takes_the_prefix_away_where_host_json_names_none() {
    for profile in ["mcp-custom-handler", "Web-App-Custom-Handler", "another"] {
        let host = format!(r#"{{"configurationProfile":"{profile}"}}"#);
        assert_eq!(written(&host, None), Ok(String::new()), "{profile}");
        assert_eq!(written("{}", Some(profile)), Ok(String::new()));
        // A setting's profile is taken over the file's.
        assert_eq!(written(&host, Some("")), Ok("api".to_owned()));
        let named = names(r#""v1""#);
        assert_eq!(written(&named, Some(profile)), Ok("v1".to_owned()));
    }
    let default = r#"{"configurationProfile":"default"}"#;
    assert_eq!(written(default, None), Ok("api".to_owned()));
}

/// The setting that names the prefix, as a variable writes it.
const WRITTEN: &str = "AzureFunctionsJobHost__extensions__http__routePrefix";

/// What the handler learns from the variables `vars`.
async fn learned(vars: &[(&str, &str)]) -> Result<String, PrefixError> {
    told(&pairs(vars)).await
}

#[tokio::test]
async fn a_setting_names_the_prefix_over_host_json() {
    let deployed = ("AzureWebJobsScriptRoot", DEPLOY);
    assert_eq!(learned(&[deployed]).await, Ok("api".to_owned()));
    let over = learned(&[deployed, (WRITTEN, "v1")]).await;
    assert_eq!(over, Ok("v1".to_owned()));
    let taken = learned(&[deployed, (WRITTEN, "")]).await;
    assert_eq!(taken, Ok(String::new()), "an empty one is a prefix too");
}

#[tokio::test]
async fn a_setting_is_found_whatever_its_letters_case() {
    let lower = WRITTEN.to_ascii_lowercase();
    assert_eq!(learned(&[(&lower, "")]).await, Ok(String::new()));
    let upper = WRITTEN.to_ascii_uppercase();
    assert_eq!(learned(&[(&upper, "v1")]).await, Ok("v1".to_owned()));
    let both = learned(&[(&lower, "api"), (&upper, "")]).await;
    assert_eq!(both, Err(PrefixError::Unread), "neither of two is believed");
}

#[tokio::test]
async fn a_setting_parted_by_colons_is_the_same_one() {
    assert_eq!(learned(&[(SETTING, "")]).await, Ok(String::new()));
    let mixed = "AzureFunctionsJobHost__extensions:http__routePrefix";
    assert_eq!(learned(&[(mixed, "v1")]).await, Ok("v1".to_owned()));
}

#[tokio::test]
async fn where_the_functions_host_found_no_host_json_the_prefix_is_its_default() {
    let bare = concat!(env!("CARGO_MANIFEST_DIR"), "/deploy/app");
    let root = ("AzureWebJobsScriptRoot", bare);
    assert_eq!(learned(&[root]).await, Ok("api".to_owned()));
    let profile = (
        "AzureFunctionsJobHost__configurationProfile",
        "mcp-custom-handler",
    );
    assert_eq!(learned(&[root, profile]).await, Ok(String::new()));
}

#[cfg(unix)]
#[tokio::test]
async fn a_host_json_that_is_there_and_cannot_be_read_leaves_the_prefix_unknown() {
    // A file stands where its directory would, which no read gets past.
    let file = concat!(env!("CARGO_MANIFEST_DIR"), "/deploy/host.json");
    let unread = learned(&[("AzureWebJobsScriptRoot", file)]).await;
    assert_eq!(unread, Err(PrefixError::Unread));
}

#[tokio::test]
async fn a_process_no_functions_host_started_learns_none() {
    // The tests run in the crate's own directory, which holds no host.json.
    assert_eq!(found().await, Err(PrefixError::Unread));
}

#[test]
fn each_reason_names_its_kind_and_what_to_change() {
    for (exposed, kind, change) in [
        (PrefixError::Open, "open", "extensions.http.routePrefix"),
        (
            PrefixError::Named("nightly".to_owned()),
            "named",
            "rename the function",
        ),
        (PrefixError::Unread, "unread", "Azure::route_prefix"),
    ] {
        assert_eq!(exposed.kind(), kind);
        assert!(exposed.to_string().contains(change), "{exposed}");
    }
}
