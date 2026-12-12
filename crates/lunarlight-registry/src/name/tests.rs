use super::*;

fn kind<T>(read: Result<T, Error>) -> Option<Kind> {
    read.err().map(|error| error.reason())
}

#[test]
fn each_registry_takes_a_package_in_its_own_shape() {
    for (registry, name, asked) in [
        (Registry::Packagist, "monolog/monolog", "monolog/monolog"),
        (Registry::CratesIo, "jiff", "jiff"),
        (Registry::Npm, "left-pad", "left-pad"),
        (Registry::Npm, "@types/node", "@types/node"),
        (Registry::PyPi, "python-dateutil", "python-dateutil"),
        (Registry::PyPi, "zope.interface", "zope.interface"),
        (Registry::PyPi, "A_1", "A_1"),
        (Registry::DockerHub, "library/caddy", "library/caddy"),
        (Registry::DockerHub, "caddy", "library/caddy"),
        (Registry::DockerHub, "acme/app", "acme/app"),
    ] {
        assert_eq!(package(registry, name).as_deref(), Ok(asked), "{name}");
    }
    for (registry, name) in [
        (Registry::Npm, "@scope"),
        (Registry::Npm, "@a/b/c"),
        (Registry::Npm, "a/b"),
        (Registry::PyPi, "-dateutil"),
        (Registry::PyPi, "boto_"),
        (Registry::PyPi, "a b"),
        (Registry::PyPi, ""),
        (Registry::Packagist, "monolog"),
        (Registry::CratesIo, "a/b"),
        (Registry::DockerHub, "a/b/c"),
        (Registry::CratesIo, "."),
        (Registry::CratesIo, ".."),
        (Registry::CratesIo, "é"),
    ] {
        assert_eq!(kind(package(registry, name)), Some(Kind::BadName), "{name}");
    }
    for registry in Registry::ALL {
        assert_eq!(
            kind(package(registry, "a/../b")),
            Some(Kind::BadName),
            "{registry:?}"
        );
    }
    let long = "a".repeat(MOST_NAME);
    assert!(package(Registry::CratesIo, &long).is_ok());
    let longer = "a".repeat(MOST_NAME + 1);
    assert_eq!(
        kind(package(Registry::CratesIo, &longer)),
        Some(Kind::BadName)
    );
}

#[test]
fn each_registry_that_lists_a_namespace_takes_it_in_its_own_shape() {
    for (registry, text, read) in [
        (Registry::Npm, "@acme", Namespace::Scope("acme".to_owned())),
        (
            Registry::Packagist,
            "monolog",
            Namespace::Vendor("monolog".to_owned()),
        ),
        (
            Registry::CratesIo,
            "user:BurntSushi",
            Namespace::User("BurntSushi".to_owned()),
        ),
        (
            Registry::CratesIo,
            "team:github:serde-rs:publish",
            Namespace::Team("github:serde-rs:publish".to_owned()),
        ),
        (
            Registry::DockerHub,
            "bitnami",
            Namespace::Hub("bitnami".to_owned()),
        ),
    ] {
        assert_eq!(Namespace::read(registry, text), Ok(read), "{text}");
    }
    for (registry, text) in [
        (Registry::Npm, "acme"),
        (Registry::Npm, "@a/b"),
        (Registry::Packagist, "a/b"),
        (Registry::DockerHub, ""),
        (Registry::CratesIo, "BurntSushi"),
        (Registry::CratesIo, "user:a/b"),
        (Registry::CratesIo, "team:gitlab:a:b"),
        (Registry::CratesIo, "team:github:a"),
        (Registry::CratesIo, "team:github:a:b:c"),
        (Registry::CratesIo, "team:github::b"),
    ] {
        assert_eq!(
            kind(Namespace::read(registry, text)),
            Some(Kind::BadNamespace),
            "{text}"
        );
    }
    let long = format!("user:{}", "a".repeat(MOST_NAME));
    assert_eq!(
        kind(Namespace::read(Registry::CratesIo, &long)),
        Some(Kind::BadNamespace)
    );
    // An owner is at most as long as a name, `user:` and all.
    let longest = &long[..MOST_NAME];
    assert_eq!(
        Namespace::read(Registry::CratesIo, longest).ok(),
        Some(Namespace::User(longest["user:".len()..].to_owned()))
    );
    assert_eq!(
        kind(Namespace::read(Registry::CratesIo, &long[..=MOST_NAME])),
        Some(Kind::BadNamespace)
    );
    assert_eq!(
        kind(Namespace::read(Registry::PyPi, "anything")),
        Some(Kind::Unsupported)
    );
}

#[test]
fn a_namespace_holds_the_packages_under_it_in_any_case() {
    let scope = Namespace::Scope("acme".to_owned());
    assert!(scope.holds("@acme/a"));
    assert!(scope.holds("@ACME/a"));
    assert!(!scope.holds("@acme/"));
    assert!(!scope.holds("@acmeinc/a"));
    assert!(!scope.holds("acme/a"));
    let vendor = Namespace::Vendor("acme".to_owned());
    assert!(vendor.holds("Acme/a"));
    assert!(!vendor.holds("evil/b"));
    assert!(!vendor.holds("acme"));
    assert!(!vendor.holds("acmé/a"));
    let hub = Namespace::Hub("acme".to_owned());
    assert!(hub.holds("acme/app"));
    assert!(!hub.holds("library/app"));
    assert!(Namespace::User("a".to_owned()).holds("anything"));
    assert!(Namespace::Team("github:a:b".to_owned()).holds("anything"));
}

#[test]
fn a_project_s_name_is_normalised_as_pep_503_writes_it() {
    assert_eq!(normalized_project("Python_Dateutil"), "python-dateutil");
    assert_eq!(normalized_project("zope.interface"), "zope-interface");
    assert_eq!(normalized_project("a-_.b"), "a-b");
    assert_eq!(normalized_project("-a-"), "a");
    assert_eq!(normalized_project("Foo.Bar"), "foo-bar");
}

#[test]
fn each_registry_orders_its_versions_by_its_scheme_and_pages_as_it_does() {
    use lunarlight_version::Scheme;
    let read: Vec<(Scheme, bool)> = Registry::ALL
        .iter()
        .map(|registry| (registry.scheme(), registry.pages()))
        .collect();
    assert_eq!(
        read,
        [
            (Scheme::SemVer, false),
            (Scheme::SemVer, true),
            (Scheme::Composer, false),
            (Scheme::Pep440, false),
            (Scheme::Tag, true),
        ]
    );
}
