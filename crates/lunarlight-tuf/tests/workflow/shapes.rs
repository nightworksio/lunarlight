//! Files that are not written as their role is, and addresses that are
//! none.

use lunarlight_crypto_rustcrypto::RustCrypto;
use lunarlight_testkit::{FakeKv, answered};
use lunarlight_tuf::{Client, File, Kind, Limits, Repository};
use serde_json::{Value as Json, json};

use crate::made::{METADATA, NOW, Repo, TARGETS, at, delegated, id, listed, refused};

/// Whether the role `name` is taken as `change` leaves what it says, signed
/// as it should be.
fn changed(name: &str, change: impl Fn(&mut Json)) -> Option<Kind> {
    let mut repo = Repo::new();
    if name == "targets" {
        repo.trusts("targets", delegated("a", 51, &["d/*"], false), 51);
        repo.publish(&["a"]);
    }
    change(repo.role(name));
    // It, and what lists it: a role below would write over the change.
    let lists: &[&str] = match name {
        "targets" => &["targets", "snapshot", "timestamp"],
        "snapshot" => &["snapshot", "timestamp"],
        other => &[other],
    };
    repo.publish(lists);
    refused(repo.renew(FakeKv::default())).map(|(file, kind)| {
        assert_eq!(file.name(), name);
        kind
    })
}

/// Sets the member of `said` that the JSON pointer `place` names to `value`,
/// or takes it out where that is null.
fn set(said: &mut Json, place: &str, value: &Json) {
    let (above, member) = place.rsplit_once('/').unwrap();
    let members = said.pointer_mut(above).unwrap().as_object_mut().unwrap();
    if value.is_null() {
        members.remove(member).unwrap();
    } else {
        members.insert(member.to_owned(), value.clone());
    }
}

#[test]
fn what_every_role_says_is_held_to_its_form() {
    let malformed = Some(Kind::Malformed);
    for name in ["root", "timestamp", "snapshot", "targets"] {
        for (place, value, expected) in [
            ("/_type", json!("mirrors"), malformed),
            ("/_type", json!(null), malformed),
            ("/spec_version", json!(null), malformed),
            ("/spec_version", json!("2.0.0"), Some(Kind::SpecVersion)),
            ("/spec_version", json!("10"), Some(Kind::SpecVersion)),
            ("/spec_version", json!("1.0"), None),
            ("/expires", json!(null), malformed),
            ("/expires", json!("2030-01-01T00:00:00+00:00"), malformed),
            ("/expires", json!("2030-01-01T00:00:00.5Z"), malformed),
            ("/expires", json!("2030-01-01 00:00:00Z"), malformed),
            ("/expires", json!("2030-01-01T00:00:00z"), malformed),
            ("/expires", json!("2030-13-01T00:00:00Z"), malformed),
            (
                "/x",
                json!({ "any": [true, false, null, -3, "\"\\é"] }),
                None,
            ),
            ("/x", json!(1.5), malformed),
        ] {
            let taken = changed(name, |said| set(said, place, &value));
            assert_eq!(taken, expected, "{name} {place} {value}");
        }
    }
}

/// A version is 1 at least. It is published as it is, since the next after
/// none is none.
#[test]
fn a_version_is_a_whole_number_above_zero() {
    for version in [json!(0), json!(-1), json!("1"), json!(1.0)] {
        let mut repo = Repo::new();
        repo.role("timestamp")["version"] = version.clone();
        repo.publish_as_it_is("timestamp");
        let refusal = refused(repo.renew(FakeKv::default()));
        let malformed = Some((File::Timestamp, Kind::Malformed));
        assert_eq!(refusal, malformed, "{version}");
    }
}

#[test]
fn what_one_role_says_is_held_to_its_form() {
    let malformed = Some(Kind::Malformed);
    let hash = "0".repeat(64);
    for (name, place, value) in [
        ("root", "/keys", json!(null)),
        ("root", "/keys", json!([])),
        ("root", "/roles", json!(null)),
        ("root", "/roles/snapshot", json!(null)),
        ("root", "/roles/targets/keyids", json!("all")),
        ("root", "/roles/targets/keyids", json!([1])),
        ("root", "/roles/targets/keyids", json!(["a", "a"])),
        ("root", "/roles/targets/threshold", json!(0)),
        ("root", "/roles/targets/threshold", json!(null)),
        ("root", "/consistent_snapshot", json!("yes")),
        ("timestamp", "/meta", json!([])),
        ("timestamp", "/meta/snapshot.json", json!(null)),
        ("timestamp", "/meta/snapshot.json/version", json!(null)),
        ("timestamp", "/meta/snapshot.json/length", json!("9")),
        ("timestamp", "/meta/snapshot.json/hashes", json!([])),
        (
            "timestamp",
            "/meta/snapshot.json/hashes",
            json!({ "sha256": 1 }),
        ),
        ("snapshot", "/meta", json!(null)),
        ("snapshot", "/meta/targets.json/version", json!(0)),
        ("targets", "/targets", json!(null)),
        ("targets", "/targets/a.txt", json!({ "length": 9 })),
        ("targets", "/targets/a.txt/length", json!(-9)),
        ("targets", "/targets/a.txt/hashes/sha256", json!(&hash[1..])),
        (
            "targets",
            "/targets/a.txt/hashes/sha256",
            json!("A".repeat(64)),
        ),
        ("targets", "/targets/a.txt/custom", json!("any")),
        ("targets", "/delegations", json!([])),
        ("targets", "/delegations/keys", json!(null)),
        ("targets", "/delegations/roles", json!({})),
        ("targets", "/delegations/roles/0/name", json!(null)),
        ("targets", "/delegations/roles/0/name", json!("timestamp")),
        ("targets", "/delegations/roles/0/terminating", json!(null)),
        ("targets", "/delegations/roles/0/threshold", json!(0)),
        ("targets", "/delegations/roles/0/paths", json!("*")),
        ("targets", "/delegations/roles/0/paths", json!([1])),
        (
            "targets",
            "/delegations/roles/0/paths",
            json!(["a".repeat(5000)]),
        ),
        (
            "targets",
            "/delegations/roles/0/path_hash_prefixes",
            json!([]),
        ),
    ] {
        let taken = changed(name, |said| set(said, place, &value));
        assert_eq!(taken, malformed, "{name} {place} {value}");
    }
    // Neither way of writing the paths is a role that is asked of none.
    let neither = changed("targets", |said| {
        set(said, "/delegations/roles/0/paths", &json!(null));
    });
    assert_eq!(neither, None);
    // Two roles of one name are not told apart.
    let twice = changed("targets", |said| {
        let roles = said["delegations"]["roles"].as_array_mut().unwrap();
        roles.push(roles[0].clone());
    });
    assert_eq!(twice, malformed);
}

