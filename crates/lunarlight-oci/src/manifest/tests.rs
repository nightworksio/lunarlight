use lunarlight_http::MediaReading;

use super::*;
use crate::registry::Limits;

const DIGEST: &str = "sha256:6ddf74dfb6187e856dab57d2bf87ab6ae10f093dd7ced7ec1f6d485eff7e7649";
const OTHER: &str = "sha256:44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a";

fn strict() -> Registry {
    Registry::at("https://registry.example").unwrap()
}

fn lenient() -> Registry {
    strict().entries(EntryReading::Lenient)
}

fn read(body: &str, content_type: Option<&str>) -> Result<Manifest, Kind> {
    Manifest::read(body.as_bytes(), content_type, &strict()).map_err(|error| error.reason())
}

fn read_leniently(body: &str) -> Result<Manifest, Kind> {
    Manifest::read(body.as_bytes(), None, &lenient()).map_err(|error| error.reason())
}

fn chosen(index: &Index, platform: &str) -> Result<Option<String>, Kind> {
    index
        .choose(&Platform::parse(platform).unwrap())
        .map(|entry| entry.map(|entry| entry.digest().to_string()))
        .map_err(|error| error.reason())
}

fn index(body: &str) -> Index {
    match read(body, None).unwrap() {
        Manifest::Index(index) => index,
        Manifest::Image(_) => panic!("an image"),
    }
}

fn entry(digest: &str, platform: &str, more: &str) -> String {
    format!(
        r#"{{"mediaType":"{}","digest":"{digest}","size":7,"platform":{platform}{more}}}"#,
        media::OCI_MANIFEST
    )
}

fn listing(entries: &[String]) -> String {
    format!(
        r#"{{"schemaVersion":2,"mediaType":"{}","manifests":[{}]}}"#,
        media::OCI_INDEX,
        entries.join(",")
    )
}

