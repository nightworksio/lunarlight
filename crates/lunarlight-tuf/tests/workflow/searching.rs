//! Which role a target is taken from, and the target itself.

use lunarlight_crypto::Hash;
use lunarlight_encoding::encode_hex;
use lunarlight_testkit::{FakeKv, answered};
use lunarlight_tuf::{File, Kind, Limits};
use serde_json::{Value as Json, json};

use crate::made::{METADATA, NOW, Repo, TARGETS, at, delegated, kept, refused};

/// A repository in which each of `trusts` is a role that trusts another
/// with every path below `d/`, and whether the other ends the search.
fn trusting(trusts: &[(&str, &str, bool)]) -> Repo {
    let mut repo = Repo::new();
    let mut names = vec!["targets"];
    for (key, (by, name, ends)) in (50..).zip(trusts) {
        repo.trusts(by, delegated(name, key, &["d/*"], *ends), key);
        names.push(*name);
    }
    names.extend(["snapshot", "timestamp"]);
    repo.publish(&names);
    repo
}

/// The delegated roles whose files are asked for in the search for a target
/// that none of them has, in their order.
fn asked(repo: &Repo) -> Vec<String> {
    let answer = refused(repo.target(FakeKv::default(), "d/none"));
    assert_eq!(answer, Some((File::Target, Kind::NoTarget)));
    let asked = repo.site.asked();
    asked
        .iter()
        .skip_while(|asked| !asked.ends_with(".targets.json"))
        .skip(1)
        .map(|asked| {
            let name = asked.strip_prefix("metadata/").unwrap();
            let name = name.strip_suffix(".json").unwrap();
            name.split_once('.').unwrap().1.to_owned()
        })
        .collect()
}

#[test]
fn the_roles_are_asked_each_with_those_it_trusts_before_the_next() {
    let go = false;
    let end = true;
    assert_eq!(asked(&trusting(&[])), Vec::<String>::new());
    let tree = trusting(&[
        ("targets", "a", go),
        ("targets", "b", go),
        ("a", "c", go),
        ("a", "d", go),
        ("c", "e", go),
    ]);
    assert_eq!(asked(&tree), ["a", "c", "e", "d", "b"]);
    // One that ends the search is asked with those it trusts, and nobody
    // after it, wherever they were named.
    let ended = trusting(&[
        ("targets", "a", go),
        ("targets", "b", go),
        ("a", "c", go),
        ("a", "d", end),
        ("a", "e", go),
        ("d", "f", go),
    ]);
    assert_eq!(asked(&ended), ["a", "c", "d", "f"]);
}

#[test]
fn a_role_is_asked_once_however_it_is_come_to() {
    let mut repo = Repo::new();
    repo.trusts("targets", delegated("a", 51, &["d/*"], false), 51);
    repo.trusts("a", delegated("b", 52, &["d/*"], false), 52);
    repo.trusts("b", delegated("a", 51, &["d/*"], false), 51);
    repo.publish(&["a", "b", "targets", "snapshot", "timestamp"]);
    // The bound counts the roles, and not how often one is come to.
    repo.limits = Limits::new().roles(2);
    assert_eq!(asked(&repo), ["a", "b"]);
    repo.limits = Limits::new().roles(1);
    let answer = refused(repo.target(FakeKv::default(), "d/none"));
    assert_eq!(answer, Some((File::Target, Kind::TooManyRoles)));
}

