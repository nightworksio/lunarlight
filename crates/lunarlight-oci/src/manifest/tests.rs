use super::*;

const DIGEST: &str = "sha256:6ddf74dfb6187e856dab57d2bf87ab6ae10f093dd7ced7ec1f6d485eff7e7649";
const OTHER: &str = "sha256:44136fa355b3678a1146ad16f7e8649e94fb4fc21fe77e8310c060f61caaff8a";

fn read(body: &str, content_type: Option<&str>) -> Result<Manifest, Kind> {
    Manifest::read(body.as_bytes(), content_type, MediaReading::Strict)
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
        .unwrap();
    assert_eq!(arm.digest().to_string(), OTHER);
    assert_eq!(arm.size(), 7);
    assert_eq!(arm.media_type(), media::OCI_MANIFEST);
    let amd = index
        .choose(&Platform::parse("linux/amd64").unwrap())
        .unwrap();
    assert_eq!(amd.digest().to_string(), DIGEST);
    assert!(
        index
            .choose(&Platform::parse("linux/arm/v7").unwrap())
            .is_none()
    );
    assert!(
        index
            .choose(&Platform::parse("unknown/unknown").unwrap())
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
    let lenient = Manifest::read(both.as_bytes(), Some(bare), MediaReading::Lenient).unwrap();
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
        Manifest::read(&long, None, MediaReading::Strict).map_err(|error| error.reason()),
        Err(Kind::TooLong)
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
    let Manifest::Image(read) =
        Manifest::read(written.as_bytes(), None, MediaReading::Strict).unwrap()
    else {
        panic!("an index");
    };
    assert_eq!(read.layers(), [layer]);
    assert_eq!(read.config(), &Artifact::config());
    assert_eq!(
        read.artifact_type(),
        Some("application/vnd.example.notes.v1")
    );

    let about = Artifact::new("t").subject(Descriptor::of(media::OCI_MANIFEST, b"x"));
    let Manifest::Image(read) =
        Manifest::read(&about.manifest(), None, MediaReading::Strict).unwrap()
    else {
        panic!("an index");
    };
    assert_eq!(read.subject().map(Descriptor::size), Some(1));
    assert_eq!(read.layers(), []);
}
