//! Who has to sign a file, and what counts as a signature.

use std::future::{Future, ready};

use lunarlight_crypto::{Algorithm, CryptoError, Verifier, VerifyingKey};
use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_testkit::{FakeKv, answered};
use lunarlight_tuf::{Client, Error, File, Kind, Repository};
use serde_json::{Value as Json, json};

use crate::made::{
    METADATA, NOW, Repo, TARGETS, at, delegated, file, id, listed, refused, signature, trusted,
};

/// The next root, in which `keys` sign for the root, `threshold` of them,
/// signed by `signers`: whether it is taken.
fn followed(keys: &[u8], threshold: u64, signers: &[u8]) -> Option<(File, Kind)> {
    let mut repo = Repo::new();
    repo.signed_by("root", &[1, 21, 22], 2);
    repo.keys.insert("root".to_owned(), vec![1, 21]);
    repo.publish(&["root"]);
    repo.signed_by("root", keys, threshold);
    repo.keys.insert("root".to_owned(), signers.to_vec());
    repo.publish(&["root"]);
    refused(repo.renew(FakeKv::default()))
}

#[test]
fn a_root_is_signed_by_the_one_before_it_and_by_itself() {
    let short = Some((File::Root, Kind::Signature));
    assert_eq!(followed(&[1, 21, 22], 2, &[1, 22]), None);
    assert_eq!(followed(&[31, 32], 2, &[1, 21, 31, 32]), None);
    // By the one before it alone, and by itself alone.
    assert_eq!(followed(&[31, 32], 2, &[1, 21, 31]), short);
    assert_eq!(followed(&[31, 32], 2, &[1, 31, 32]), short);
    assert_eq!(followed(&[1, 21, 22], 3, &[1, 22]), short);
    // A key that is nobody's counts for neither.
    assert_eq!(followed(&[1, 21, 22], 2, &[1, 40, 41]), short);
}

#[test]
fn a_first_root_that_did_not_sign_itself_is_refused_before_anything_is_asked() {
    let repo = Repo::new();
    let first = file(&repo.roles["root"], &[9]);
    let client = repo.trusting(&first, FakeKv::default());
    let renewed = answered(client.renew(at(NOW))).unwrap();
    assert_eq!(refused(renewed), Some((File::Root, Kind::Signature)));
    assert_eq!(repo.site.asked(), Vec::<String>::new());
}

#[test]
fn each_file_is_signed_by_as_many_as_the_root_asks() {
    for (name, file, before) in [
        ("timestamp", File::Timestamp, [Some(2), None, None, None]),
        ("snapshot", File::Snapshot, [Some(2), Some(2), None, None]),
        ("targets", File::Targets, [Some(2), Some(2), Some(2), None]),
    ] {
        let mut repo = Repo::new();
        repo.signed_by(name, &[31, 32, 33], 2);
        repo.keys.insert(name.to_owned(), vec![31, 40]);
        repo.publish(&["root", "targets", "snapshot", "timestamp"]);
        let store = FakeKv::default();
        let refusal = refused(repo.renew(&store));
        assert_eq!(refusal, Some((file, Kind::Signature)), "{name}");
        assert_eq!(trusted(&store), before, "{name}");
        repo.keys.insert(name.to_owned(), vec![33, 40, 31]);
        repo.publish(&["targets", "snapshot", "timestamp"]);
        assert_eq!(repo.renew(&store), Ok(()), "{name}");
    }
}

/// A role that asks for more keys than it has is one that nobody can sign
/// for, and the root that says so is a root all the same.
#[test]
fn a_role_that_asks_for_more_keys_than_it_has_is_signed_by_nobody() {
    let mut repo = Repo::new();
    repo.signed_by("snapshot", &[3], 2);
    repo.publish(&["root", "snapshot", "timestamp"]);
    let store = FakeKv::default();
    let refusal = refused(repo.renew(&store));
    assert_eq!(refusal, Some((File::Snapshot, Kind::Signature)));
    assert_eq!(trusted(&store), [Some(2), Some(2), None, None]);
}