/// A role vouches for no path but those it is trusted with, by itself and
/// by whoever trusts whoever trusts it.
#[test]
fn a_role_is_asked_about_the_paths_it_is_trusted_with_alone() {
    let paths: [&[&str]; 3] = [&["*.md", "v?.tgz"], &["r/*/*"], &["r/x/*"]];
    let mut repo = Repo::new();
    repo.trusts("targets", delegated("a", 51, paths[0], false), 51);
    repo.trusts("targets", delegated("b", 52, paths[1], false), 52);
    repo.trusts("b", delegated("c", 53, paths[2], false), 53);
    for (name, path) in [
        ("a", "README.md"),
        ("a", "r/README.md"),
        ("a", "v1.tgz"),
        ("a", "v10.tgz"),
        ("c", "r/x/1"),
        ("c", "r/y/1"),
    ] {
        repo.has(name, path, path.as_bytes());
    }
    repo.publish(&["a", "b", "c", "targets", "snapshot", "timestamp"]);
    for (path, found) in [
        ("a.txt", true),
        ("README.md", true),
        ("README.MD", false),
        ("r/README.md", false),
        ("v1.tgz", true),
        ("v10.tgz", false),
        ("r/x/1", true),
        ("r/y/1", false),
    ] {
        let answer = repo.target(FakeKv::default(), path);
        assert_eq!(answer.is_ok(), found, "{path}");
    }
}

#[test]
fn a_role_is_trusted_with_paths_by_how_their_hash_begins() {
    let hash = encode_hex(&Hash::Sha256.digest(b"d/x"));
    let other = if hash.starts_with('0') { "1" } else { "0" };
    for (prefixes, found) in [
        (vec![other, &hash[..2]], true),
        (vec![other], false),
        (vec![hash.as_str()], true),
        (vec![], false),
    ] {
        let mut repo = Repo::new();
        let mut role = delegated("a", 51, &[], false);
        role.as_object_mut().unwrap().remove("paths");
        role["path_hash_prefixes"] = json!(prefixes);
        repo.trusts("targets", role, 51);
        repo.has("a", "d/x", b"found");
        repo.publish(&["a", "targets", "snapshot", "timestamp"]);
        let answer = repo.target(FakeKv::default(), "d/x");
        assert_eq!(answer.is_ok(), found, "{prefixes:?}");
    }
}

/// A role trusted by two is held to the keys of the one it is come to by.
#[test]
fn a_kept_role_is_held_to_whoever_trusts_it_this_time() {
    let mut repo = Repo::new();
    repo.trusts("targets", delegated("a", 51, &["a/*"], false), 51);
    repo.trusts("targets", delegated("b", 52, &["b/*"], false), 52);
    repo.trusts("a", delegated("c", 53, &["a/*"], false), 53);
    repo.trusts("b", delegated("c", 54, &["b/*"], false), 54);
    repo.has("c", "a/x", b"of a");
    repo.has("c", "b/x", b"of b");
    // By the key that `a` names alone.
    repo.keys.insert("c".to_owned(), vec![53]);
    repo.publish(&["a", "b", "c", "targets", "snapshot", "timestamp"]);
    let store = FakeKv::default();
    let client = repo.trusting(&repo.first(), &store);
    let renewed = answered(client.renew(at(NOW))).unwrap().unwrap();
    let ask = |path| answered(renewed.target(path)).unwrap();
    assert_eq!(ask("a/x").as_deref(), Ok(&b"of a"[..]));
    let refusal = refused(ask("b/x"));
    assert_eq!(refusal, Some((File::Delegated, Kind::Signature)));
}

#[test]
fn a_role_the_snapshot_does_not_list_is_not_asked_for() {
    let mut repo = trusting(&[("targets", "a", false)]);
    let snapshot = repo.role("snapshot");
    snapshot["meta"].as_object_mut().unwrap().remove("a.json");
    repo.publish(&["snapshot", "timestamp"]);
    let answer = refused(repo.target(FakeKv::default(), "d/x"));
    assert_eq!(answer, Some((File::Delegated, Kind::Mix)));
    assert_eq!(repo.site.asked().last().unwrap(), "metadata/2.targets.json");
}

