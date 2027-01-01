use super::*;

fn read(scheme: Scheme, text: &str) -> Version {
    Version::read(scheme, text, &Limits::default()).unwrap()
}

#[test]
fn versions_of_two_schemes_cannot_be_told_apart() {
    let all = [
        read(Scheme::SemVer, "1.0.0"),
        read(Scheme::Composer, "1.0.0"),
        read(Scheme::Pep440, "1.0.0"),
        read(Scheme::Tag, "1.0.0"),
    ];
    for (index, one) in all.iter().enumerate() {
        for (other, two) in all.iter().enumerate() {
            let (standing, step) = if index == other {
                (Standing::Same, Step::Same)
            } else {
                (Standing::Untellable, Step::Untellable)
            };
            assert_eq!(one.against(two), standing);
            assert_eq!(one.step(two), step);
        }
    }
}

#[test]
fn a_form_orders_image_tags_and_versions_of_no_other_scheme() {
    let form = TagForm::new("{version}-ls{build}").unwrap();
    let built = |scheme, one, two| read(scheme, one).against_by(&read(scheme, two), &form);
    assert_eq!(built(Scheme::Tag, "1.0-ls2", "1.0-ls10"), Standing::Earlier);
    // To SemVer they are pre-releases, words in ASCII order.
    assert_eq!(
        built(Scheme::SemVer, "1.0.0-ls2", "1.0.0-ls10"),
        Standing::Later
    );
    assert_eq!(
        read(Scheme::Tag, "1.0.0-ls2").against_by(&read(Scheme::SemVer, "1.0.0-ls10"), &form),
        Standing::Untellable
    );
    let step = |scheme, one, two| read(scheme, one).step_by(&read(scheme, two), &form);
    assert_eq!(step(Scheme::Tag, "1.0-ls2", "1.0-ls02"), Step::Same);
    assert_eq!(
        step(Scheme::SemVer, "1.0.0-ls2", "1.0.0-ls02"),
        Step::PreRelease
    );
}

#[test]
fn each_scheme_is_named_and_read_into_its_own_kind() {
    let cases = [
        (Scheme::SemVer, "semver", "1.0.0-rc.1", "1.0.0-rc.1", true),
        (
            Scheme::Composer,
            "composer",
            "v1.0-rc1",
            "1.0.0.0-RC1",
            true,
        ),
        (Scheme::Pep440, "pep440", "1.0-RC1", "1.0rc1", true),
        (Scheme::Tag, "tag", "v1.0-rc1", "v1.0-rc1", false),
    ];
    for (scheme, name, text, shown, pre) in cases {
        let version = read(scheme, text);
        assert_eq!(scheme.name(), name);
        assert_eq!(version.scheme(), scheme);
        assert_eq!(version.to_string(), shown);
        assert_eq!(version.is_pre_release(), pre, "{name}");
    }
}

#[test]
fn a_version_newer_than_the_running_one_is_later_and_a_candidate_precedes_its_release() {
    // What a file records as the version that wrote it is held against the
    // build that reads it.
    let semver = |text: &str| read(Scheme::SemVer, text);
    assert_eq!(semver("0.18.0").against(&semver("0.17.2")), Standing::Later);
    assert_eq!(
        semver("0.17.0").against(&semver("0.17.0-rc.1")),
        Standing::Later
    );
    assert_eq!(
        semver("0.17.0-rc.2").against(&semver("0.17.0-rc.1")),
        Standing::Later
    );
    assert_eq!(
        semver("0.17.0-rc.1").against(&semver("0.17.0-rc.1+build.7")),
        Standing::Same
    );
    assert_eq!(semver("0.10.0").against(&semver("0.9.0")), Standing::Later);
    for text in ["", "soon", "1.2", "1.2.3.4", "v0.17.0"] {
        assert!(
            Version::read(Scheme::SemVer, text, &Limits::default()).is_err(),
            "{text}"
        );
    }
}

#[test]
fn the_limit_is_on_the_bytes_read() {
    assert_eq!(Limits::default().most_length(), 256);
    for scheme in [
        Scheme::SemVer,
        Scheme::Composer,
        Scheme::Pep440,
        Scheme::Tag,
    ] {
        assert_eq!(
            Version::read(scheme, "1.0.0", &Limits::default().length(4)),
            Err(Error::TooLong { limit: 4 })
        );
        assert!(Version::read(scheme, "1.0.0", &Limits::default().length(5)).is_ok());
        assert_eq!(
            Version::read(scheme, "", &Limits::default()),
            Err(Error::Empty)
        );
    }
}

#[test]
fn each_closed_set_is_read_back_by_its_names_and_no_other() {
    for scheme in Scheme::ALL {
        assert_eq!(Scheme::named(scheme.name()), Some(scheme));
    }
    for standing in Standing::ALL {
        assert_eq!(Standing::named(standing.name()), Some(standing));
    }
    for step in Step::ALL {
        assert_eq!(Step::named(step.name()), Some(step));
    }
    assert_eq!(Scheme::named("SemVer"), None);
    assert_eq!(Scheme::nearest("composr"), Some(Scheme::Composer));
    assert_eq!(Standing::named("untold"), None);
    assert_eq!(Standing::nearest("untelable"), Some(Standing::Untellable));
    assert_eq!(Step::named("PreRelease"), None);
    assert_eq!(Step::nearest("pre_release_"), Some(Step::PreRelease));
}
