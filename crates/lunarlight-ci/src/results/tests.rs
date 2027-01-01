use lunarlight_encoding::encode_base64url;
use lunarlight_http::{Headers, UnansweredKind};

use super::*;

/// An invented runtime token whose scopes are `scopes`.
fn token(scopes: &str) -> String {
    let part = |text: &str| encode_base64url(text.as_bytes());
    format!(
        "{}.{}.{}",
        part(r#"{"alg":"RS256"}"#),
        part(&json!({ "scp": scopes }).to_string()),
        part("an invented signature")
    )
}

/// How an answer that something is done is read.
type Reader = fn(&Response) -> Result<Done, ResultsError>;

/// How an answer is refused by the one that reads it.
type Refusal = fn(&Response) -> ResultsError;

const RUN: &str = "Actions.GenericRead:00000000 Actions.Results:run-1:job-2";

#[test]
fn a_runtime_token_longer_than_an_id_token_names_no_run() {
    let read = |scopes: &str| {
        let token = token(scopes);
        let results = Results::new("https://results.example", Secret::new(token.clone()));
        (token.len(), results.unwrap().run)
    };
    let (length, run) = read(RUN);
    assert!(length <= MOST_ID_TOKEN_BYTES);
    assert_eq!(run, Some(("run-1".to_owned(), "job-2".to_owned())));
    let long = format!("{RUN} {}", "x".repeat(MOST_ID_TOKEN_BYTES));
    let (length, run) = read(&long);
    assert!(length > MOST_ID_TOKEN_BYTES);
    assert_eq!(run, None);
}

fn results() -> Results {
    Results::new("https://results.example/some/path", Secret::new(token(RUN))).unwrap()
}

fn answer(status: u16, body: &str) -> Response {
    Response::new(status, Headers::new(), body)
}

fn body(request: &Request) -> Value {
    serde_json::from_slice(&request.body).unwrap()
}

fn header(request: &Request, name: &str) -> String {
    request.headers.get(name).unwrap().expose().to_string()
}

fn signed() -> Signed {
    let url = "https://blob.example/c/k?sig=an-invented-signature";
    let body = json!({ "signed_url": url }).to_string();
    read_address(&answer(200, &body)).unwrap()
}

#[test]
fn the_service_is_the_origin_of_its_url_asked_with_the_runtime_token() {
    let results = results();
    assert_eq!(results.origin(), "https://results.example");
    let request = results.lookup("deps-linux-abc", &["deps-linux-", "deps-"], "v1");
    assert_eq!(request.method, Method::Post);
    assert_eq!(
        request.url.expose().as_str(),
        "https://results.example/twirp/github.actions.results.api.v1.CacheService/GetCacheEntryDownloadURL"
    );
    assert_eq!(
        header(&request, "authorization"),
        format!("Bearer {}", token(RUN))
    );
    assert_eq!(header(&request, "content-type"), "application/json");
    assert_eq!(header(&request, "accept"), "application/json");
    assert_eq!(request.most, Some(MOST_RESULTS_ANSWER_BYTES));
    assert_eq!(MOST_RESULTS_ANSWER_BYTES, 1_048_576, "a mebibyte");
    assert!(request.repeats());
    assert_eq!(
        body(&request),
        json!({ "key": "deps-linux-abc", "restore_keys": ["deps-linux-", "deps-"], "version": "v1" })
    );
}

#[test]
fn a_cache_entry_is_reserved_and_finalized_with_its_size_as_text() {
    let results = results();
    let reserve = results.reserve("k", "v");
    assert!(
        reserve
            .url
            .expose()
            .as_str()
            .ends_with(".CacheService/CreateCacheEntry")
    );
    assert_eq!(body(&reserve), json!({ "key": "k", "version": "v" }));
    assert!(!reserve.repeats());
    let finalize = results.finalize("k", "v", 1234);
    assert!(
        finalize
            .url
            .expose()
            .as_str()
            .ends_with(".CacheService/FinalizeCacheEntryUpload")
    );
    assert_eq!(
        body(&finalize),
        json!({ "key": "k", "version": "v", "size_bytes": "1234" })
    );
}

#[test]
fn an_artifact_names_the_run_and_the_job_its_token_names() {
    let results = results();
    let ids = json!({ "workflow_run_backend_id": "run-1", "workflow_job_run_backend_id": "job-2" });
    let with = |more: Value| {
        let mut all = ids.as_object().unwrap().clone();
        all.extend(more.as_object().unwrap().clone());
        Value::Object(all)
    };
    let create = results
        .create_artifact("report", "application/zip")
        .unwrap();
    assert!(
        create
            .url
            .expose()
            .as_str()
            .ends_with(".ArtifactService/CreateArtifact")
    );
    assert_eq!(
        body(&create),
        with(json!({ "name": "report", "version": 7, "mime_type": "application/zip" }))
    );
    let finalize = results
        .finalize_artifact("report", 9, Some("ab12"))
        .unwrap();
    assert_eq!(
        body(&finalize),
        with(json!({ "name": "report", "size": "9", "hash": "sha256:ab12" }))
    );
    let bare = results.finalize_artifact("report", 0, None).unwrap();
    assert_eq!(body(&bare), with(json!({ "name": "report", "size": "0" })));
    let list = results.list_artifacts(None).unwrap();
    assert!(
        list.url
            .expose()
            .as_str()
            .ends_with(".ArtifactService/ListArtifacts")
    );
    assert!(list.repeats());
    assert_eq!(body(&list), ids);
    let named = results.list_artifacts(Some("report")).unwrap();
    assert_eq!(body(&named), with(json!({ "name_filter": "report" })));
    let address = results.artifact_address("report").unwrap();
    assert!(
        address
            .url
            .expose()
            .as_str()
            .ends_with(".ArtifactService/GetSignedArtifactURL")
    );
    assert!(address.repeats());
    let delete = results.delete_artifact("report").unwrap();
    assert!(
        delete
            .url
            .expose()
            .as_str()
            .ends_with(".ArtifactService/DeleteArtifact")
    );
    assert_eq!(body(&delete), with(json!({ "name": "report" })));
}

#[test]
fn a_token_that_names_no_run_makes_no_artifact_but_reaches_the_cache() {
    for token in [
        token("Actions.GenericRead:1"),
        token("Actions.Results:run-1"),
        token("Actions.Results:run-1:job-2:more"),
        token("Actions.Results::job-2"),
        token("Actions.Results:run-1:"),
        "not a jwt".to_owned(),
        format!(
            "{}.{}.c2ln",
            encode_base64url(b"{}"),
            encode_base64url(br#"{"scp":7}"#)
        ),
        // A key named by other than text, as no JWS names one.
        format!(
            "{}.{}.c2ln",
            encode_base64url(br#"{"kid":7}"#),
            encode_base64url(json!({ "scp": RUN }).to_string().as_bytes())
        ),
        // No signature, and longer than any token is read.
        format!(
            "{}.{}.",
            encode_base64url(b"{}"),
            encode_base64url(json!({ "scp": RUN }).to_string().as_bytes())
        ),
        format!("{}{}", token(RUN), "A".repeat(16 * 1024)),
    ] {
        let results = Results::new("https://results.example", Secret::new(token.clone())).unwrap();
        let error = results.create_artifact("a", "text/plain").unwrap_err();
        assert_eq!(error.reason(), ResultsKind::NoRun, "{token}");
        for refused in [
            results.finalize_artifact("a", 1, None),
            results.list_artifacts(None),
            results.artifact_address("a"),
            results.delete_artifact("a"),
        ] {
            assert_eq!(refused.unwrap_err().reason(), ResultsKind::NoRun);
        }
        assert!(
            results
                .reserve("k", "v")
                .url
                .expose()
                .as_str()
                .contains("CacheService")
        );
    }
}

#[test]
fn the_service_is_named_by_the_job_s_variables() {
    let runtime = token(RUN);
    let variables: Variables = [
        (RESULTS_URL, "https://results.example/"),
        (RUNTIME_TOKEN, runtime.as_str()),
    ]
    .into_iter()
    .collect();
    let results = Results::from_variables(&variables).unwrap();
    assert_eq!(results.origin(), "https://results.example");
    assert_eq!(results.token.secret().name(), Some(RUNTIME_TOKEN));
    let unset: Variables = [(RESULTS_URL, "https://results.example/")]
        .into_iter()
        .collect();
    assert_eq!(
        Results::from_variables(&unset).unwrap_err().reason(),
        ResultsKind::NotSet
    );
    let plain = Results::new("http://results.example", Secret::new(token(RUN))).unwrap_err();
    assert_eq!(plain.reason(), ResultsKind::Address);
    assert_eq!((plain.field(), plain.fault()), (None, Some(Fault::Plain)));
    assert_eq!(
        plain.to_string(),
        "the address of the results service is refused: the URL is plain http to a host it may not be sent to"
    );
    let login = Results::new(
        "https://user:hunter2@results.example",
        Secret::new(token(RUN)),
    )
    .unwrap_err();
    assert_eq!(login.fault(), Some(Fault::Login));
    assert!(!login.to_string().contains("hunter2"), "{login}");
    assert!(Results::new("http://127.0.0.1:9000/", Secret::new(token(RUN))).is_ok());
}

#[test]
fn a_runtime_token_a_header_cannot_carry_as_it_is_is_refused_when_it_is_given() {
    for suffix in ["\n", "\r\nX-Other: 1", " ", "\u{f6}"] {
        let given = Secret::new(format!("{}{suffix}", token(RUN)));
        let refused = Results::new("https://results.example", given).unwrap_err();
        assert_eq!(refused.reason(), ResultsKind::BadToken, "{suffix:?}");
    }
    // An address that may not be asked is the caller's own text and no
    // secret, so it is refused first.
    let both = Results::new("http://results.example", Secret::new("t\n".to_owned()));
    assert_eq!(both.unwrap_err().reason(), ResultsKind::Address);
}

#[test]
fn neither_the_service_nor_an_address_shows_what_it_grants() {
    let results = results();
    let shown = format!("{results:?}");
    assert_eq!(
        shown,
        r#"Results { origin: "https://results.example", .. }"#
    );
    assert!(
        !shown.contains(&token(RUN)) && !shown.contains("run-1"),
        "{shown}"
    );
    let signed = signed();
    assert_eq!(signed.origin(), "https://blob.example");
    assert_eq!(
        format!("{signed:?}"),
        r#"Signed { origin: "https://blob.example", .. }"#
    );
    let shown = format!("{signed:?} {}", signed.upload(b"x".to_vec(), "text/plain"));
    assert!(!shown.contains("an-invented-signature"), "{shown}");
    assert_eq!(
        signed.expose().expose().as_str(),
        "https://blob.example/c/k?sig=an-invented-signature"
    );
}

#[test]
fn a_signed_address_is_shown_by_the_name_its_caller_gives_it() {
    let shown = |signed: &Signed| signed.download(1).url.to_string();
    assert_eq!(shown(&signed()), "[REDACTED:a signed address]");
    let named = signed().named("CACHE_ADDRESS");
    assert_eq!(shown(&named), "[REDACTED:CACHE_ADDRESS]");
    assert_eq!(named.expose().name(), Some("CACHE_ADDRESS"));
    assert_eq!(
        named.expose().expose().as_str(),
        signed().expose().expose().as_str()
    );
}

#[test]
fn a_caller_that_takes_https_alone_refuses_plain_http_to_this_machine() {
    let local = |url: &str| {
        let body = json!({ "ok": true, "signed_upload_url": url }).to_string();
        read_created(&answer(200, &body)).unwrap()
    };
    for url in ["http://127.0.0.1:9000/x", "http://localhost/x?sig=s"] {
        let refused = local(url).named("CACHE_ADDRESS").https_only().unwrap_err();
        assert_eq!(refused.reason(), ResultsKind::Address, "{url}");
        assert_eq!(
            (refused.field(), refused.fault()),
            (Some("signed_upload_url"), Some(Fault::Plain))
        );
    }
    let kept = signed().named("CACHE_ADDRESS");
    assert_eq!(kept.clone().https_only(), Ok(kept));
}

#[test]
fn bytes_are_put_as_one_block_blob_and_read_back_within_a_bound() {
    let signed = signed();
    let upload = signed.upload(b"bytes".to_vec(), "application/octet-stream");
    assert_eq!(upload.method, Method::Put);
    assert_eq!(
        upload.url.expose().as_str(),
        signed.expose().expose().as_str()
    );
    assert_eq!(header(&upload, "x-ms-blob-type"), "BlockBlob");
    assert_eq!(header(&upload, "content-type"), "application/octet-stream");
    assert_eq!(upload.body, b"bytes");
    let download = signed.download(1024);
    assert_eq!((download.method, download.most), (Method::Get, Some(1024)));
    assert_eq!(download.body, b"");
}

#[test]
fn a_lookup_answers_the_entry_or_none() {
    let hit = read_lookup(&answer(
        200,
        r#"{"ok":true,"signed_download_url":"https://blob.example/x?sig=s","matched_key":"deps-1"}"#,
    ))
    .unwrap()
    .unwrap();
    assert_eq!(hit.key(), "deps-1");
    assert_eq!(hit.address().origin(), "https://blob.example");
    let camel = read_lookup(&answer(
        200,
        r#"{"ok":true,"signedDownloadUrl":"https://blob.example/x","matchedKey":"deps-2"}"#,
    ))
    .unwrap()
    .unwrap();
    assert_eq!(camel.key(), "deps-2");
    for missed in [
        r#"{"ok":false}"#,
        r#"{"ok":false,"signed_download_url":"","matched_key":""}"#,
    ] {
        assert_eq!(read_lookup(&answer(200, missed)).unwrap(), None, "{missed}");
    }
    for unanswered in [
        r#"{"ok":true}"#,
        r#"{"ok":true,"matched_key":"k","signed_download_url":""}"#,
        "[]",
        "not json",
        // Of two values under one name another reader may keep the first.
        r#"{"ok":true,"signed_download_url":"https://blob.example/x","matched_key":"k","matched_key":"j"}"#,
    ] {
        assert_eq!(
            read_lookup(&answer(200, unanswered)).unwrap_err().reason(),
            ResultsKind::Unanswered,
            "{unanswered}"
        );
    }
    let plain = read_lookup(&answer(
        200,
        r#"{"ok":true,"signed_download_url":"http://blob.example/x","matched_key":"k"}"#,
    ));
    assert_eq!(plain.unwrap_err().reason(), ResultsKind::Address);
}

#[test]
fn an_answer_that_does_not_say_ok_is_neither_a_miss_nor_a_no() {
    let readers: [Refusal; 6] = [
        |read| read_lookup(read).unwrap_err(),
        |read| read_reserved(read).unwrap_err(),
        |read| read_finalized(read).unwrap_err(),
        |read| read_created(read).unwrap_err(),
        |read| read_artifact_finalized(read).unwrap_err(),
        |read| read_deleted(read).unwrap_err(),
    ];
    for read in readers {
        for unsaid in [
            "{}",
            r#"{"ok":null,"matched_key":"x"}"#,
            r#"{"ok":"true"}"#,
            r#"{"ok":0}"#,
            r#"{"message":"cache write denied: read-only token"}"#,
        ] {
            let error = read(&answer(200, unsaid));
            assert_eq!(error.reason(), ResultsKind::Unsaid, "{unsaid}");
            assert_eq!((error.field(), error.fault()), (Some("ok"), None));
        }
    }
}

#[test]
fn an_address_refused_says_which_field_held_it_and_what_is_wrong_with_it() {
    let refused = |read: Refusal, name: &str, url: &str| {
        let body = json!({ "ok": true, "matched_key": "k", name: url }).to_string();
        read(&answer(200, &body))
    };
    let readers: [(&str, Refusal); 4] = [
        ("signed_download_url", |read| read_lookup(read).unwrap_err()),
        ("signed_upload_url", |read| read_reserved(read).unwrap_err()),
        ("signed_upload_url", |read| read_created(read).unwrap_err()),
        ("signed_url", |read| read_address(read).unwrap_err()),
    ];
    for (name, read) in readers {
        for (url, fault) in [
            ("http://blob.example/x", Fault::Plain),
            ("https://user:hunter2@blob.example/x", Fault::Login),
            ("https://blob.example/x#y", Fault::Fragment),
            ("ftp://blob.example/x", Fault::Scheme),
        ] {
            let error = refused(read, name, url);
            assert_eq!(error.reason(), ResultsKind::Address, "{name} {url}");
            assert_eq!((error.field(), error.fault()), (Some(name), Some(fault)));
            assert_eq!(
                error.to_string(),
                format!("the address the results service answered as {name} is refused: {fault}")
            );
        }
        let error = refused(read, name, "");
        assert_eq!(error.reason(), ResultsKind::Unanswered, "{name}");
        assert_eq!((error.field(), error.fault()), (Some(name), None));
    }
}

#[test]
fn an_answer_that_is_not_its_method_s_says_which_field_is_not() {
    let hit = r#"{"ok":true,"signed_download_url":"https://blob.example/x"}"#;
    let error = read_lookup(&answer(200, hit)).unwrap_err();
    assert_eq!(error.field(), Some("matched_key"));
    assert_eq!(
        error.to_string(),
        "the results service answered with what its method does not, at matched_key"
    );
    let whole = read_lookup(&answer(200, "[]")).unwrap_err();
    assert_eq!((whole.field(), whole.fault()), (None, None));
    assert_eq!(
        whole.to_string(),
        "the results service answered with what its method does not"
    );
    for (listed, field) in [
        ("{}", "artifacts"),
        (r#"{"artifacts":{}}"#, "artifacts"),
        (r#"{"artifacts":[1]}"#, "artifacts"),
        (r#"{"artifacts":[{"database_id":"1"}]}"#, "name"),
        (r#"{"artifacts":[{"name":"report"}]}"#, "database_id"),
        (
            r#"{"artifacts":[{"database_id":"0","name":"report"}]}"#,
            "database_id",
        ),
    ] {
        let error = read_listed(&answer(200, listed)).unwrap_err();
        assert_eq!(error.field(), Some(field), "{listed}");
    }
}

#[test]
fn a_reservation_answers_where_to_put_or_why_nothing_is_put() {
    let upload = read_reserved(&answer(
        200,
        r#"{"ok":true,"signed_upload_url":"https://blob.example/u?sig=s"}"#,
    ))
    .unwrap();
    assert!(
        matches!(upload, Reservation::Upload(signed) if signed.origin() == "https://blob.example")
    );
    assert_eq!(
        read_reserved(&answer(409, "{}")).unwrap(),
        Reservation::Taken
    );
    assert_eq!(
        read_reserved(&answer(200, r#"{"ok":false,"message":"already exists"}"#)).unwrap(),
        Reservation::Taken
    );
    assert_eq!(
        read_reserved(&answer(200, r#"{"ok":false}"#)).unwrap(),
        Reservation::Taken
    );
    assert_eq!(
        read_reserved(&answer(
            200,
            r#"{"ok":false,"message":"cache write denied: read-only token"}"#
        ))
        .unwrap(),
        Reservation::Denied
    );
    assert_eq!(
        read_reserved(&answer(200, r#"{"ok":true}"#))
            .unwrap_err()
            .reason(),
        ResultsKind::Unanswered
    );
}

#[test]
fn what_is_kept_answers_its_id_written_as_text_or_as_a_number() {
    let readers: [(Reader, &str, &str); 3] = [
        (read_finalized, "entry_id", "entryId"),
        (read_artifact_finalized, "artifact_id", "artifactId"),
        (read_deleted, "artifact_id", "artifactId"),
    ];
    for (read, name, camel) in readers {
        for (body, id) in [
            (json!({ "ok": true, name: "77" }), 77),
            (json!({ "ok": true, camel: 78 }), 78),
            (json!({ "ok": true, name: "1" }), 1),
            (json!({ "ok": true, name: u64::MAX.to_string() }), u64::MAX),
        ] {
            let done = read(&answer(200, &body.to_string())).unwrap();
            assert_eq!((done, done.id()), (Done::Id(id), Some(id)), "{body}");
        }
        let refused = read(&answer(200, r#"{"ok":false,"message":"too large"}"#));
        assert_eq!(refused.unwrap_err().reason(), ResultsKind::NotKept);
    }
}

#[test]
fn what_is_kept_is_kept_where_its_id_cannot_be_read() {
    for unnamed in [
        json!({ "ok": true }),
        json!({ "ok": true, "entry_id": null }),
        json!({ "ok": true, "entry_id": "-1" }),
        json!({ "ok": true, "entry_id": "" }),
        // A sign is no digit, though Rust's own reading of a number takes
        // a `+`.
        json!({ "ok": true, "entry_id": "+5" }),
        json!({ "ok": true, "entry_id": "99999999999999999999" }),
        json!({ "ok": true, "entry_id": -1 }),
        json!({ "ok": true, "entry_id": true }),
        // Protobuf's default, which it writes for a field not set.
        json!({ "ok": true, "entry_id": "0" }),
        json!({ "ok": true, "entry_id": 0 }),
        // The id of an artifact is no entry's.
        json!({ "ok": true, "artifact_id": "5" }),
    ] {
        let done = read_finalized(&answer(200, &unnamed.to_string())).unwrap();
        assert_eq!((done, done.id()), (Done::Unnamed, None), "{unnamed}");
    }
}

#[test]
fn an_artifact_made_answers_where_to_put_it() {
    let signed = read_created(&answer(
        200,
        r#"{"ok":true,"signed_upload_url":"https://blob.example/a?sig=s"}"#,
    ))
    .unwrap();
    assert_eq!(signed.origin(), "https://blob.example");
    assert_eq!(
        read_created(&answer(200, r#"{"ok":false}"#))
            .unwrap_err()
            .reason(),
        ResultsKind::NotKept
    );
    let address = read_address(&answer(200, r#"{"signed_url":"https://blob.example/d"}"#));
    assert_eq!(address.unwrap().origin(), "https://blob.example");
    assert_eq!(
        read_address(&answer(200, "{}")).unwrap_err().reason(),
        ResultsKind::Unanswered
    );
}

#[test]
fn a_listing_answers_each_artifact() {
    let listed = read_listed(&answer(
        200,
        r#"{"artifacts":[
            {"workflow_run_backend_id":"r","database_id":"11","name":"report","size":"20","digest":"sha256:ab","created_at":"2026-01-01T00:00:00Z"},
            {"databaseId":12,"name":"logs","digest":null}
        ]}"#,
    ))
    .unwrap();
    assert_eq!(listed.len(), 2);
    assert_eq!(
        (
            listed[0].id(),
            listed[0].name(),
            listed[0].size(),
            listed[0].digest()
        ),
        (11, "report", Some(20), Some("sha256:ab"))
    );
    assert_eq!(
        (
            listed[1].id(),
            listed[1].name(),
            listed[1].size(),
            listed[1].digest()
        ),
        (12, "logs", None, None)
    );
    let empty = r#"{"artifacts":[{"database_id":"13","name":"empty","size":"0"}]}"#;
    let empty = read_listed(&answer(200, empty)).unwrap();
    assert_eq!(empty[0].size(), Some(0), "one written as empty is empty");
    assert_eq!(
        read_listed(&answer(200, r#"{"artifacts":[]}"#)).unwrap(),
        []
    );
    for unanswered in [
        "{}",
        r#"{"artifacts":null}"#,
        r#"{"artifacts":{}}"#,
        r#"{"artifacts":[1]}"#,
        r#"{"artifacts":[{}]}"#,
    ] {
        assert_eq!(
            read_listed(&answer(200, unanswered)).unwrap_err().reason(),
            ResultsKind::Unanswered,
            "{unanswered}"
        );
    }
}

#[test]
fn a_refusal_keeps_its_status_and_what_was_said_withheld() {
    let token = ["ghp", "_0123456789abcdef", "ABCDEF0123456789abcd"].concat();
    let said = format!(r#"{{"msg":"Bad credentials","token":"{token}"}}"#);
    let error = read_lookup(&answer(401, &said)).unwrap_err();
    assert_eq!(
        (error.reason(), error.status()),
        (ResultsKind::Refused, Some(401))
    );
    assert!(!error.said().unwrap().as_str().contains(&token));
    assert!(
        error
            .to_string()
            .starts_with("the results service refused the request (401): ")
    );
    // The call's refusal is beneath, and no client's account of a silence.
    let beneath = std::error::Error::source(&error);
    assert!(beneath.is_some());
    assert_eq!(
        beneath
            .and_then(|beneath| beneath.downcast_ref::<CallError>())
            .map(CallError::status),
        Some(401)
    );
    assert_eq!(error.unanswered_by(), None);
    let long = answer(200, &"x".repeat(10)).within(4);
    let refused = read_finalized(&long).unwrap_err();
    assert_eq!(
        (refused.reason(), refused.most()),
        (ResultsKind::TooLong, Some(4))
    );
    assert_eq!(
        refused.to_string(),
        "the results service answered with more than is read, which is 4 bytes (200)"
    );
    let mut html = answer(200, "{}");
    html.headers
        .add("Content-Type", SecretText::plain("text/html"));
    assert_eq!(
        read_listed(&html).unwrap_err().reason(),
        ResultsKind::Unanswered
    );
}

#[test]
fn nothing_answering_is_unreachable() {
    let url = SecretText::plain("https://results.example");
    let http = HttpError::new(UnansweredKind::Unconnected, &url, "down");
    let error = ResultsError::from(http.clone());
    assert_eq!(error.reason(), ResultsKind::Unreachable);
    assert_eq!(error.unanswered_by(), Some(&http));
    assert_eq!(
        std::error::Error::source(&error).map(ToString::to_string),
        Some(http.to_string())
    );
    assert_eq!(
        (error.status(), error.said(), error.most()),
        (None, None, None)
    );
    assert!(
        error
            .to_string()
            .starts_with("the results service went unanswered: ")
    );
}

#[test]
fn every_kind_has_its_name_and_its_sentence() {
    for (kind, name) in [
        (ResultsKind::NotSet, "not_set"),
        (ResultsKind::BadToken, "bad_token"),
        (ResultsKind::Address, "address"),
        (ResultsKind::NoRun, "no_run"),
        (ResultsKind::Refused, "refused"),
        (ResultsKind::TooLong, "too_long"),
        (ResultsKind::Unanswered, "unanswered"),
        (ResultsKind::Unsaid, "unsaid"),
        (ResultsKind::NotKept, "not_kept"),
        (ResultsKind::Unreachable, "unreachable"),
    ] {
        let error = ResultsError::new(kind);
        assert_eq!((error.reason(), error.kind()), (kind, name));
        assert_eq!((error.status(), error.said()), (None, None));
        assert_eq!((error.field(), error.fault()), (None, None));
        assert!(error.unanswered_by().is_none());
        assert!(std::error::Error::source(&error).is_none());
        assert!(error.to_string().contains("the "), "{error}");
    }
    assert_eq!(
        ResultsError::new(ResultsKind::Refused).to_string(),
        "the results service refused the request"
    );
}

#[test]
fn a_field_is_named_in_lower_camel_case_too() {
    assert_eq!(camel("signed_download_url"), "signedDownloadUrl");
    assert_eq!(camel("ok"), "ok");
    assert_eq!(camel(""), "");
}
