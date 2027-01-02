//! The shared vectors of `vectors/sigstore/`, run through this crate.
//!
//! # The shape of a vector
//!
//! A case's kind is told by its first directory. Every `input` has `root`,
//! a trusted root as JSON text; `issuer` and `subject`, the identity
//! expected, each word for word; and `now`, the moment of checking in
//! seconds since 1970. It may have `claims`, what Fulcio is to say of the
//! identity, a text by the claim's name; and `without_a_log` and
//! `without_certificate_transparency`, `true` where the check asks for no
//! log or no certificate timestamp. And it may have `timed_by`, `entered_as`
//! and `written_as`, the names of the sources of time, the kinds of entry and
//! the versions of a bundle that count, each a list.
//!
//! - `message/…`: `bundle`, as JSON text, is checked over `message`, a text
//!   whose UTF-8 bytes were signed.
//! - `statement/…`: `bundle`, as JSON text, is checked as an attestation of
//!   `artifact`, a text whose UTF-8 bytes it is, or of `digest`, written as
//!   `sha256:<hex>`.
//! - `image/…`: `annotations`, those of a layer cosign keeps, are checked
//!   as a signature of the image `digest` over `payload`, the layer's text.
//! - `attestation/…`: `annotations` and `layer`, the text of an envelope
//!   cosign keeps, are checked as an attestation of the image `digest`.
//!
//! `expect` is `{ "ok": { "issuer", "subject", "subject_kind", "times" } }`:
//! who signed, which kind of name that is, and the moments by which they had, in seconds since 1970, a timestamp
//! authority's first. An attestation adds `predicate_type` and
//! `provenance`, `{ "builder", "build_type", "materials" }` with the URI of
//! each material, or `null` where the statement is no provenance of SLSA's.
//!
//! An error is its kind, as `Kind::name` writes it: `{ "error" }`. Where the
//! error says who signed in place of the identity expected, as it does only
//! of a signature that holds and is of what was asked about, `issuer` and
//! `subject` are beside it, those of the identity that signed.

#[cfg(test)]
mod runner {
    use std::collections::BTreeMap;

    use jiff::Timestamp;
    use lunarlight_crypto_rustcrypto::RustCrypto;
    use lunarlight_sigstore::{
        Artifact, Attested, Bundle, BundleVersion, Check, Claim, EntryKind, Error, Expected,
        Resource, Rule, TimeSource, TrustedRoot, Verified,
    };
    use lunarlight_testkit::answered;
    use lunarlight_testkit::vectors::Vector;
    use serde_json::{Value as Json, json};