/// Serves the timestamp with its signatures as `change` leaves them, where
/// two keys sign for it and `threshold` have to.
fn resigned(threshold: u64, change: fn(&mut Vec<Json>)) -> Option<(File, Kind)> {
    let mut repo = Repo::new();
    repo.signed_by("timestamp", &[2, 12], threshold);
    repo.publish(&["root", "timestamp"]);
    let address = repo.address("timestamp");
    let mut signed: Json = serde_json::from_slice(&repo.served(&address)).unwrap();
    change(signed["signatures"].as_array_mut().unwrap());
    repo.site.serves(&address, signed.to_string());
    refused(repo.renew(FakeKv::default()))
}

#[test]
fn a_signature_that_does_not_hold_is_none_and_spoils_no_other() {
    let short = Some((File::Timestamp, Kind::Signature));
    for wrong in ["", "00", "not hexadecimal", &"ab".repeat(64)] {
        let change = |threshold| {
            let mut repo = Repo::new();
            repo.signed_by("timestamp", &[2, 12], threshold);
            repo.publish(&["root", "timestamp"]);
            let address = repo.address("timestamp");
            let mut signed: Json = serde_json::from_slice(&repo.served(&address)).unwrap();
            signed["signatures"][0]["sig"] = json!(wrong);
            repo.site.serves(&address, signed.to_string());
            refused(repo.renew(FakeKv::default()))
        };
        assert_eq!(change(1), None, "{wrong}");
        assert_eq!(change(2), short, "{wrong}");
    }
    assert_eq!(resigned(1, Vec::clear), short);
    assert_eq!(resigned(2, |_| {}), None);
}

#[test]
fn a_key_that_signs_twice_spoils_the_file() {
    let twice = resigned(1, |signatures| signatures.push(signatures[0].clone()));
    assert_eq!(twice, Some((File::Timestamp, Kind::Malformed)));
}

/// One key under two ids, the second with a member more, is one key.
#[test]
fn a_key_listed_under_two_ids_counts_once() {
    let mut repo = Repo::new();
    let mut again = listed(2);
    again["note"] = json!("the same key");
    let root = repo.role("root");
    root["keys"][id(&again)] = again.clone();
    root["roles"]["timestamp"] = json!({
        "keyids": [id(&listed(2)), id(&again)],
        "threshold": 2,
    });
    repo.publish(&["root", "timestamp"]);
    let said = repo.roles["timestamp"].clone();
    let mut second = signature(2, &said);
    second["keyid"] = json!(id(&again));
    let both = json!({ "signed": said, "signatures": [signature(2, &said), second] });
    repo.site
        .serves(&repo.address("timestamp"), both.to_string());
    let refusal = refused(repo.renew(FakeKv::default()));
    assert_eq!(refusal, Some((File::Timestamp, Kind::Signature)));
}

/// What a key has beside its own members is part of its id.
#[test]
fn a_key_with_a_member_nobody_reads_signs_as_any() {
    let mut repo = Repo::new();
    let mut other = listed(12);
    other["keyid_hash_algorithms"] = json!(["md5"]);
    let root = repo.role("root");
    root["keys"][id(&other)] = other.clone();
    root["roles"]["timestamp"] = json!({ "keyids": [id(&other)], "threshold": 1 });
    repo.publish(&["root", "timestamp"]);
    let said = repo.roles["timestamp"].clone();
    let mut by = signature(12, &said);
    by["keyid"] = json!(id(&other));
    let signed = json!({ "signed": said, "signatures": [by] });
    repo.site
        .serves(&repo.address("timestamp"), signed.to_string());
    assert_eq!(repo.renew(FakeKv::default()), Ok(()));
}

