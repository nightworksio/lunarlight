use lunarlight_http::{Headers, UnansweredKind};
use lunarlight_testkit::ScriptedHttp;

use super::*;
use crate::testing::{run, verifier};

/// Where the vectors' service answers, and its certificates' lists.
const URL: &str = "https://mds.example/";
const ROOTS_LIST: &str = "http://lists.example/root.crl";
const GONE: &str = "http://lists.example/gone.crl";
const OWN_LIST: &str = "http://lists.example/authority.crl";

/// A vector of `vectors/webauthn/metadata/`.
struct Case {
    service: MetadataService,
    metadata: String,
    lists: Vec<Vec<u8>>,
    now: Timestamp,
    listed: Option<String>,
}

/// The vector `case` of `vectors/webauthn/metadata/`.
fn case(case: &str) -> Case {
    let directory = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../vectors/webauthn/metadata"
    );
    let vectors = lunarlight_testkit::vectors::read(directory).unwrap();
    let (_, json) = vectors.iter().find(|(path, _)| path == case).unwrap();
    let vector: Value = serde_json::from_str(json).unwrap();
    let input = &vector["input"];
    let ders = |name: &str| -> Vec<Vec<u8>> {
        let listed = input[name].as_array().unwrap().iter();
        listed
            .map(|der| decode_base64(der.as_str().unwrap()).unwrap())
            .collect()
    };
    let roots: Vec<Certificate> = ders("roots")
        .iter()
        .map(|der| Certificate::read(der).unwrap())
        .collect();
    let signer = input["signer"].as_str().unwrap();
    Case {
        service: MetadataService::new(SecretText::plain(URL), signer, &roots).unwrap(),
        metadata: input["metadata"].as_str().unwrap().to_owned(),
        lists: ders("lists"),
        now: Timestamp::from_second(input["now"].as_i64().unwrap()).unwrap(),
        listed: vector["expect"]["ok"].as_str().map(ToOwned::to_owned),
    }
}

/// An answer of `status` and `body`.
fn answer(status: u16, body: impl Into<Vec<u8>>) -> Response {
    Response::new(status, Headers::new(), body)
}

/// What the service of `case` answers through `http`, where `held` is held.
fn fetched(
    case: &Case,
    http: &ScriptedHttp,
    held: Option<u32>,
) -> Result<Option<Models>, MetadataError> {
    run(case.service.fetch(http, &verifier(), held, case.now))
}

/// A client that answers the metadata of `case` and nothing after it.
fn serving(case: &Case) -> ScriptedHttp {
    ScriptedHttp::default().answering(Method::Get, URL, answer(200, case.metadata.as_str()))
}

/// The first value of the header `name` of the first request `http` sent.
fn asked(http: &ScriptedHttp, name: &str) -> Option<String> {
    let sent = http.sent();
    Some(sent[0].headers.get(name)?.expose().to_string())
}

#[test]
fn fido_s_own_service_is_known() {
    let fido = MetadataService::fido().unwrap();
    assert_eq!(fido.url, SecretText::plain("https://mds.fidoalliance.org/"));
    assert_eq!(fido.signer, "mds.fidoalliance.org");
    let root = &fido.roots[0];
    assert_eq!(root.subject().text("2.5.4.3"), Some("GlobalSign"));
    assert_eq!(
        root.subject().text("2.5.4.11"),
        Some("GlobalSign Root CA - R3")
    );
}

#[test]
fn a_service_is_given_a_root_and_none_twice() {
    let root = crate::testing::root();
    let made = |roots: &[Certificate]| {
        MetadataService::new(SecretText::plain(URL), "mds.example", roots)
            .map(|_| ())
            .map_err(|error| error.reason())
    };
    assert_eq!(made(std::slice::from_ref(&root)), Ok(()));
    assert_eq!(made(&[]), Err(Kind::Roots));
    assert_eq!(made(&[root.clone(), root]), Err(Kind::Roots));
}

