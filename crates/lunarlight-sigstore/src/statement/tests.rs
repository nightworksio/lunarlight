use serde_json::json;

use super::*;

const A: &str = "ca978112ca1bbdcafac231b39a23dc4da786eff8147c4e72b9807785afee48bb";

#[test]
fn an_artifact_is_known_by_the_three_digests_of_its_bytes() {
    let artifact = Artifact::of(b"a");
    assert_eq!(artifact.0["sha256"], A);
    assert_eq!(artifact.0["sha384"].len(), 96);
    assert_eq!(artifact.0["sha512"].len(), 128);
    assert_eq!(artifact.0.len(), 3);
}

#[test]
fn a_digest_is_written_in_full_and_in_lower_case() {
    let digested = |text: &str| Artifact::digested(text);
    let own = digested(&format!("sha256:{A}")).unwrap();
    assert_eq!(own.0, BTreeMap::from([("sha256".to_owned(), A.to_owned())]));
    assert!(digested(&format!("sha384:{}", "0".repeat(96))).is_some());
    assert!(digested(&format!("sha512:{}", "0".repeat(128))).is_some());
    for refused in [
        A.to_owned(),
        format!("sha1:{}", "0".repeat(40)),
        format!("sha512:{A}"),
        format!("sha256:{}", &A[2..]),
        format!("sha256:{}", A.to_uppercase()),
        format!("sha256:{}zz", &A[2..]),
    ] {
        assert_eq!(digested(&refused), None, "{refused}");
    }
}

#[test]
fn digests_are_an_artifacts_where_one_is_and_none_differs() {
    let artifact = Artifact::of(b"a");
    let is = |digests: &[(&str, &str)]| {
        let digests = digests.iter();
        let digests = digests.map(|(name, hex)| ((*name).to_owned(), (*hex).to_owned()));
        artifact.is(&digests.collect())
    };
    assert!(is(&[("sha256", A)]));
    assert!(is(&[("sha256", A), ("gitCommit", "ab")]));
    assert!(!is(&[("sha256", A), ("sha512", "ab")]));
    assert!(!is(&[("gitCommit", A)]));
    assert!(!is(&[]));
}

fn statement(predicate_type: &str, predicate: &Value) -> Statement {
    let written = json!({
        "_type": "https://in-toto.io/Statement/v1",
        "subject": [{ "name": "a", "uri": "https://a.example", "digest": { "sha256": A } }],
        "predicateType": predicate_type,
        "predicate": predicate,
    });
    Statement::read(&serde_json::to_vec(&written).unwrap()).unwrap()
}

#[test]
fn a_statement_says_what_it_says_of_its_subjects() {
    let read = statement("https://a.example/type", &json!({ "a": 1 }));
    assert_eq!(read.predicate_type(), "https://a.example/type");
    assert_eq!(read.predicate(), &json!({ "a": 1 }));
    let [subject] = read.subjects() else {
        panic!("one subject was written");
    };
    assert_eq!(subject.name(), Some("a"));
    assert_eq!(subject.uri(), Some("https://a.example"));
    assert_eq!(subject.digests()["sha256"], A);
    assert_eq!(
        format!("{read:?}"),
        r#"Statement { subjects: 1, predicate_type: "https://a.example/type", .. }"#
    );
    assert_eq!(statement("a", &Value::Null).predicate(), &Value::Null);
}

#[test]
fn a_predicate_is_an_object() {
    let written = json!({
        "_type": "https://in-toto.io/Statement/v1",
        "subject": [{ "digest": { "sha256": A } }],
        "predicateType": "a",
        "predicate": [],
    });
    assert_eq!(
        Statement::read(&serde_json::to_vec(&written).unwrap()),
        None
    );
}

#[test]
fn provenance_is_read_of_slsas_two_versions_and_no_other() {
    let predicate = json!({
        "buildDefinition": {
            "buildType": "type",
            "resolvedDependencies": [{ "uri": "git+a", "digest": { "gitCommit": "ab" } }],
        },
        "runDetails": { "builder": { "id": "builder" } },
    });
    let read = statement(SLSA_PROVENANCE_V1, &predicate);
    let provenance = read.provenance().unwrap();
    assert_eq!(provenance.builder(), "builder");
    assert_eq!(provenance.build_type(), "type");
    let [material] = provenance.materials() else {
        panic!("one material was written");
    };
    assert_eq!(material.uri(), Some("git+a"));
    assert_eq!(material.name(), None);

    assert_eq!(
        statement(SLSA_PROVENANCE_V0_2, &predicate).provenance(),
        None
    );
    assert_eq!(
        statement("https://a.example", &predicate).provenance(),
        None
    );
    let older = json!({ "builder": { "id": "b" }, "buildType": "t" });
    let older = statement(SLSA_PROVENANCE_V0_2, &older)
        .provenance()
        .unwrap();
    assert_eq!((older.builder(), older.build_type()), ("b", "t"));
    assert_eq!(older.materials(), []);
    let odd = json!({ "builder": { "id": "b" }, "buildType": "t", "materials": 1 });
    assert_eq!(statement(SLSA_PROVENANCE_V0_2, &odd).provenance(), None);
}