    fn text<'a>(input: &'a Json, name: &str) -> &'a str {
        let held = input.get(name).and_then(Json::as_str);
        held.unwrap_or_else(|| panic!("{name} is no text"))
    }

    fn claim(name: &str) -> Claim {
        match name {
            "runner_environment" => Claim::RunnerEnvironment,
            "source_repository_uri" => Claim::SourceRepositoryUri,
            "source_repository_ref" => Claim::SourceRepositoryRef,
            _ => panic!("{name} is no claim a vector names"),
        }
    }

    fn expected(input: &Json) -> Expected {
        let mut expected = Expected::new(
            Rule::exactly(text(input, "issuer")),
            Rule::exactly(text(input, "subject")),
        );
        for (name, said) in input["claims"].as_object().into_iter().flatten() {
            let said = Rule::exactly(said.as_str().unwrap());
            expected = expected.claiming(claim(name), said);
        }
        expected
    }

    /// Those of `all` the list `name` of `input` has by what `named` calls
    /// them: all of them where it has no such list.
    fn counted<T: Copy>(
        input: &Json,
        name: &str,
        all: &[T],
        named: impl Fn(T) -> &'static str,
    ) -> Vec<T> {
        let Some(names) = input.get(name).and_then(Json::as_array) else {
            return all.to_vec();
        };
        let held = |said: &Json| {
            let found = all.iter().find(|one| said == named(**one));
            *found.unwrap_or_else(|| panic!("{said} is none of {name}"))
        };
        names.iter().map(held).collect()
    }

    fn annotations(input: &Json) -> BTreeMap<String, String> {
        serde_json::from_value(input["annotations"].clone()).unwrap()
    }

    fn artifact(input: &Json) -> Artifact {
        match input["artifact"].as_str() {
            Some(bytes) => Artifact::of(bytes.as_bytes()),
            None => Artifact::digested(text(input, "digest")).unwrap(),
        }
    }

    fn who(verified: &Verified) -> Json {
        let times = verified.times().iter();
        json!({
            "issuer": verified.identity().issuer(),
            "subject": verified.identity().subject(),
            "subject_kind": verified.identity().subject_kind().name(),
            "times": times.map(|at| at.as_second()).collect::<Vec<_>>(),
        })
    }

    fn what(attested: &Attested) -> Json {
        let mut told = who(attested.verified());
        let statement = attested.statement();
        told["predicate_type"] = json!(statement.predicate_type());
        told["provenance"] = statement.provenance().map_or(Json::Null, |provenance| {
            let materials = provenance.materials().iter();
            json!({
                "builder": provenance.builder(),
                "build_type": provenance.build_type(),
                "materials": materials.map(Resource::uri).collect::<Vec<_>>(),
            })
        });
        told
    }

    /// The kind of `error`, and who it says signed where it says so.
    fn refused(error: &Error) -> Json {
        let mut told = json!({ "error": error.kind() });
        if let Some(signed) = error.identity() {
            told["issuer"] = json!(signed.issuer());
            told["subject"] = json!(signed.subject());
        }
        told
    }

    fn answer_case(case: &str, input: &Json) -> Result<Json, Error> {
        let (kind, _) = case.split_once('/').unwrap();
        let bundle = match kind {
            "image" => Bundle::from_cosign_signature(&annotations(input)),
            "attestation" => {
                let layer = text(input, "layer").as_bytes();
                Bundle::from_cosign_attestation(&annotations(input), layer)
            }
            _ => Bundle::from_json(text(input, "bundle").as_bytes()),
        }?;
        let root = TrustedRoot::from_json(text(input, "root").as_bytes())?;
        let expected = expected(input);
        let now = Timestamp::from_second(input["now"].as_i64().unwrap()).unwrap();
        let times = counted(input, "timed_by", &TimeSource::ALL, TimeSource::name);
        let entries = counted(input, "entered_as", &EntryKind::ALL, EntryKind::name);
        let versions = counted(
            input,
            "written_as",
            &BundleVersion::ALL,
            BundleVersion::name,
        );
        let mut check = Check::new(&root, &expected, now)
            .timed_by(&times)
            .entered_as(&entries)
            .written_as(&versions);
        if input["without_a_log"] == true {
            check = check.without_a_log();
        }
        if input["without_certificate_transparency"] == true {
            check = check.without_certificate_transparency();
        }
        let verifier = RustCrypto::verifying();
        match kind {
            "message" => {
                let message = text(input, "message").as_bytes();
                let proved = answered(check.message(&verifier, &bundle, message));
                Ok(who(&proved.unwrap()?))
            }
            "image" => {
                let payload = text(input, "payload").as_bytes();
                let image = artifact(input);
                let proved = answered(check.image(&verifier, &bundle, payload, &image));
                Ok(who(&proved.unwrap()?))
            }
            "statement" | "attestation" => {
                let artifact = artifact(input);
                let attested = answered(check.statement(&verifier, &bundle, &artifact));
                Ok(what(&attested.unwrap()?))
            }
            _ => panic!("{kind} is no kind of vector"),
        }
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/sigstore"),
            "sigstore",
            |vector: Vector| {
                let answer = answer_case(&vector.case, &vector.input)
                    .map_or_else(|error| refused(&error), |ok| json!({ "ok": ok }));
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