#[test]
fn metadata_is_fetched_and_checked_against_the_lists_its_certificates_name() {
    let case = case("of-one-model");
    let http = serving(&case)
        // The first address that answers a list ends the search for it, and
        // one that is no `http` address is never asked.
        .answering(Method::Get, GONE, answer(404, ""))
        .answering(Method::Get, OWN_LIST, answer(200, case.lists[1].as_slice()))
        .answering(
            Method::Get,
            ROOTS_LIST,
            answer(200, case.lists[0].as_slice()),
        );
    let models = fetched(&case, &http, None).unwrap().unwrap();
    http.finish().unwrap();
    assert_eq!(Some(models.to_json()), case.listed);
    assert_eq!(models.number(), Some(77));
    assert_eq!(asked(&http, "If-None-Match"), None);
    let reads: Vec<usize> = http.sent().iter().map(Request::reads).collect();
    let list = MOST_LIST_BYTES;
    assert_eq!(reads, [MOST_METADATA_BYTES, list, list, list]);
}

#[test]
fn metadata_held_is_asked_for_only_where_it_is_newer() {
    let case = case("of-one-model");
    let unchanged = || ScriptedHttp::default().answering(Method::Get, URL, answer(304, ""));
    let http = unchanged();
    assert_eq!(fetched(&case, &http, Some(77)), Ok(None));
    assert_eq!(asked(&http, "If-None-Match").as_deref(), Some("\"77\""));
    http.finish().unwrap();
    // A service that says nothing changed to who holds nothing says nothing.
    let http = unchanged();
    let refused = fetched(&case, &http, None).unwrap_err();
    assert_eq!(refused.reason(), MetadataKind::Answered);
    assert_eq!(refused.status(), Some(304));
    http.finish().unwrap();
    let http = serving(&case)
        .answering(Method::Get, GONE, answer(200, case.lists[1].as_slice()))
        .answering(
            Method::Get,
            ROOTS_LIST,
            answer(200, case.lists[0].as_slice()),
        );
    let refused = fetched(&case, &http, Some(78)).unwrap_err();
    assert_eq!(refused.reason(), MetadataKind::Older);
    http.finish().unwrap();
}

#[test]
fn a_list_that_cannot_be_had_refuses_the_metadata() {
    let case = case("of-one-model");
    let http = serving(&case)
        .answering(Method::Get, GONE, answer(200, "no list"))
        .failing(Method::Get, OWN_LIST, UnansweredKind::TimedOut)
        .answering(
            Method::Get,
            ROOTS_LIST,
            answer(200, case.lists[0].as_slice()),
        );
    let refused = fetched(&case, &http, None).unwrap_err();
    http.finish().unwrap();
    assert_eq!(refused.reason(), MetadataKind::Chain);
    let unknown = lunarlight_crypto::x509::ChainError::RevocationUnknown;
    assert_eq!(refused.chain_error(), Some(unknown));
}

#[test]
fn no_list_is_asked_for_before_the_metadata_is_the_service_s() {
    for (name, kind) in [
        ("to-another-root", MetadataKind::Chain),
        ("signed-by-another-key", MetadataKind::Signature),
        ("signer-another", MetadataKind::Signer),
        ("of-json", MetadataKind::Unreadable),
        ("signed-under-none", MetadataKind::Algorithm),
    ] {
        let case = case(name);
        let http = serving(&case);
        let refused = fetched(&case, &http, None).unwrap_err();
        assert_eq!(refused.reason(), kind, "{name}");
        // Nothing but the metadata was asked for.
        http.finish().unwrap();
    }
}

