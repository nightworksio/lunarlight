//! An image registry asked for tags, manifests and referrers.

use lunarlight_oci::Digest;
use lunarlight_testkit::exchange::header;
use serde_json::json;

use super::*;

const TAGS: &str = "https://ghcr.io/v2/acme/app/tags/list?n=1000";
const LATEST: &str = "https://ghcr.io/v2/acme/app/manifests/latest";
const INDEX: &str = "application/vnd.oci.image.index.v1+json";
const IMAGE: &str = "application/vnd.oci.image.manifest.v1+json";
const EMPTY: &str = "sha256:44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a";

/// The digest `body` is addressed by.
fn digest(body: &str) -> String {
    Digest::sha256(body.as_bytes()).to_string()
}

/// An image's manifest, and an index that lists it for one platform.
fn listed() -> (String, String) {
    let descriptor = |kind: &str| json!({ "mediaType": kind, "digest": EMPTY, "size": 2 });
    let image = json!({
        "schemaVersion": 2,
        "mediaType": IMAGE,
        "config": descriptor("application/vnd.oci.image.config.v1+json"),
        "layers": [descriptor("application/vnd.oci.image.layer.v1.tar+gzip")],
    })
    .to_string();
    let index = json!({
        "schemaVersion": 2,
        "mediaType": INDEX,
        "manifests": [{
            "mediaType": IMAGE,
            "digest": digest(&image),
            "size": image.len(),
            "platform": { "os": "linux", "architecture": "arm64" },
        }],
        "annotations": { "org.opencontainers.image.version": "1.4" },
    })
    .to_string();
    (image, index)
}

fn manifest(kind: &str, body: &str) -> Response {
    response(200, &[("Content-Type", kind)], body)
}

