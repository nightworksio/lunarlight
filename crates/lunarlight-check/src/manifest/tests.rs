use super::*;

const DIGEST: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

fn manifest(pin: &str) -> String {
    format!(r#"{{"tools": {{"zizmor": {pin}}}}}"#)
}

#[test]
fn a_pin_is_read_with_its_version_and_digest_and_whatever_else_it_holds() {
    let read = Manifest::parse(&manifest(&format!(
        r#"{{"version": "1.33.1", "sha256": "{DIGEST}", "url": "https://example.com/{{version}}", "why": "it is"}}"#
    )))
    .unwrap();
    let pin = read.pin("zizmor").unwrap();
    assert_eq!(pin.version(), "1.33.1");
    assert_eq!(pin.sha256(), DIGEST);
    assert_eq!(read.pin("actionlint"), None);
}

#[test]
fn the_kit_s_own_manifest_is_carried_and_read() {
    let text = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../.github/tools.json"
    ))
    .unwrap();
    assert_eq!(KIT, text);
    let read = Manifest::parse(KIT).unwrap();
    assert!(read.pin("typos").is_some());
    assert!(read.pin("actionlint").is_some());
    assert!(read.pin("zizmor").is_some());
}

#[test]
fn a_pin_with_no_version_is_refused() {
    for pin in [
        format!(r#"{{"sha256": "{DIGEST}"}}"#),
        format!(r#"{{"version": "", "sha256": "{DIGEST}"}}"#),
        format!(r#"{{"version": 1, "sha256": "{DIGEST}"}}"#),
    ] {
        assert_eq!(
            Manifest::parse(&manifest(&pin)),
            Err(ManifestError::Incomplete {
                tool: "zizmor".to_owned(),
                lacks: Lacks::Version
            }),
            "{pin}"
        );
    }
}

#[test]
fn a_pin_with_no_digest_of_its_shape_is_refused() {
    let digits = "0".repeat(64);
    let letters = "f".repeat(64);
    for good in [&digits, &letters] {
        assert!(is_digest(good), "{good}");
    }
    for digest in [
        String::new(),
        DIGEST[1..].to_owned(),
        format!("{DIGEST}0"),
        DIGEST.to_uppercase(),
        format!("g{}", &DIGEST[1..]),
        format!("/{}", &DIGEST[1..]),
        format!(":{}", &DIGEST[1..]),
        format!("`{}", &DIGEST[1..]),
    ] {
        assert_eq!(
            Manifest::parse(&manifest(&format!(
                r#"{{"version": "1", "sha256": "{digest}"}}"#
            ))),
            Err(ManifestError::Incomplete {
                tool: "zizmor".to_owned(),
                lacks: Lacks::Digest
            }),
            "{digest}"
        );
    }
}

#[test]
fn a_build_of_another_system_is_held_to_a_digest_of_its_own() {
    let pin = |platforms: &str| {
        manifest(&format!(
            r#"{{"version": "1", "sha256": "{DIGEST}", "platforms": {platforms}}}"#
        ))
    };
    assert!(
        Manifest::parse(&pin(&format!(
            r#"{{"darwin-aarch64": {{"sha256": "{DIGEST}"}}}}"#
        )))
        .is_ok()
    );
    for build in [
        r#"{"darwin-aarch64": {}}"#.to_owned(),
        r#"{"darwin-aarch64": {"sha256": 1}}"#.to_owned(),
        format!(
            r#"{{"darwin-aarch64": {{"sha256": "{}"}}}}"#,
            DIGEST.to_uppercase()
        ),
    ] {
        assert_eq!(
            Manifest::parse(&pin(&build)),
            Err(ManifestError::Build {
                tool: "zizmor".to_owned(),
                platform: "darwin-aarch64".to_owned()
            }),
            "{build}"
        );
    }
    assert_eq!(
        Manifest::parse(&pin("[]")),
        Err(ManifestError::Incomplete {
            tool: "zizmor".to_owned(),
            lacks: Lacks::Platforms
        })
    );
}

#[test]
fn what_is_not_a_manifest_says_why() {
    assert!(matches!(Manifest::parse("{"), Err(ManifestError::Json(_))));
    assert_eq!(Manifest::parse("{}"), Err(ManifestError::NoTools));
    assert_eq!(
        Manifest::parse(r#"{"tools": []}"#),
        Err(ManifestError::NoTools)
    );
}

#[test]
fn each_reason_is_written_for_a_person() {
    assert_eq!(
        ManifestError::Json("EOF".to_owned()).to_string(),
        "the manifest is not JSON: EOF"
    );
    assert_eq!(
        ManifestError::NoTools.to_string(),
        "the manifest has no `tools` object"
    );
    assert_eq!(
        ManifestError::Incomplete {
            tool: "zizmor".to_owned(),
            lacks: Lacks::Digest
        }
        .to_string(),
        "the pin of zizmor has no SHA-256 of 64 lower-case hexadecimal digits"
    );
    assert_eq!(
        ManifestError::Build {
            tool: "zizmor".to_owned(),
            platform: "linux-aarch64".to_owned()
        }
        .to_string(),
        "the build of zizmor for linux-aarch64 has no SHA-256 of 64 lower-case hexadecimal digits"
    );
    for (lacks, why) in [
        (Lacks::Version, "the pin of typos has no version"),
        (
            Lacks::Platforms,
            "the pin of typos has no object of each other system's build as its `platforms`",
        ),
    ] {
        let tool = "typos".to_owned();
        assert_eq!(ManifestError::Incomplete { tool, lacks }.to_string(), why);
    }
}

#[test]
fn each_reason_has_a_kind_of_its_own() {
    let tool = || "typos".to_owned();
    for (error, kind) in [
        (ManifestError::Json(String::new()), "json"),
        (ManifestError::NoTools, "no_tools"),
        (
            ManifestError::Incomplete {
                tool: tool(),
                lacks: Lacks::Version,
            },
            "incomplete",
        ),
        (
            ManifestError::Build {
                tool: tool(),
                platform: "linux-arm64".to_owned(),
            },
            "build",
        ),
    ] {
        assert_eq!(error.kind(), kind);
    }
}