/// A key id is a name that is unique in its file (TAP 12): a key signs
/// under any, and a client held to the older rule refuses the file.
#[test]
fn a_key_under_an_id_that_is_not_its_hash_signs_unless_ids_are_hashed() {
    for (ids_hashed, expected) in [(false, None), (true, Some((File::Root, Kind::KeyId)))] {
        let mut repo = Repo::new();
        repo.ids_hashed = ids_hashed;
        let root = repo.role("root");
        root["keys"]["a name"] = listed(12);
        root["roles"]["timestamp"] = json!({ "keyids": ["a name"], "threshold": 1 });
        repo.publish(&["root", "timestamp"]);
        let said = repo.roles["timestamp"].clone();
        let mut by = signature(12, &said);
        by["keyid"] = json!("a name");
        let signed = json!({ "signed": said, "signatures": [by] });
        repo.site
            .serves(&repo.address("timestamp"), signed.to_string());
        let refusal = refused(repo.renew(FakeKv::default()));
        assert_eq!(refusal, expected, "{ids_hashed}");
    }
}

/// A key that cannot be read is held to the rule as one that can.
#[test]
fn a_key_that_cannot_be_read_is_held_to_its_id_where_ids_are_hashed() {
    for (ids_hashed, expected) in [(false, None), (true, Some((File::Root, Kind::KeyId)))] {
        let mut repo = Repo::new();
        repo.ids_hashed = ids_hashed;
        repo.role("root")["keys"]["0".repeat(64)] = json!({
            "keytype": "sphincs",
            "scheme": "sphincs",
            "keyval": { "public": "ab" },
        });
        repo.publish(&["root"]);
        let refusal = refused(repo.renew(FakeKv::default()));
        assert_eq!(refusal, expected, "{ids_hashed}");
    }
}

/// Every key a repository lists under its hash is taken by a client held
/// to the rule, and a first root that breaks it is refused as it is handed
/// in.
#[test]
fn a_repository_of_hashed_ids_is_followed_where_ids_are_hashed() {
    let mut repo = Repo::new();
    repo.ids_hashed = true;
    repo.trusts("targets", delegated("team", 5, &["team/*"], false), 5);
    repo.has("team", "team/b.txt", b"the second");
    repo.publish(&["team", "targets", "snapshot", "timestamp"]);
    assert_eq!(
        repo.target(FakeKv::default(), "team/b.txt"),
        Ok(b"the second".to_vec())
    );

    let mut broken = Repo::new();
    broken.role("root")["keys"]["a name"] = listed(12);
    broken.publish(&["root"]);
    let first = broken.served(&format!("{METADATA}/2.root.json"));
    let refusal = refused(
        Repository::new(METADATA, TARGETS, &first).and_then(Repository::only_hashed_key_ids),
    );
    assert_eq!(refusal, Some((File::Root, Kind::KeyId)));
    assert!(Repository::new(METADATA, TARGETS, &first).is_ok());
}

/// The keys a targets file trusts other roles with are held to the rule
/// as the root's are.
#[test]
fn a_targets_file_with_a_key_under_another_id_is_refused_where_ids_are_hashed() {
    for (ids_hashed, expected) in [(false, None), (true, Some((File::Targets, Kind::KeyId)))] {
        let mut repo = Repo::new();
        repo.ids_hashed = ids_hashed;
        repo.trusts("targets", delegated("team", 5, &["team/*"], false), 5);
        repo.role("targets")["delegations"]["keys"]["a name"] = listed(13);
        repo.publish(&["targets", "snapshot", "timestamp"]);
        let refusal = refused(repo.renew(FakeKv::default()));
        assert_eq!(refusal, expected, "{ids_hashed}");
    }
}