#[test]
fn every_page_of_tags_is_read() {
    let next = "</v2/acme/app/tags/list?n=1000&last=1.0>; rel=\"next\"";
    let first = response(200, &[("Link", next)], r#"{"tags":["1.0"]}"#);
    let http = ScriptedHttp::default()
        .answering(Method::Get, TAGS, first)
        .answering(
            Method::Get,
            "https://ghcr.io/v2/acme/app/tags/list?n=1000&last=1.0",
            ok(r#"{"tags":["1.1"]}"#),
        );
    assert_eq!(
        ran(&http, &["oci", "tags", "ghcr.io/acme/app"]).answer(),
        json!({ "image": "ghcr.io/acme/app", "whole": true, "tags": ["1.0", "1.1"] })
    );
    http.finish().unwrap();
}

/// Tags come by name, so a listing cut short would lack its last names and
/// not its oldest: it is refused.
#[test]
fn more_tags_than_are_read_are_refused_and_never_cut() {
    let tags = "https://ghcr.io/v2/acme/app/tags/list?n=1000";
    for (most, code) in [("2", ANSWERED), ("1", 9)] {
        let http = answering(tags, r#"{"tags":["1.0","1.1"]}"#);
        let question = ["oci", "tags", "ghcr.io/acme/app", "--most", most];
        assert_eq!(ran(&http, &question).code, code);
        http.finish().unwrap();
    }
}

/// More tags than any other listing holds may be asked for, and a page of
/// fewer where a registry's own is too long to read.
#[test]
fn as_many_tags_are_read_as_are_asked_for_by_pages_of_the_size_asked_for() {
    let tags = "https://ghcr.io/v2/acme/app/tags/list?n=50";
    let http = answering(tags, r#"{"tags":["1.0"]}"#);
    let question = |most, page| {
        [
            "oci",
            "tags",
            "ghcr.io/acme/app",
            "--most",
            most,
            "--page",
            page,
        ]
    };
    assert_eq!(ran(&http, &question("1000000", "50")).code, ANSWERED);
    http.finish().unwrap();
    for (most, page, what) in [
        ("1000001", "50", "`--most` is a number from 1 to 1000000."),
        ("1", "1001", "`--page` is a number from 1 to 1000."),
    ] {
        let none = ScriptedHttp::default();
        let problem = ran(&none, &question(most, page)).problem("ASK_USAGE");
        assert_eq!(problem["detail"], what);
    }
    let none = ScriptedHttp::default();
    let referrers = ["oci", "referrers", "ghcr.io/acme/app", "--most", "10001"];
    let problem = ran(&none, &referrers).problem("ASK_USAGE");
    assert_eq!(problem["detail"], "`--most` is a number from 1 to 10000.");
}

#[test]
fn a_manifest_says_its_digest_and_what_it_lists() {
    let (image, index) = listed();
    let http = ScriptedHttp::default().answering(Method::Get, LATEST, manifest(INDEX, &index));
    let answer = ran(&http, &["oci", "manifest", "ghcr.io/acme/app"]).answer();
    assert_eq!(answer["digest"], digest(&index));
    assert_eq!(answer["index"], Value::Null);
    assert_eq!(
        answer["manifest"],
        json!({
            "kind": "index",
            "media_type": INDEX,
            "annotations": { "org.opencontainers.image.version": "1.4" },
            "manifests": [{
                "media_type": IMAGE,
                "digest": digest(&image),
                "size": image.len(),
                "platform": "linux/arm64",
                "artifact_type": null,
                "annotations": {},
            }],
            "artifact_type": null,
            "config": null,
            "layers": null,
            "subject": null,
        })
    );
    http.finish().unwrap();
}

#[test]
fn a_platform_leads_to_the_image_of_it() {
    let (image, index) = listed();
    let digested = format!("https://ghcr.io/v2/acme/app/manifests/{}", digest(&image));
    let http = ScriptedHttp::default()
        .answering(Method::Get, LATEST, manifest(INDEX, &index))
        .answering(Method::Get, digested.as_str(), manifest(IMAGE, &image));
    let question = [
        "oci",
        "manifest",
        "ghcr.io/acme/app",
        "--platform",
        "linux/arm64",
    ];
    let answer = ran(&http, &question).answer();
    assert_eq!(answer["digest"], digest(&image));
    assert_eq!(answer["index"], digest(&index));
    assert_eq!(answer["manifest"]["kind"], "image");
    assert_eq!(answer["manifest"]["layers"][0]["digest"], EMPTY);
    assert_eq!(answer["manifest"]["config"]["size"], 2);
    assert_eq!(answer["manifest"]["manifests"], Value::Null);
    http.finish().unwrap();

    let http = ScriptedHttp::default().answering(Method::Get, LATEST, manifest(INDEX, &index));
    let other = [
        "oci",
        "manifest",
        "ghcr.io/acme/app",
        "--platform",
        "linux/s390x",
    ];
    assert_eq!(
        ran(&http, &other).problem("ASK_MISSING")["kind"],
        "no_platform"
    );
    http.finish().unwrap();
}

#[test]
fn what_refers_to_a_tag_is_what_refers_to_its_digest() {
    let (_, index) = listed();
    let subject = digest(&index);
    let sbom = json!({
        "schemaVersion": 2,
        "mediaType": INDEX,
        "manifests": [{
            "mediaType": IMAGE, "digest": EMPTY, "size": 2, "artifactType": "application/spdx+json",
        }],
    })
    .to_string();
    let listing = format!(
        "https://ghcr.io/v2/acme/app/referrers/{subject}?artifactType=application%2Fspdx%2Bjson"
    );
    let tagged = [
        "oci",
        "referrers",
        "ghcr.io/acme/app",
        "--type",
        "application/spdx+json",
    ];
    let http = ScriptedHttp::default()
        .answering(Method::Get, LATEST, manifest(INDEX, &index))
        .answering(Method::Get, listing.as_str(), ok(&sbom));
    let answer = ran(&http, &tagged).answer();
    assert_eq!(answer["digest"], subject);
    assert_eq!(
        answer["referrers"][0]["artifact_type"],
        "application/spdx+json"
    );
    http.finish().unwrap();

    // One that names its digest is asked for no manifest.
    let http = ScriptedHttp::default().answering(Method::Get, listing.as_str(), ok(&sbom));
    let pinned = format!("ghcr.io/acme/app@{subject}");
    let question = [
        "oci",
        "referrers",
        &pinned,
        "--type",
        "application/spdx+json",
    ];
    assert_eq!(ran(&http, &question).answer(), answer);
    http.finish().unwrap();
}

#[test]
fn what_is_not_there_is_missing() {
    for (question, url) in [
        (&["oci", "tags", "ghcr.io/acme/app"][..], TAGS),
        (&["oci", "manifest", "ghcr.io/acme/app"][..], LATEST),
        (
            &[
                "oci",
                "manifest",
                "ghcr.io/acme/app",
                "--platform",
                "linux/arm64",
            ][..],
            LATEST,
        ),
    ] {
        let http = ScriptedHttp::default().answering(Method::Get, url, response(404, &[], ""));
        ran(&http, question).problem("ASK_MISSING");
        http.finish().unwrap();
    }
}

#[test]
fn a_registry_that_does_not_answer_what_was_asked_is_told_by_its_status() {
    for (status, wait, code) in [
        (401, None, "ASK_REFUSED"),
        (403, None, "ASK_REFUSED"),
        (429, None, "ASK_LIMITED"),
        (429, Some("30"), "ASK_LIMITED"),
        (500, None, "ASK_UNREACHED"),
        (503, Some("5"), "ASK_UNREACHED"),
        (418, None, "ASK_UNREADABLE"),
    ] {
        let headers: Vec<(&str, &str)> =
            wait.map(|wait| ("Retry-After", wait)).into_iter().collect();
        let refused = response(status, &headers, "");
        let http = ScriptedHttp::default().answering(Method::Get, TAGS, refused);
        let problem = ran(&http, &["oci", "tags", "ghcr.io/acme/app"]).problem(code);
        assert_eq!(problem["answered"], status);
        let told = problem.get("retry_after").and_then(Value::as_u64);
        assert_eq!(told, wait.map(|wait| wait.parse().unwrap()));
        http.finish().unwrap();
    }
    let http = answering(TAGS, "[]");
    let problem = ran(&http, &["oci", "tags", "ghcr.io/acme/app"]).problem("ASK_UNREADABLE");
    assert_eq!(problem["kind"], "malformed");
    http.finish().unwrap();
}

/// A registry of one's own, with its account, asked at its API and led to
/// a token service of another origin.
#[test]
fn a_credential_goes_with_its_account_to_the_token_service_named() {
    let tags = "https://images.example/registry/v2/acme/app/tags/list?n=1000";
    let challenge = "Bearer realm=\"https://sign.example/token\",service=\"images\"";
    let asked = response(401, &[("WWW-Authenticate", challenge)], "");
    let question = [
        "oci",
        "tags",
        "acme/app",
        "--api",
        "https://images.example/registry",
        "--user",
        "robot",
        "--token-stdin",
        "--agent",
        "my-script",
    ];
    let http = ScriptedHttp::default().answering(Method::Get, tags, asked.clone());
    let untrusted = ran_with(&http, &question, &[], "let-me-in");
    assert_eq!(untrusted.problem("ASK_REFUSED")["kind"], "untrusted_realm");
    assert_eq!(
        header(&http.sent()[0], "User-Agent").as_deref(),
        Some("my-script")
    );
    http.finish().unwrap();

    let token = "https://sign.example/token?service=images&scope=repository%3Aacme%2Fapp%3Apull";
    let http = ScriptedHttp::default()
        .answering(Method::Get, tags, asked)
        .answering(Method::Get, token, ok(r#"{"token":"one-hour"}"#))
        .answering(Method::Get, tags, ok(r#"{"tags":["1.0"]}"#));
    let trusted = [
        &question[..],
        &["--token-service", "https://sign.example"][..],
    ]
    .concat();
    let answer = ran_with(&http, &trusted, &[], "let-me-in").answer();
    assert_eq!(answer["tags"], json!(["1.0"]));
    let sent = http.sent();
    let basic = header(&sent[1], "Authorization").unwrap();
    assert!(basic.starts_with("Basic "), "{basic}");
    assert_eq!(
        header(&sent[2], "Authorization").as_deref(),
        Some("Bearer one-hour")
    );
    http.finish().unwrap();
}

#[test]
fn a_registry_of_ones_own_is_reached_over_plain_http_where_it_is_named() {
    let http = answering(
        "http://images.internal:5000/v2/acme/app/tags/list?n=1000",
        r#"{"tags":["1.0"]}"#,
    );
    let api = [
        "--api",
        "http://images.internal:5000",
        "--inside",
        "images.internal",
    ];
    let question = [&["oci", "tags", "acme/app"][..], &api].concat();
    assert_eq!(ran(&http, &question).answer()["tags"], json!(["1.0"]));
    http.finish().unwrap();
}

#[test]
fn what_is_not_written_as_an_image_is_asked_of_nobody() {
    let http = ScriptedHttp::default();
    for (options, kind) in [
        (&["Acme/App"][..], Some("bad_repository")),
        (
            &["acme/app", "--platform", "arm64"][..],
            Some("bad_platform"),
        ),
        (&["acme/app:-"][..], Some("bad_tag")),
        (
            &["acme/app", "--api", "https://a.example/?q"][..],
            Some("bad_url"),
        ),
        (
            &["acme/app", "--token-service", "sign.example"][..],
            Some("bad_url"),
        ),
        (&["acme/app", "--api", "HTTP://a.example"][..], None),
        (
            &["acme/app", "--token-service", "http://a.example"][..],
            None,
        ),
        (&["acme/app", "--token-stdin"][..], None),
        (
            &["acme/app", "--token-stdin", "--user", "a:b"][..],
            Some("bad_credentials"),
        ),
    ] {
        let question = [&["oci", "manifest"][..], options].concat();
        let problem = ran_with(&http, &question, &[], "let-me-in").problem("ASK_USAGE");
        assert_eq!(
            problem.get("kind").and_then(Value::as_str),
            kind,
            "{options:?}"
        );
    }
    http.finish().unwrap();
}
