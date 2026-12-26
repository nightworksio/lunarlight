use serde_json::json;

use super::*;
use crate::testing::{Read, owned, read};

fn versions(name: &str, body: &Value) -> Read {
    read(found(name, body.to_string().as_bytes()))
}

#[test]
fn a_package_s_tagged_versions_and_its_branches_are_asked_for_apart() {
    assert_eq!(path("monolog/monolog", false), "/p2/monolog/monolog.json");
    assert_eq!(path("psr/log", true), "/p2/psr/log~dev.json");
    assert_eq!(
        page("monolog/monolog", "3.12.1"),
        "https://packagist.org/packages/monolog/monolog#3.12.1"
    );
}

#[test]
fn a_vendor_s_listing_is_found_by_its_name_and_asked_for_at_its_path() {
    for (name, listing, path) in [
        (
            "packagist",
            VendorListing::Packagist,
            "/packages/list.json?vendor=a.b",
        ),
        ("repository", VendorListing::Repository, "/packages.json"),
    ] {
        assert_eq!(VendorListing::named(name), Some(listing));
        assert_eq!(listing.name(), name);
        assert_eq!(listing.path("a.b"), path);
    }
    assert_eq!(VendorListing::named("composer"), None);
}

#[test]
fn a_minified_entry_takes_what_the_entry_before_gave_and_an_unset_key_is_gone() {
    let entries = json!([
        { "version": "2.0.0", "time": "2026-01-02T00:00:00+00:00", "require": {"php": ">=8.1"} },
        { "version": "1.0.0" },
        { "version": "0.9.0", "time": "__unset" },
        { "version": "0.8.0" },
        { "version": "0.7.0", "time": "2025-01-01 10:00:00" },
        { "version": "0.6.0", "time": "2024-01-01" },
        { "version": "0.5.0", "time": "last spring" },
        { "version": "0.4.0", "time": null },
    ]);
    let minified = json!({ "minified": "composer/2.0", "packages": { "A/B": entries } });
    assert_eq!(
        versions("a/b", &minified),
        Ok(owned(&[
            ("2.0.0", Some("2026-01-02T00:00:00Z")),
            ("1.0.0", Some("2026-01-02T00:00:00Z")),
            ("0.9.0", None),
            ("0.8.0", None),
            ("0.7.0", Some("2025-01-01T10:00:00Z")),
            ("0.6.0", Some("2024-01-01T00:00:00Z")),
            ("0.5.0", None),
            ("0.4.0", None),
        ]))
    );
    let full = json!({ "packages": { "a/b": entries } });
    assert_eq!(
        versions("a/b", &full)
            .map(|found| found.into_iter().filter(|(_, at)| at.is_some()).count()),
        Ok(3)
    );
    let other = json!({ "packages": { "c/d": entries } });
    assert_eq!(versions("a/b", &other), Ok(Vec::new()));
}

#[test]
fn an_entry_that_comes_to_no_version_is_refused() {
    for packages in [
        json!({ "a/b": [{ "time": "2026-01-01T00:00:00Z" }] }),
        json!({ "a/b": [{ "version": 1 }] }),
        json!({ "a/b": [{ "version": "1.0.0" }, { "version": "__unset" }] }),
        json!({ "a/b": {} }),
        json!([]),
    ] {
        let body = json!({ "minified": "composer/2.0", "packages": packages });
        assert_eq!(versions("a/b", &body), Err(Kind::Malformed), "{body}");
    }
}

#[test]
fn a_vendor_is_listed_by_packagist_or_by_a_composer_repository_s_root() {
    assert_eq!(
        VendorListing::Packagist
            .packages(br#"{"packageNames": ["psr/log", "psr/cache"]}"#)
            .unwrap(),
        ["psr/log", "psr/cache"]
    );
    assert_eq!(
        VendorListing::Packagist
            .packages(b"{}")
            .unwrap_err()
            .reason(),
        Kind::Malformed
    );
    assert_eq!(
        VendorListing::Repository
            .packages(br#"{"available-packages": ["Acme/A", "other/b"]}"#)
            .unwrap(),
        ["Acme/A", "other/b"]
    );
    assert_eq!(
        VendorListing::Repository
            .packages(br#"{"packages": {}}"#)
            .unwrap_err()
            .reason(),
        Kind::Unsupported
    );
}