#[test]
fn a_service_that_refuses_or_says_nothing_is_told_of() {
    let case = case("of-one-model");
    let headers = Headers::received([("Retry-After", "120")]);
    let busy = Response::new(429, headers, "");
    let http = ScriptedHttp::default().answering(Method::Get, URL, busy);
    let refused = fetched(&case, &http, None).unwrap_err();
    assert_eq!(refused.reason(), MetadataKind::Answered);
    assert_eq!(refused.status(), Some(429));
    let wait = std::time::Duration::from_secs(120);
    assert_eq!(refused.retry_after(), Some(wait));
    http.finish().unwrap();
    let http = ScriptedHttp::default().failing(Method::Get, URL, UnansweredKind::Broken);
    let refused = fetched(&case, &http, None).unwrap_err();
    let broken = MetadataKind::Unanswered(UnansweredKind::Broken);
    assert_eq!(refused.reason(), broken);
    http.finish().unwrap();
    for (most, clause) in [(4, ", which is 4 bytes"), (1, ", which is 1 byte")] {
        let long = answer(200, "12345").within(most);
        let http = ScriptedHttp::default().answering(Method::Get, URL, long);
        let refused = fetched(&case, &http, None).unwrap_err();
        assert_eq!(refused.reason(), MetadataKind::TooLong);
        assert_eq!(refused.most(), Some(most));
        assert!(refused.to_string().ends_with(clause), "{refused}");
        http.finish().unwrap();
    }
}

#[test]
fn metadata_and_the_models_it_lists_are_read_within_their_bounds() {
    let case = case("of-one-model");
    let checked = |metadata: &[u8]| {
        run(case.service.check(
            &verifier(),
            metadata,
            Revocation::Lists(&[]),
            None,
            case.now,
        ))
        .unwrap_err()
        .reason()
    };
    let mut long = vec![b' '; MOST_METADATA_BYTES];
    assert_eq!(checked(&long), MetadataKind::Unreadable);
    long.push(b' ');
    assert_eq!(checked(&long), MetadataKind::TooLong);
    assert_eq!(checked(&[0xff]), MetadataKind::Unreadable);
    let entries = |count: usize| {
        let entry = r#"{"statusReports":[]}"#;
        let entries = vec![entry; count].join(",");
        let payload = format!(r#"{{"no":1,"nextUpdate":"2027-01-01","entries":[{entries}]}}"#);
        read(&serde_json::from_str(&payload).unwrap())
    };
    // Nothing names them, so none is taken.
    assert_eq!(entries(MOST_MODELS).unwrap().models(), []);
    assert!(entries(MOST_MODELS + 1).is_none());
}

#[test]
fn each_report_keeps_the_day_it_took_effect_where_it_is_written_as_one() {
    let reports = r#"[
        {"status":"FIDO_CERTIFIED_L1","effectiveDate":"2026-03-01"},
        {"status":"USER_VERIFICATION_BYPASS","effectiveDate":"2026-01-01"},
        {"status":"UPDATE_AVAILABLE","effectiveDate":"2026-1-5"},
        {"status":"REVOKED"},
        {"status":"FIDO_CERTIFIED_L9","effectiveDate":"2026-01-01"},
        {"status":"REVOKED","effectiveDate":7}
    ]"#;
    let payload = format!(
        r#"{{"no":1,"nextUpdate":"2027-01-01","entries":[{{"aaguid":"30313233-3435-3637-3839-616263646566","statusReports":{reports}}}]}}"#
    );
    let models = read(&serde_json::from_str(&payload).unwrap()).unwrap();
    let kept: Vec<(ModelStatus, Option<&str>)> = models.models()[0]
        .reports()
        .iter()
        .map(|report| (report.status(), report.effective()))
        .collect();
    assert_eq!(
        kept,
        [
            (ModelStatus::UpdateAvailable, None),
            (ModelStatus::Revoked, None),
            (ModelStatus::UserVerificationBypass, Some("2026-01-01")),
            (ModelStatus::FidoCertifiedL1, Some("2026-03-01")),
        ]
    );
}