#[test]
fn an_index_lists_its_images_and_leaves_out_their_attestations() {
    let body = listing(&[
        entry(DIGEST, r#"{"os":"linux","architecture":"amd64"}"#, ""),
        entry(
            OTHER,
            r#"{"os":"linux","architecture":"arm64","variant":"v8"}"#,
            "",
        ),
        entry(OTHER, r#"{"os":"unknown","architecture":"unknown"}"#, ""),
        entry(
            DIGEST,
            r#"{"os":"linux","architecture":"amd64"}"#,
            r#","annotations":{"vnd.docker.reference.type":"attestation-manifest"}"#,
        ),
    ]);
    let index = index(&body);
    assert_eq!(index.media_type(), media::OCI_INDEX);
    assert_eq!(index.manifests().len(), 4);
    assert_eq!(index.images().count(), 2);
    let platforms: Vec<String> = index.platforms().map(ToString::to_string).collect();
    assert_eq!(platforms, ["linux/amd64", "linux/arm64"]);
    let arm = index
        .choose(&Platform::parse("linux/aarch64").unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(arm.digest().to_string(), OTHER);
    assert_eq!(arm.size(), 7);
    assert_eq!(arm.media_type(), media::OCI_MANIFEST);
    let amd = index
        .choose(&Platform::parse("linux/amd64").unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(amd.digest().to_string(), DIGEST);
    assert!(
        index
            .choose(&Platform::parse("linux/arm/v7").unwrap())
            .unwrap()
            .is_none()
    );
    assert!(
        index
            .choose(&Platform::parse("unknown/unknown").unwrap())
            .unwrap()
            .is_none()
    );
    assert!(index.annotations().is_empty());
}

#[test]
fn an_entry_without_a_platform_is_an_image_no_platform_chooses() {
    let body = format!(
        r#"{{"schemaVersion":2,"manifests":[{{"mediaType":"m","digest":"{DIGEST}","size":1}}]}}"#
    );
    let index = index(&body);
    assert_eq!(index.media_type(), media::OCI_INDEX);
    assert_eq!(index.images().count(), 1);
    assert_eq!(index.platforms().count(), 0);
    assert!(index.manifests().first().unwrap().platform().is_none());
}

#[test]
fn an_image_names_its_config_and_layers() {
    let body = format!(
        r#"{{"schemaVersion":2,"mediaType":"{}","config":{{"mediaType":"c","digest":"{DIGEST}","size":3}},
        "layers":[{{"mediaType":"l","digest":"{OTHER}","size":2,"annotations":{{"a":"b"}}}}],
        "artifactType":"t","subject":{{"mediaType":"s","digest":"{OTHER}","size":9,"artifactType":"u"}},
        "annotations":{{"k":"v"}}}}"#,
        media::DOCKER_MANIFEST
    );
    let Manifest::Image(image) = read(&body, None).unwrap() else {
        panic!("an index");
    };
    assert_eq!(image.media_type(), media::DOCKER_MANIFEST);
    assert_eq!(image.artifact_type(), Some("t"));
    assert_eq!(image.config().digest().to_string(), DIGEST);
    assert_eq!(image.config().media_type(), "c");
    assert_eq!(image.layers().len(), 1);
    let layer = image.layers().first().unwrap();
    assert_eq!(layer.annotations().get("a").map(String::as_str), Some("b"));
    assert_eq!(layer.artifact_type(), None);
    assert_eq!(image.subject().unwrap().size(), 9);
    assert_eq!(image.subject().unwrap().artifact_type(), Some("u"));
    assert_eq!(image.annotations().get("k").map(String::as_str), Some("v"));
    let manifest = Manifest::Image(image);
    assert_eq!(manifest.form(), Form::Image);
    assert_eq!(manifest.media_type(), media::DOCKER_MANIFEST);
    assert_eq!(
        manifest.annotations().get("k").map(String::as_str),
        Some("v")
    );
}

#[test]
fn an_index_s_annotations_are_the_manifest_s() {
    let body = format!(
        r#"{{"schemaVersion":2,"mediaType":"{}","manifests":[],"annotations":{{"made":"today"}}}}"#,
        media::OCI_INDEX
    );
    let manifest = read(&body, None).unwrap();
    assert_eq!(manifest.form(), Form::Index);
    assert_eq!(
        manifest.annotations().get("made").map(String::as_str),
        Some("today")
    );
}

#[test]
fn the_body_s_media_type_comes_first_then_the_answer_s_then_the_shape() {
    let config = format!(r#""config":{{"mediaType":"c","digest":"{DIGEST}","size":3}}"#);
    let listed = format!(r#""manifests":[{}]"#, entry(DIGEST, "null", ""));
    let both = format!(r#"{{"schemaVersion":2,{config},{listed}}}"#);
    // A list of manifests beside a config is an image by its shape.
    assert_eq!(read(&both, None).unwrap().form(), Form::Image);
    // The answer's media type, where it is a manifest's, says otherwise.
    let answered = read(
        &both,
        Some("application/vnd.docker.distribution.manifest.list.v2+json; charset=utf-8"),
    )
    .unwrap();
    assert_eq!(answered.form(), Form::Index);
    assert_eq!(answered.media_type(), media::DOCKER_LIST);
    // An answer that is no manifest's type is passed over for the shape.
    assert_eq!(
        read(&both, Some("application/json")).unwrap().form(),
        Form::Image
    );
    // And the body's own type comes before the answer's.
    let declared = format!(
        r#"{{"schemaVersion":2,"mediaType":"{}",{config},{listed}}}"#,
        media::OCI_INDEX
    );
    assert_eq!(
        read(&declared, Some(media::OCI_MANIFEST)).unwrap().form(),
        Form::Index
    );
    let only = format!(r#"{{"schemaVersion":2,{listed}}}"#);
    assert_eq!(read(&only, None).unwrap().form(), Form::Index);
}

#[test]
fn the_answer_s_media_type_is_read_as_the_caller_says_strictly_by_default() {
    let config = format!(r#""config":{{"mediaType":"c","digest":"{DIGEST}","size":3}}"#);
    let listed = format!(r#""manifests":[{}]"#, entry(DIGEST, "null", ""));
    let both = format!(r#"{{"schemaVersion":2,{config},{listed}}}"#);
    let bare = "application/vnd.docker.distribution.manifest.list.v2+json; charset";
    // A parameter with no value is no media type strictly, so the shape says.
    assert_eq!(read(&both, Some(bare)).unwrap().form(), Form::Image);
    // Read leniently it is the answer's media type, which says otherwise.
    let lenient = Manifest::read(
        both.as_bytes(),
        Some(bare),
        &strict().media(MediaReading::Lenient),
    )
    .unwrap();
    assert_eq!(lenient.form(), Form::Index);
    assert_eq!(lenient.media_type(), media::DOCKER_LIST);
}

#[test]
fn refuses_what_is_not_a_manifest_this_reads() {
    let schema1 = r#"{"schemaVersion":1,"name":"a","fsLayers":[]}"#;
    let unknown = r#"{"schemaVersion":2,"mediaType":"application/vnd.docker.distribution.manifest.v1+prettyjws"}"#;
    let shapeless = r#"{"schemaVersion":2}"#;
    let index_without = format!(
        r#"{{"schemaVersion":2,"mediaType":"{}"}}"#,
        media::OCI_INDEX
    );
    let image_without = format!(
        r#"{{"schemaVersion":2,"mediaType":"{}"}}"#,
        media::OCI_MANIFEST
    );
    let bad_digest =
        r#"{"schemaVersion":2,"config":{"mediaType":"c","digest":"sha256:x","size":1}}"#;
    let md5 = r#"{"schemaVersion":2,"config":{"mediaType":"c","digest":"md5:d41d8cd98f00b204e9800998ecf8427e","size":1}}"#;
    let negative = format!(
        r#"{{"schemaVersion":2,"config":{{"mediaType":"c","digest":"{DIGEST}","size":-1}}}}"#
    );
    let sizeless =
        format!(r#"{{"schemaVersion":2,"config":{{"mediaType":"c","digest":"{DIGEST}"}}}}"#);
    let untyped = format!(r#"{{"schemaVersion":2,"config":{{"digest":"{DIGEST}","size":1}}}}"#);
    let bad_layer = format!(
        r#"{{"schemaVersion":2,"config":{{"mediaType":"c","digest":"{DIGEST}","size":1}},"layers":[{{"mediaType":"l","digest":"x","size":1}}]}}"#
    );
    let bad_subject = format!(
        r#"{{"schemaVersion":2,"config":{{"mediaType":"c","digest":"{DIGEST}","size":1}},"subject":{{"mediaType":"l","digest":"x","size":1}}}}"#
    );
    let bad_entry = r#"{"schemaVersion":2,"manifests":[{"mediaType":"m","digest":"x","size":1}]}"#;
    let annotation = format!(
        r#"{{"schemaVersion":2,"config":{{"mediaType":"c","digest":"{DIGEST}","size":1}},"annotations":{{"a":1}}}}"#
    );
    for (body, kind) in [
        ("", Kind::Malformed),
        ("[]", Kind::Malformed),
        ("{}", Kind::Malformed),
        (r#"{"schemaVersion":"2"}"#, Kind::Malformed),
        (schema1, Kind::UnknownMediaType),
        (unknown, Kind::UnknownMediaType),
        (shapeless, Kind::UnknownMediaType),
        (&index_without, Kind::Malformed),
        (&image_without, Kind::Malformed),
        (bad_digest, Kind::BadDigest),
        (md5, Kind::UnsupportedAlgorithm),
        (&negative, Kind::Malformed),
        (&sizeless, Kind::Malformed),
        (&untyped, Kind::Malformed),
        (&bad_layer, Kind::BadDigest),
        (&bad_subject, Kind::BadDigest),
        (bad_entry, Kind::BadDigest),
        (&annotation, Kind::Malformed),
    ] {
        assert_eq!(
            read(body, None).map(|manifest| manifest.form()),
            Err(kind),
            "{body}"
        );
    }
    let long = vec![b' '; MOST_MANIFEST.saturating_add(1)];
    assert_eq!(
        Manifest::read(&long, None, &strict()).map_err(|error| error.reason()),
        Err(Kind::TooLong)
    );
    // A bound lifted past the specification's is the bound read within.
    let lifted = strict().limits(
        Limits::default()
            .manifest(MOST_MANIFEST.saturating_add(1))
            .manifest_cap_lifted(),
    );
    assert_eq!(
        Manifest::read(&long, None, &lifted).map_err(|error| error.reason()),
        Err(Kind::Malformed)
    );
    let lowered = strict().limits(Limits::default().manifest(3));
    let refused = Manifest::read(b"{ } ", None, &lowered).unwrap_err();
    assert_eq!((refused.reason(), refused.most()), (Kind::TooLong, Some(3)));
    assert_eq!(
        refused.to_string(),
        "it is longer than is read, which is 3 bytes"
    );
}

#[test]
fn a_lenient_reading_passes_over_an_entry_that_is_no_descriptor() {
    let amd64 = r#"{"os":"linux","architecture":"amd64"}"#;
    let arm64 = r#"{"os":"linux","architecture":"arm64"}"#;
    let untyped = format!(r#"{{"digest":"{OTHER}","size":7,"platform":{arm64}}}"#);
    let sizeless = format!(
        r#"{{"mediaType":"{}","digest":"{OTHER}","platform":{arm64}}}"#,
        media::OCI_MANIFEST
    );
    let md5 = entry("md5:d41d8cd98f00b204e9800998ecf8427e", arm64, "");
    let body = format!(
        r#"{{"manifests":[{untyped},{sizeless},{md5},{}]}}"#,
        entry(DIGEST, amd64, "")
    );
    // Read strictly, the manifest without its schemaVersion is refused, and
    // so is each entry that is no descriptor.
    assert_eq!(read(&body, None).map(|_| ()), Err(Kind::Malformed));
    for refused in [&untyped, &sizeless] {
        assert_eq!(
            read(&listing(std::slice::from_ref(refused)), None).map(|_| ()),
            Err(Kind::Malformed)
        );
    }
    assert_eq!(
        read(&listing(std::slice::from_ref(&md5)), None).map(|_| ()),
        Err(Kind::UnsupportedAlgorithm)
    );
    let Manifest::Index(index) = read_leniently(&body).unwrap() else {
        panic!("an image");
    };
    assert_eq!(index.media_type(), media::OCI_INDEX);
    assert_eq!(index.manifests().len(), 1);
    assert_eq!(chosen(&index, "linux/amd64"), Ok(Some(DIGEST.to_owned())));
    // The entry an index is resolved to is read strictly: the first for the
    // platform is one passed over, so it is refused as it would be.
    assert_eq!(chosen(&index, "linux/arm64"), Err(Kind::Malformed));
    assert_eq!(chosen(&index, "linux/arm/v7"), Ok(None));
    let md5_first = format!(r#"{{"manifests":[{md5},{}]}}"#, entry(DIGEST, arm64, ""));
    let Manifest::Index(index) = read_leniently(&md5_first).unwrap() else {
        panic!("an image");
    };
    assert_eq!(
        chosen(&index, "linux/arm64"),
        Err(Kind::UnsupportedAlgorithm)
    );
    // One passed over after the entry chosen is never reached.
    let md5_after = format!(r#"{{"manifests":[{},{md5}]}}"#, entry(DIGEST, arm64, ""));
    let Manifest::Index(index) = read_leniently(&md5_after).unwrap() else {
        panic!("an image");
    };
    assert_eq!(chosen(&index, "linux/arm64"), Ok(Some(DIGEST.to_owned())));
    // An attestation passed over is never chosen.
    let attestation = format!(
        r#"{{"digest":"{OTHER}","size":1,"platform":{arm64},"annotations":{{"vnd.docker.reference.type":"attestation-manifest"}}}}"#
    );
    let attested = format!(
        r#"{{"manifests":[{attestation},{}]}}"#,
        entry(DIGEST, arm64, "")
    );
    let Manifest::Index(index) = read_leniently(&attested).unwrap() else {
        panic!("an image");
    };
    assert_eq!(chosen(&index, "linux/arm64"), Ok(Some(DIGEST.to_owned())));
    // A digest not written as one, a schema of another version and an
    // image's own descriptors are refused however entries are read.
    let bad = format!(r#"{{"manifests":[{}]}}"#, entry("sha256:x", arm64, ""));
    assert_eq!(read_leniently(&bad).map(|_| ()), Err(Kind::BadDigest));
    let schema1 = r#"{"schemaVersion":1,"manifests":[]}"#;
    assert_eq!(
        read_leniently(schema1).map(|_| ()),
        Err(Kind::UnknownMediaType)
    );
    let sizeless_config = format!(r#"{{"config":{{"mediaType":"c","digest":"{DIGEST}"}}}}"#);
    assert_eq!(
        read_leniently(&sizeless_config).map(|_| ()),
        Err(Kind::Malformed)
    );
    let image = format!(r#"{{"config":{{"mediaType":"c","digest":"{DIGEST}","size":1}}}}"#);
    assert_eq!(
        read_leniently(&image).map(|manifest| manifest.form()),
        Ok(Form::Image)
    );
}

#[test]
fn an_artifact_is_written_as_an_oci_manifest_over_the_empty_config() {
    let layer = Descriptor::of("application/vnd.example.notes.v1+gzip", b"notes")
        .annotated("org.opencontainers.image.title", "notes.gz");
    let artifact = Artifact::new("application/vnd.example.notes.v1")
        .layer(layer.clone())
        .annotated("org.opencontainers.image.created", "2026-01-01T00:00:00Z");
    let written = String::from_utf8(artifact.manifest()).unwrap();
    assert_eq!(
        written,
        format!(
            concat!(
                r#"{{"schemaVersion":2,"mediaType":"application/vnd.oci.image.manifest.v1+json","#,
                r#""artifactType":"application/vnd.example.notes.v1","#,
                r#""config":{{"mediaType":"application/vnd.oci.empty.v1+json","digest":"{OTHER}","size":2}},"#,
                r#""layers":[{{"mediaType":"application/vnd.example.notes.v1+gzip","digest":"{layer}","size":5,"#,
                r#""annotations":{{"org.opencontainers.image.title":"notes.gz"}}}}],"#,
                r#""annotations":{{"org.opencontainers.image.created":"2026-01-01T00:00:00Z"}}}}"#
            ),
            OTHER = OTHER,
            layer = layer.digest(),
        )
    );
    let Manifest::Image(read) = Manifest::read(written.as_bytes(), None, &strict()).unwrap() else {
        panic!("an index");
    };
    assert_eq!(read.layers(), [layer]);
    assert_eq!(read.config(), &Artifact::config());
    assert_eq!(
        read.artifact_type(),
        Some("application/vnd.example.notes.v1")
    );

    let about = Artifact::new("t").subject(Descriptor::of(media::OCI_MANIFEST, b"x"));
    let Manifest::Image(read) = Manifest::read(&about.manifest(), None, &strict()).unwrap() else {
        panic!("an index");
    };
    assert_eq!(read.subject().map(Descriptor::size), Some(1));
    assert_eq!(read.layers(), []);
}