/// A key without a type, a scheme or a value is not a key that is not
/// known: the file is not written as one is.
#[test]
fn a_key_is_written_with_its_type_its_scheme_and_its_value() {
    for member in ["keytype", "scheme", "keyval"] {
        let mut key = listed(12);
        key.as_object_mut().unwrap().remove(member);
        let taken = changed("root", |said| {
            said["keys"][id(&key)] = key.clone();
        });
        assert_eq!(taken, Some(Kind::Malformed), "{member}");
    }
}

#[test]
fn a_file_that_is_no_signed_object_is_malformed() {
    let signed = r#""signed": { "_type": "timestamp" }"#;
    for text in [
        "",
        "not JSON",
        "[]",
        "{}",
        r#"{ "signatures": [], "signed": 1 }"#,
        &format!("{{ {signed}, {signed} }}"),
    ] {
        let repo = Repo::new();
        repo.site.serves(&repo.address("timestamp"), text);
        let refusal = refused(repo.renew(FakeKv::default()));
        assert_eq!(refusal, Some((File::Timestamp, Kind::Malformed)), "{text}");
    }
    let signatures: [fn(&mut Json); 4] = [
        |file| file["signatures"] = json!({}),
        |file| drop(file.as_object_mut().unwrap().remove("signatures")),
        |file| file["signatures"][0]["sig"] = json!(1),
        |file| file["signatures"][0]["keyid"] = json!(null),
    ];
    for change in signatures {
        let repo = Repo::new();
        let address = repo.address("timestamp");
        let mut file: Json = serde_json::from_slice(&repo.served(&address)).unwrap();
        change(&mut file);
        repo.site.serves(&address, file.to_string());
        let refusal = refused(repo.renew(FakeKv::default()));
        assert_eq!(refusal, Some((File::Timestamp, Kind::Malformed)));
    }
}

#[test]
fn a_repository_is_at_two_addresses_and_from_a_root() {
    let first = Repo::new().first();
    for address in [
        "ftp://tuf.example",
        "https://a@tuf.example",
        "https://tuf.example?a",
    ] {
        for (metadata, targets) in [(address, TARGETS), (METADATA, address)] {
            let error = Repository::new(metadata, targets, &first).unwrap_err();
            assert_eq!((error.file(), error.reason()), (None, Kind::BadUrl));
            let said = "the repository's address is not one files are below";
            assert_eq!(error.to_string(), said);
        }
    }
    for plain in ["http://mirror.example/tuf", "https://tuf.example/metadata/"] {
        assert!(Repository::new(plain, plain, &first).is_ok());
    }
    let refusal = refused(Repository::new(METADATA, TARGETS, b"{}"));
    assert_eq!(refusal, Some((File::Root, Kind::Malformed)));
}

/// An address that ends in a `/` is the one without it.
#[test]
fn an_address_may_end_in_a_slash() {
    let repo = Repo::new();
    let (metadata, targets) = (format!("{METADATA}/"), format!("{TARGETS}/"));
    let repository = Repository::new(&metadata, &targets, &repo.first()).unwrap();
    let store = FakeKv::default();
    let client = Client::new(repository, &repo.site, &store, RustCrypto::verifying());
    let renewed = answered(client.renew(at(NOW)));
    let renewed = renewed.unwrap().unwrap();
    let target = answered(renewed.target("a.txt")).unwrap();
    assert_eq!(target.as_deref(), Ok(&b"the first"[..]));
}

/// Each bound is set by the method of its name alone, and starts as the
/// crate says.
#[test]
fn each_limit_is_its_own() {
    let read = |limits: Limits| {
        [
            limits.most_root(),
            limits.most_timestamp(),
            limits.most_snapshot(),
            limits.most_targets(),
            limits.most_target(),
            limits.most_roots(),
            limits.most_roles(),
            limits.most_kept(),
        ]
    };
    let own = [
        512 << 10,
        64 << 10,
        2 << 20,
        4 << 20,
        32 << 20,
        256,
        32,
        256 << 10,
    ];
    assert_eq!(read(Limits::default()), own);
    let set: [fn(Limits, usize) -> Limits; 8] = [
        Limits::root,
        Limits::timestamp,
        Limits::snapshot,
        Limits::targets,
        Limits::target,
        Limits::roots,
        Limits::roles,
        Limits::kept,
    ];
    for (place, set) in set.into_iter().enumerate() {
        let mut expected = own;
        expected[place] = 7;
        assert_eq!(read(set(Limits::new(), 7)), expected);
    }
}
