use super::*;

const DIGEST: &str = "sha256:44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a";

fn read(text: &str) -> Reference {
    Reference::parse(text).unwrap()
}

fn refused(text: &str) -> Kind {
    Reference::parse(text).unwrap_err().reason()
}

#[test]
fn an_image_named_without_a_registry_is_on_docker_hub() {
    let alpine = read("alpine");
    assert_eq!(alpine.registry(), "docker.io");
    assert_eq!(alpine.repository(), "library/alpine");
    assert_eq!(alpine.tag(), None);
    assert_eq!(alpine.digest(), None);
    assert_eq!(alpine.target(), "latest");
    assert_eq!(alpine.to_string(), "docker.io/library/alpine");

    let owned = read("grafana/grafana:11.0.0");
    assert_eq!(owned.registry(), "docker.io");
    assert_eq!(owned.repository(), "grafana/grafana");
    assert_eq!(
        owned.tag().map(ToString::to_string).as_deref(),
        Some("11.0.0")
    );
    assert_eq!(owned.target(), "11.0.0");
}

#[test]
fn docker_hub_s_names_are_one_registry() {
    for text in [
        "docker.io/alpine",
        "index.docker.io/alpine",
        "docker.io/library/alpine",
    ] {
        let reference = read(text);
        assert_eq!(reference.registry(), "docker.io", "{text}");
        assert_eq!(reference.repository(), "library/alpine", "{text}");
    }
    assert_eq!(read("index.docker.io/a/b").repository(), "a/b");
}

#[test]
fn a_first_part_with_a_dot_a_colon_a_capital_or_localhost_is_a_registry() {
    for (text, registry, repository) in [
        ("ghcr.io/owner/app", "ghcr.io", "owner/app"),
        ("localhost/app", "localhost", "app"),
        ("localhost:5000/app", "localhost:5000", "app"),
        ("Registry/app", "Registry", "app"),
        ("GHCR.IO/owner/app", "GHCR.IO", "owner/app"),
        ("Docker.IO/alpine", "docker.io", "library/alpine"),
        ("INDEX.docker.io/alpine", "docker.io", "library/alpine"),
        ("127.0.0.1:5000/a/b/c", "127.0.0.1:5000", "a/b/c"),
        ("[::1]:5000/app", "[::1]:5000", "app"),
        ("[2001:db8::1]/app", "[2001:db8::1]", "app"),
        ("registry-1.example/app", "registry-1.example", "app"),
    ] {
        let reference = read(text);
        assert_eq!(reference.registry(), registry, "{text}");
        assert_eq!(reference.repository(), repository, "{text}");
    }
    // Without a `/` after it, the first part is the repository.
    assert_eq!(read("localhost:5000").repository(), "library/localhost");
    assert_eq!(read("localhost:5000").target(), "5000");
}

#[test]
fn a_tag_follows_the_last_slash_and_a_digest_pins_it() {
    let both = read(&format!("localhost:5000/app:1.2@{DIGEST}"));
    assert_eq!(both.registry(), "localhost:5000");
    assert_eq!(both.tag().map(ToString::to_string).as_deref(), Some("1.2"));
    assert_eq!(
        both.digest().map(ToString::to_string).as_deref(),
        Some(DIGEST)
    );
    assert_eq!(both.target(), DIGEST);
    assert_eq!(both.to_string(), format!("localhost:5000/app:1.2@{DIGEST}"));

    let pinned = read("ghcr.io/owner/app:edge").pinned(Digest::parse(DIGEST).unwrap());
    assert_eq!(
        pinned.to_string(),
        format!("ghcr.io/owner/app:edge@{DIGEST}")
    );
    assert_eq!(read(&pinned.to_string()), pinned);
}

#[test]
fn a_repository_is_lower_case_components() {
    for path in [
        "a",
        "a/b",
        "a.b",
        "a_b",
        "a__b",
        "a-b",
        "a---b",
        "0/9",
        "a.b_c-d/e",
    ] {
        assert!(repository_written(path), "{path}");
        assert_eq!(read(&format!("example.com/{path}")).repository(), path);
    }
    for path in [
        "", "A", "a/", "/a", "a//b", ".a", "a.", "a..b", "a___b", "a._b", "a-", "-a", "a+b", "a b",
        "ä",
    ] {
        assert!(!repository_written(path), "{path}");
    }
}

#[test]
fn refuses_each_part_that_is_not_written_as_the_grammar_says() {
    let long_name = format!("example.com/{}", "a".repeat(250));
    // Short as written, but past the bound once Docker Hub's names are in.
    let long_on_hub = "a".repeat(240);
    let long = "a".repeat(1025);
    assert!(long.len() > MOST_REFERENCE);
    // Past the bound in its tag alone, which would be read as a bad tag.
    let long_tag = format!("a:{}", "0".repeat(MOST_REFERENCE - 1));
    // At the bound, the same tag is read, and is a bad tag.
    let bound_tag = format!("a:{}", "0".repeat(MOST_REFERENCE - 2));
    for (text, kind) in [
        ("", Kind::Empty),
        (long.as_str(), Kind::TooLong),
        (long_tag.as_str(), Kind::TooLong),
        (bound_tag.as_str(), Kind::BadTag),
        (long_name.as_str(), Kind::TooLong),
        (long_on_hub.as_str(), Kind::TooLong),
        ("Alpine", Kind::BadRepository),
        ("alpine/", Kind::BadRepository),
        (":latest", Kind::BadRepository),
        ("alpine:", Kind::BadTag),
        ("alpine:-x", Kind::BadTag),
        ("alpine:a+b", Kind::BadTag),
        ("alpine@", Kind::Empty),
        ("alpine@sha256:abc", Kind::BadDigest),
        (
            "alpine@md5:d41d8cd98f00b204e9800998ecf8427e",
            Kind::UnsupportedAlgorithm,
        ),
        ("-bad.example/app", Kind::BadRegistry),
        ("bad-.example/app", Kind::BadRegistry),
        ("a..example/app", Kind::BadRegistry),
        ("host:/app", Kind::BadRegistry),
        ("host:99999/app", Kind::BadRegistry),
        ("host:123456/app", Kind::BadRegistry),
        ("host:12a/app", Kind::BadRegistry),
        ("[::1/app", Kind::BadRegistry),
        ("[nothing]/app", Kind::BadRepository),
        ("[fe80::zz]/app", Kind::BadRegistry),
        ("[::1]x/app", Kind::BadRegistry),
        ("[::1]:/app", Kind::BadRegistry),
        ("under_score.example/app", Kind::BadRegistry),
    ] {
        assert_eq!(refused(text), kind, "{text}");
    }
    let at_most = format!("example.com/{}", "a".repeat(243));
    assert_eq!(at_most.len(), MOST_NAME);
    assert!(Reference::parse(&at_most).is_ok());
    let at_most_on_hub = read(&"a".repeat(237));
    assert_eq!(at_most_on_hub.to_string().len(), MOST_NAME);
}

#[test]
fn a_target_is_a_digest_where_it_has_a_colon_and_a_tag_otherwise() {
    assert_eq!(
        target_of(DIGEST).unwrap().unwrap(),
        Digest::parse(DIGEST).unwrap()
    );
    assert_eq!(target_of("v1").unwrap().unwrap_err().to_string(), "v1");
    assert_eq!(target_of("sha256:x").unwrap_err().reason(), Kind::BadDigest);
    assert_eq!(target_of("").unwrap_err().reason(), Kind::BadTag);
    assert_eq!(
        target_of(&"a".repeat(129)).unwrap_err().reason(),
        Kind::BadTag
    );
}
