use lunarlight_encoding::encode_base64;

use super::*;
use crate::models::Model;
use crate::testing::{configuration, root};

/// The kind a configuration with `more` members is refused with.
fn refused(more: &str) -> &'static str {
    RelyingParty::from_json(configuration(more).as_bytes())
        .unwrap_err()
        .kind()
}

#[test]
fn a_relying_party_has_safe_defaults() {
    let party = RelyingParty::from_json(configuration("").as_bytes()).unwrap();
    assert_eq!(party.id(), "example.org");
    assert_eq!(party.origins(), ["https://example.org"]);
    assert_eq!(party.algorithms(), ALGORITHMS);
    assert_eq!(party.user_verification, Requirement::Required);
    assert_eq!(party.discoverable, Requirement::Preferred);
    assert_eq!(party.formats, [Format::None, Format::Packed]);
    assert_eq!(party.counter, Counter::Increasing);
    assert_eq!(party.backup, Backup::Allowed);
    assert_eq!(party.lifetime, LIFETIME);
    assert_eq!(party.top_origins, [] as [String; 0]);
    assert_eq!(
        RelyingParty::builder("example.org", "Example")
            .origin("https://example.org")
            .build(),
        Ok(party)
    );
}

#[test]
fn a_relying_party_says_which_models_it_takes() {
    let models = Models::new().and(Model::of_aaguid([7; 16], &[root()]));
    let party = RelyingParty::builder("example.org", "Example")
        .origin("https://example.org")
        .formats(&[Format::Packed])
        .models(models.clone())
        .build()
        .unwrap();
    assert_eq!(party.models(), Some(&models));
    let any = RelyingParty::from_json(configuration("").as_bytes()).unwrap();
    assert_eq!(any.models(), None);
}

#[test]
fn every_setting_is_read_from_a_configuration() {
    let party = RelyingParty::from_json(
        configuration(
            r#""top_origins":["https://example.com"],"user_verification":"discouraged","discoverable":"required","algorithms":[-19,-8],"formats":["packed"],"counter":"unchecked","backup":"refused","lifetime":600,"origins":["http://localhost:3000"]"#,
        )
        .as_bytes(),
    )
    .unwrap();
    assert_eq!(party.origins(), ["http://localhost:3000"]);
    assert_eq!(party.top_origins, ["https://example.com"]);
    assert_eq!(party.user_verification, Requirement::Discouraged);
    assert_eq!(party.discoverable, Requirement::Required);
    assert_eq!(party.algorithms(), [-19, -8]);
    assert!(party.takes(Algorithm::Ed25519));
    assert!(!party.takes(Algorithm::EcdsaP256Sha256));
    assert_eq!(party.formats, [Format::Packed]);
    assert_eq!(party.counter, Counter::Unchecked);
    assert_eq!(party.backup, Backup::Refused);
    assert_eq!(party.lifetime, MOST_LIFETIME);
}