/// A role's name is any text, and is one part of an address and of a key.
#[test]
fn a_role_of_any_name_is_asked_for_by_it_alone() {
    for (name, written) in [
        ("?", "%3F"),
        ("#", "%23"),
        ("../root", "..%2Froot"),
        ("/a", "%2Fa"),
        ("target", "target"),
    ] {
        let mut repo = Repo::new();
        repo.trusts("targets", delegated(name, 51, &["d/*"], false), 51);
        repo.has(name, "d/x", name.as_bytes());
        repo.publish(&[name, "targets", "snapshot", "timestamp"]);
        let bytes = repo.served(&repo.address(name));
        repo.site
            .serves(&format!("{METADATA}/1.{written}.json"), bytes);
        let store = FakeKv::default();
        let answer = repo.target(&store, "d/x");
        assert_eq!(answer.as_deref(), Ok(name.as_bytes()));
        assert_eq!(kept(&store, written), Some(1), "{name}");
    }
}

#[test]
fn a_target_is_asked_for_by_its_hash_in_its_directory() {
    let mut repo = Repo::new();
    repo.has("targets", "d/e f/x+y.txt", b"found");
    let hash = repo.roles["targets"]["targets"]["d/e f/x+y.txt"]["hashes"]["sha256"].clone();
    let address = format!("d/e%20f/{}.x%2By.txt", hash.as_str().unwrap());
    repo.site.serves(&format!("{TARGETS}/{address}"), "found");
    repo.publish(&["targets", "snapshot", "timestamp"]);
    let answer = repo.target(FakeKv::default(), "d/e f/x+y.txt");
    assert_eq!(answer.as_deref(), Ok(&b"found"[..]));
    let last = format!("targets/{address}");
    assert_eq!(repo.site.asked().last(), Some(&last));
}

#[test]
fn a_target_that_is_not_what_is_listed_is_refused() {
    let wrong = Some((File::Target, Kind::WrongTarget));
    let long = Some((File::Target, Kind::TooLong));
    for (bytes, expected) in [
        ("the firsT", wrong),
        ("the firs", wrong),
        ("", wrong),
        ("the first and more", long),
    ] {
        let mut repo = Repo::new();
        repo.role("root")["consistent_snapshot"] = json!(false);
        repo.publish(&["root", "targets", "snapshot", "timestamp"]);
        repo.site.serves(&format!("{TARGETS}/a.txt"), bytes);
        let store = FakeKv::default();
        assert_eq!(refused(repo.target(&store, "a.txt")), expected, "{bytes}");
        // It is not kept either.
        repo.site.serves(&format!("{TARGETS}/a.txt"), "the first");
        assert!(repo.target(&store, "a.txt").is_ok());
    }
}

#[test]
fn a_target_longer_than_is_read_is_refused() {
    let mut repo = Repo::new();
    repo.limits = Limits::new().target(9);
    assert!(repo.target(FakeKv::default(), "a.txt").is_ok());
    repo.limits = Limits::new().target(8);
    let answer = refused(repo.target(FakeKv::default(), "a.txt"));
    assert_eq!(answer, Some((File::Target, Kind::TooLong)));
}

/// Every hash that is known is held to, and one is enough.
#[test]
fn a_target_is_held_to_every_hash_that_is_computed_here() {
    let sha = |hash: Hash| json!(encode_hex(&hash.digest(b"the first")));
    let zeros = |hash: Hash| json!("0".repeat(hash.length() * 2));
    let (short, middle, long) = (Hash::Sha256, Hash::Sha384, Hash::Sha512);
    let wrong = Some((File::Target, Kind::WrongTarget));
    let unknown = Some((File::Target, Kind::UnknownHash));
    let cases: [(Json, Option<(File, Kind)>); 7] = [
        (json!({ "sha384": sha(middle) }), None),
        (json!({ "sha512": sha(long) }), None),
        (json!({ "sha512": sha(long), "sha256": sha(short) }), None),
        (
            json!({ "sha512": zeros(long), "sha256": sha(short) }),
            wrong,
        ),
        (json!({ "blake2b-256": "ab", "sha256": sha(short) }), None),
        (json!({ "blake2b-256": "ab" }), unknown),
        (json!({}), unknown),
    ];
    for (hashes, expected) in cases {
        let mut repo = Repo::new();
        repo.role("root")["consistent_snapshot"] = json!(false);
        repo.role("targets")["targets"]["a.txt"]["hashes"] = hashes.clone();
        repo.publish(&["root", "targets", "snapshot", "timestamp"]);
        repo.site.serves(&format!("{TARGETS}/a.txt"), "the first");
        let answer = refused(repo.target(FakeKv::default(), "a.txt"));
        assert_eq!(answer, expected, "{hashes}");
    }
}