#[test]
fn a_verifier_that_checks_no_signature_takes_no_metadata() {
    let case = case("of-one-model");
    let refusing = lunarlight_testkit::FakeCrypto::new();
    let lists: Vec<RevocationList> = case
        .lists
        .iter()
        .map(|der| RevocationList::read(der).unwrap())
        .collect();
    let refused = run(case.service.check(
        &refusing,
        case.metadata.as_bytes(),
        Revocation::Lists(&lists),
        None,
        case.now,
    ));
    assert_eq!(refused.unwrap_err().reason(), MetadataKind::Chain);
}

#[test]
fn a_service_is_shown_without_the_query_of_its_url() {
    let url = SecretText::plain("https://mds.example/?token=given");
    let service =
        MetadataService::new(url, "mds.example", &[root(METADATA_ROOT).unwrap()]).unwrap();
    let shown = format!("{service:?}");
    assert!(
        shown.starts_with(
            r#"MetadataService { url: "https://mds.example/?[REDACTED]", signer: "mds.example", roots: ["#
        ),
        "{shown}"
    );
    assert!(
        shown.ends_with("anchor: Certificate, overdue: Refused }"),
        "{shown}"
    );
}

/// Why `service` refuses the metadata of `case` with no list at `now`, or
/// the models it lists.
fn unlisted(
    service: &MetadataService,
    case: &Case,
    now: Timestamp,
) -> Result<Models, MetadataKind> {
    let metadata = case.metadata.as_bytes();
    run(service.check(&verifier(), metadata, Revocation::Unchecked, None, now))
        .map_err(|error| error.reason())
}

#[test]
fn metadata_overdue_is_taken_where_the_service_says_so_and_its_models_vouch() {
    let case = case("of-one-model");
    // Its next issue is due on 1 July 2026, and its certificates hold on.
    let late = Timestamp::from_second(1_785_000_000).unwrap();
    assert_eq!(
        unlisted(&case.service, &case, late),
        Err(MetadataKind::Expired)
    );
    let service = case.service.clone().overdue(Overdue::Allowed);
    let models = unlisted(&service, &case, late).unwrap();
    assert!(!models.stands_at(late));
    assert_eq!(models, models.clone().overdue(Overdue::Allowed));
    // One on time keeps the choice too, as the day it is due will come.
    let early = unlisted(&service, &case, case.now).unwrap();
    assert_eq!(early, models);
    assert_ne!(early, unlisted(&case.service, &case, case.now).unwrap());
}

#[test]
fn a_root_trusted_for_its_name_and_key_ends_the_chain_where_it_stands() {
    let case = case("of-one-model");
    let root = case.service.roots.clone();
    let compact = token(case.metadata.as_bytes()).unwrap();
    let chain = compact.certificates().unwrap();
    let longer = [&chain[..], &root, &chain[..1]].concat();
    let named = case.service.clone().anchored_at(Anchor::NameAndKey);
    assert_eq!(named.below_the_root(longer.clone()), chain);
    assert_eq!(named.below_the_root(chain.clone()), chain);
    assert_eq!(case.service.below_the_root(longer.clone()), longer);
    // The service's own certificate is never its own root.
    let own = MetadataService {
        roots: vec![chain[0].clone()],
        ..named.clone()
    };
    assert_eq!(own.below_the_root(chain.clone()), chain);
}

#[test]
fn how_a_model_is_attached_is_read_where_it_is_written_as_fido_writes_it() {
    let hinted = |hints: &str| {
        let payload = format!(
            r#"{{"no":1,"nextUpdate":"2027-01-01","entries":[{{"aaguid":"30313233-3435-3637-3839-616263646566","statusReports":[],"metadataStatement":{{"attestationRootCertificates":[]{hints}}}}}]}}"#
        );
        let models = read(&serde_json::from_str(&payload).unwrap()).unwrap();
        models.models()[0].attachments().to_vec()
    };
    assert_eq!(
        hinted(r#","attachmentHint":["wired","external","nfc","a wire",7,"nfc"]"#),
        [Attachment::External, Attachment::Wired, Attachment::Nfc]
    );
    assert_eq!(hinted(r#","attachmentHint":"internal""#), []);
    assert_eq!(hinted(""), []);
}