/// A file that was kept by a client that takes any id is not trusted from
/// the store by one held to the rule: it is read again, and refused.
#[test]
fn a_kept_file_is_held_to_the_rule_of_the_client_that_reads_it() {
    let mut repo = Repo::new();
    repo.role("root")["keys"]["a name"] = listed(12);
    repo.publish(&["root"]);
    let store = FakeKv::default();
    assert_eq!(repo.renew(&store), Ok(()));
    repo.ids_hashed = true;
    assert_eq!(refused(repo.renew(&store)), Some((File::Root, Kind::KeyId)));

    let mut repo = Repo::new();
    repo.trusts("targets", delegated("team", 5, &["team/*"], false), 5);
    repo.role("targets")["delegations"]["keys"]["a name"] = listed(13);
    repo.publish(&["targets", "snapshot", "timestamp"]);
    let store = FakeKv::default();
    assert_eq!(repo.renew(&store), Ok(()));
    repo.ids_hashed = true;
    let refusal = refused(repo.renew(&store));
    assert_eq!(refusal, Some((File::Targets, Kind::KeyId)));
}

/// A key that is not one of the type it says, or of no type that is known,
/// is no reason to refuse who lists it: the other key signs.
#[test]
fn a_key_that_cannot_be_read_signs_nothing_and_spoils_nothing() {
    let pem = "-----BEGIN PUBLIC KEY-----\nAA==\n-----END PUBLIC KEY-----\n";
    for (kind, scheme, public) in [
        ("ed25519", "ed25519", json!("abcd")),
        ("ed25519", "ed25519", json!("not hexadecimal")),
        ("ed25519", "ed25519", json!(7)),
        ("ed25519", "ecdsa-sha2-nistp256", json!("ab".repeat(32))),
        ("ecdsa", "ecdsa-sha2-nistp256", json!(pem)),
        ("sphincs", "sphincs", json!("ab")),
    ] {
        for (threshold, expected) in [(1, None), (2, Some((File::Root, Kind::Signature)))] {
            let key = json!({ "keytype": kind, "scheme": scheme, "keyval": { "public": public } });
            let mut repo = Repo::new();
            let root = repo.role("root");
            let ids = [id(&listed(1)), id(&key)];
            root["roles"]["root"] = json!({ "keyids": ids, "threshold": threshold });
            root["keys"][id(&key)] = key.clone();
            repo.publish(&["root"]);
            let refusal = refused(repo.renew(FakeKv::default()));
            assert_eq!(refusal, expected, "{kind} {scheme} {public}");
        }
    }
}

/// A verifier that checks no signature.
struct Unable;

impl Verifier for Unable {
    fn verify(
        &self,
        algorithm: Algorithm,
        _key: VerifyingKey<'_>,
        _message: &[u8],
        _signature: &[u8],
    ) -> impl Future<Output = Result<bool, CryptoError>> + Send {
        ready(Err(CryptoError::Unsupported { algorithm }))
    }
}

/// A verifier that does not check a key's algorithm is not a signature that
/// does not hold: the two are mended in other places.
#[test]
fn a_verifier_that_will_not_check_is_told_apart() {
    let repo = Repo::new();
    let repository = Repository::new(METADATA, TARGETS, &repo.first()).unwrap();
    let client = Client::new(repository, &repo.site, FakeKv::default(), Unable);
    let error: Error = answered(client.renew(at(NOW))).unwrap().unwrap_err();
    let algorithm = Algorithm::Ed25519;
    let beneath = CryptoError::Unsupported { algorithm };
    assert_eq!(error.crypto(), Some(&beneath));
    assert_eq!(
        error.to_string(),
        format!("the root: one of its signatures could not be checked: {beneath}")
    );
    assert_eq!(
        refused::<()>(Err(error)),
        Some((File::Root, Kind::Unverifiable))
    );
}

/// The same keys, checked by a verifier that takes them.
#[test]
fn the_verifier_is_the_callers() {
    let repo = Repo::new();
    let repository = Repository::new(METADATA, TARGETS, &repo.first()).unwrap();
    let verifier = RustCrypto::verifying();
    let client = Client::new(repository, &repo.site, FakeKv::default(), &verifier);
    assert!(answered(client.renew(at(NOW))).unwrap().is_ok());
}