#[test]
fn a_target_says_what_the_repository_says_of_it() {
    let mut repo = Repo::new();
    repo.role("targets")["targets"]["a.txt"]["custom"] = json!({ "usage": "Fulcio" });
    repo.has("targets", "b.txt", b"another");
    repo.publish(&["targets", "snapshot", "timestamp"]);
    let store = FakeKv::default();
    let client = repo.trusting(&repo.first(), &store);
    let renewed = answered(client.renew(at(NOW))).unwrap().unwrap();
    let found = answered(renewed.find("a.txt")).unwrap().unwrap();
    assert_eq!((found.path(), found.length()), ("a.txt", 9));
    assert_eq!(found.custom(), Some(r#"{"usage":"Fulcio"}"#));
    let bytes = answered(renewed.fetch(&found)).unwrap();
    assert_eq!(bytes.as_deref(), Ok(&b"the first"[..]));
    let other = answered(renewed.find("b.txt")).unwrap().unwrap();
    assert_eq!(other.custom(), None);
    assert!(format!("{renewed:?}").starts_with("Renewed { now: "));
}

/// A path whose address would lead out of where the targets are is asked
/// of nobody, whoever lists it.
#[test]
fn a_path_that_leads_elsewhere_is_no_target_s() {
    let bad = [
        "",
        "/",
        "/a",
        "a/",
        "a//b",
        ".",
        "./a",
        "a/./b",
        "a/.",
        "..",
        "../a",
        "a/../b",
        "a/..",
        "a\\b",
        "..\\a",
        "https://a.example/b",
    ];
    let mut repo = Repo::new();
    repo.trusts(
        "targets",
        delegated("a", 51, &["*", "*/*", "*/*/*"], false),
        51,
    );
    for path in bad {
        repo.has("targets", path, b"found");
    }
    repo.publish(&["a", "targets", "snapshot", "timestamp"]);
    let store = FakeKv::default();
    for path in bad {
        repo.renew(&store).unwrap();
        repo.site.asked();
        let refusal = refused(repo.target(&store, path));
        assert_eq!(refusal, Some((File::Target, Kind::BadPath)), "{path}");
        let asked = ["metadata/2.root.json", "metadata/timestamp.json"];
        assert_eq!(repo.site.asked(), asked, "{path}");
    }
}

/// What an address would read otherwise is a part's own.
#[test]
fn a_path_is_written_into_the_address_part_by_part() {
    for (path, directory, file) in [
        ("a:1.0", "", "a%3A1.0"),
        ("a:b/..c", "a%3Ab/", "..c"),
        ("%2e%2e/a?b#c", "%252e%252e/", "a%3Fb%23c"),
        (".../a", ".../", "a"),
    ] {
        let mut repo = Repo::new();
        repo.has("targets", path, b"found");
        repo.publish(&["targets", "snapshot", "timestamp"]);
        let hash = repo.roles["targets"]["targets"][path]["hashes"]["sha256"].clone();
        let address = format!("{TARGETS}/{directory}{}.{file}", hash.as_str().unwrap());
        repo.site.serves(&address, "found");
        let found = repo.target(FakeKv::default(), path);
        assert_eq!(found.as_deref(), Ok(&b"found"[..]), "{path}");
        let last = repo.site.asked().pop().unwrap();
        assert!(address.ends_with(&last), "{last}");
    }
}