#[test]
fn a_configuration_that_could_not_hold_is_refused_when_it_is_built() {
    let cases = [
        (r#""more":1"#, "configuration"),
        (r#""origins":"https://example.org""#, "configuration"),
        (r#""origins":[1]"#, "configuration"),
        (r#""user_verification":"always""#, "configuration"),
        (r#""discoverable":true"#, "configuration"),
        (r#""algorithms":["ES256"]"#, "configuration"),
        (r#""algorithms":-7"#, "configuration"),
        (r#""counter":"none""#, "configuration"),
        (r#""backup":"no""#, "configuration"),
        (r#""lifetime":"300""#, "configuration"),
        (r#""lifetime":-1"#, "configuration"),
        (r#""origins":["https://example.org/"]"#, "origins"),
        (
            r#""origins":["https://example.org","https://example.org"]"#,
            "origins",
        ),
        (r#""origins":[]"#, "origins"),
        (
            r#""top_origins":["android:apk-key-hash:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA"]"#,
            "top_origins",
        ),
        (
            r#""top_origins":["https://a.example","https://a.example"]"#,
            "top_origins",
        ),
        (r#""algorithms":[]"#, "algorithms"),
        (r#""algorithms":[-7,-7]"#, "algorithms"),
        (r#""algorithms":[-36]"#, "algorithms"),
        (r#""algorithms":[5]"#, "algorithms"),
        (r#""algorithms":[-65535]"#, "algorithms"),
        (r#""formats":[]"#, "formats"),
        (r#""formats":["none","none"]"#, "formats"),
        (r#""formats":["android-safetynet"]"#, "formats"),
        (r#""formats":[1]"#, "configuration"),
        (r#""lifetime":29"#, "lifetime"),
        (r#""lifetime":601"#, "lifetime"),
        (r#""lifetime":4294967296"#, "lifetime"),
    ];
    for (more, kind) in cases {
        assert_eq!(refused(more), kind, "{more}");
    }
    for json in [
        "[]",
        "{",
        // A member written twice is read as its first by some readers and as
        // its last by others, so it is read as neither.
        r#"{"id":"example.org","name":"Example","origins":["https://example.org"],"origins":["http://localhost:3000"]}"#,
        r#"{"name":"Example","origins":["https://example.org"]}"#,
        r#"{"id":"example.org","origins":["https://example.org"]}"#,
        r#"{"id":1,"name":"Example","origins":["https://example.org"]}"#,
    ] {
        assert_eq!(
            RelyingParty::from_json(json.as_bytes()).unwrap_err().kind(),
            "configuration",
            "{json}"
        );
    }
}

#[test]
fn a_configuration_is_read_to_its_most_bytes_and_a_party_by_its_names() {
    let long = format!(
        r#"{{"id":"example.org","name":"{}","origins":["https://example.org"]}}"#,
        "n".repeat(MOST_CONFIGURATION_BYTES)
    );
    assert_eq!(
        RelyingParty::from_json(long.as_bytes()).unwrap_err().kind(),
        "configuration"
    );
    // A configuration of the most bytes is read, and one a byte longer is not.
    let json = configuration("");
    let longest = format!(
        "{json}{}",
        " ".repeat(MOST_CONFIGURATION_BYTES - json.len())
    );
    assert!(RelyingParty::from_json(longest.as_bytes()).is_ok());
    assert_eq!(
        RelyingParty::from_json(format!("{longest} ").as_bytes())
            .unwrap_err()
            .kind(),
        "configuration"
    );
    let built = |id: &str, name: &str| {
        RelyingParty::builder(id, name)
            .origin("https://example.org")
            .build()
            .map_err(|error| error.kind())
    };
    assert_eq!(built("Example.org", "Example"), Err("rp_id"));
    assert_eq!(built("example.org", ""), Err("user"));
    assert_eq!(
        built("example.org", &"n".repeat(MOST_NAME_BYTES + 1)),
        Err("user")
    );
    built("example.org", &"n".repeat(MOST_NAME_BYTES)).unwrap();
    assert_eq!(
        RelyingParty::builder("example.org", "Example").build(),
        Err(Error::new(Kind::Origins))
    );
    let lived = |seconds| {
        RelyingParty::builder("example.org", "Example")
            .origin("https://example.org")
            .lifetime(seconds)
            .build()
            .map(|party| party.lifetime)
    };
    assert_eq!(lived(FEWEST_LIFETIME), Ok(FEWEST_LIFETIME));
}

#[test]
fn each_setting_is_named_as_the_options_and_a_configuration_name_it() {
    for (level, name) in [
        (Requirement::Required, "required"),
        (Requirement::Preferred, "preferred"),
        (Requirement::Discouraged, "discouraged"),
    ] {
        assert_eq!(level.name(), name);
        assert_eq!(Requirement::named(name), Some(level));
    }
    for (rule, name) in [
        (Counter::Increasing, "increasing"),
        (Counter::Unchecked, "unchecked"),
    ] {
        assert_eq!(rule.name(), name);
        assert_eq!(Counter::named(name), Some(rule));
    }
    for (rule, name) in [(Backup::Allowed, "allowed"), (Backup::Refused, "refused")] {
        assert_eq!(rule.name(), name);
        assert_eq!(Backup::named(name), Some(rule));
    }
    for (format, name, chained) in [
        (Format::None, "none", false),
        (Format::Packed, "packed", false),
        (Format::Tpm, "tpm", true),
        (Format::AndroidKey, "android-key", true),
        (Format::FidoU2f, "fido-u2f", true),
        (Format::Apple, "apple", true),
        (Format::Compound, "compound", false),
    ] {
        assert_eq!(format.name(), name);
        assert_eq!(Format::named(name), Some(format));
        assert_eq!(format.chained(), chained, "{name}");
    }
    for (rule, name) in [
        (Unrooted::Refused, "refused"),
        (Unrooted::Allowed, "allowed"),
    ] {
        assert_eq!(rule.name(), name);
        assert_eq!(Unrooted::named(name), Some(rule));
    }
    for (rule, name) in [
        (UnnamedTop::Refused, "refused"),
        (UnnamedTop::Allowed, "allowed"),
    ] {
        assert_eq!(rule.name(), name);
        assert_eq!(UnnamedTop::named(name), Some(rule));
    }
    assert_eq!(UnnamedTop::ALL, [UnnamedTop::Refused, UnnamedTop::Allowed]);
    for (rule, name) in [
        (Keystore::Hardware, "hardware"),
        (Keystore::Software, "software"),
    ] {
        assert_eq!(rule.name(), name);
        assert_eq!(Keystore::named(name), Some(rule));
    }
    assert_eq!(Requirement::named("Required"), None);
    assert_eq!(Requirement::named(""), None);
    assert_eq!(Format::named("android-safetynet"), None);
}

#[test]
fn a_format_s_roots_are_its_own_and_are_given_once() {
    let party = RelyingParty::builder("example.org", "Example")
        .origin("https://example.org")
        .formats(&[Format::None, Format::Packed, Format::Tpm])
        .roots(Format::Tpm, &[root()])
        .roots(Format::Packed, &[root()])
        .roots(Format::Packed, &[])
        .build()
        .unwrap();
    assert_eq!(party.roots(Format::Tpm), [root()]);
    assert_eq!(party.roots(Format::Packed), []);
    assert_eq!(party.roots(Format::Apple), []);
    assert_eq!(party.unrooted, Unrooted::Refused);
    assert_eq!(party.unnamed_top, UnnamedTop::Refused);
    assert_eq!(party.keystore, Keystore::Hardware);
    let built = |builder: Builder| builder.build().map(|_| ()).map_err(|error| error.kind());
    let base = || RelyingParty::builder("example.org", "Example").origin("https://example.org");
    assert_eq!(built(base().roots(Format::None, &[root()])), Err("roots"));
    assert_eq!(built(base().roots(Format::Apple, &[root()])), Err("roots"));
    // A compound statement's chains are checked to the roots of their own
    // formats, so none are given for it.
    let compound = || base().formats(&[Format::Packed, Format::Compound]);
    assert_eq!(built(compound()), Ok(()));
    assert_eq!(
        built(compound().roots(Format::Compound, &[root()])),
        Err("roots")
    );
    // Alone, it takes nothing.
    assert_eq!(built(base().formats(&[Format::Compound])), Err("formats"));
    assert_eq!(built(base().formats(&[])), Err("formats"));
    assert_eq!(
        built(base().roots(Format::Packed, &[root(), root()])),
        Err("roots")
    );
    assert_eq!(built(base().formats(&[Format::FidoU2f])), Err("roots"));
    assert_eq!(
        built(
            base()
                .formats(&[Format::FidoU2f])
                .unrooted(Unrooted::Allowed)
                .keystore(Keystore::Software)
        ),
        Ok(())
    );
    // A format is checked before its roots.
    assert_eq!(
        built(
            base()
                .formats(&[Format::None, Format::None])
                .roots(Format::None, &[root()])
        ),
        Err("formats")
    );
}

#[test]
fn a_status_list_is_given_where_android_keys_are_taken() {
    let listed = r#"{"entries":{"ed7f905d8bd0b414d1784913170a90b6":{"status":"REVOKED"}}}"#;
    let list = StatusList::read(listed.as_bytes()).unwrap();
    let base = || {
        RelyingParty::builder("example.org", "Example")
            .origin("https://example.org")
            .unrooted(Unrooted::Allowed)
    };
    let android = base()
        .formats(&[Format::AndroidKey])
        .status_list(list.clone())
        .build()
        .unwrap();
    assert_eq!(android.status_list(), Some(&list));
    assert_eq!(base().build().unwrap().status_list(), None);
    assert_eq!(
        base()
            .status_list(list.clone())
            .build()
            .map_err(|error| error.kind()),
        Err("status_list")
    );
    let read = party_of(&format!(
        r#""formats":["android-key"],"unrooted":"allowed","status_list":{listed}"#
    ));
    assert_eq!(read.status_list(), Some(&list));
    assert_eq!(
        refused(&format!(r#""status_list":{listed}"#)),
        "status_list"
    );
    assert_eq!(refused(r#""status_list":[]"#), "configuration");
    assert_eq!(
        refused(r#""formats":["android-key"],"unrooted":"allowed","status_list":{}"#),
        "status_list"
    );
    // The roots are read before the status list.
    assert_eq!(
        refused(r#""roots":{"packed":["AA=="]},"status_list":{}"#),
        "roots"
    );
}

#[test]
fn the_browser_is_asked_for_the_attestation_only_where_a_chain_is_checked() {
    let wants = |more: &str| party_of(more).wants_chains();
    assert!(!wants(""));
    assert!(!wants(r#""formats":["packed"]"#));
    assert!(wants(r#""unrooted":"allowed""#));
    assert!(!wants(r#""unrooted":"allowed","formats":["none"]"#));
    assert!(wants(r#""formats":["none","apple"],"unrooted":"allowed""#));
    assert!(!wants(
        r#""formats":["none","compound"],"unrooted":"allowed""#
    ));
    let root = crate::testing::ROOT;
    let packed = format!(r#""roots":{{"packed":["{}"]}}"#, standard(root));
    assert!(wants(&packed));
}

/// The relying party of the examples with `more` members.
fn party_of(more: &str) -> RelyingParty {
    RelyingParty::from_json(configuration(more).as_bytes()).unwrap()
}

/// The bytes `hex` writes, in base64 with padding.
fn standard(hex: &str) -> String {
    encode_base64(&crate::testing::hex(hex))
}
