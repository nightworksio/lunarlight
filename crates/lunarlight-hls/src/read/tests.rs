use super::*;

const AT: &str = "https://door.home:8443/library/1/main.m3u8";

fn options() -> Options {
    Options::new().address(AT)
}

fn playlist(text: &str) -> Playlist<'_> {
    read(text.as_bytes(), &options()).unwrap()
}

fn refused(text: &str) -> (&'static str, usize) {
    let error = read(text.as_bytes(), &options()).unwrap_err();
    (error.kind(), error.line())
}

fn resolved<'p>(playlist: &'p Playlist<'_>) -> Vec<Option<&'p str>> {
    playlist.addresses().iter().map(Address::resolved).collect()
}

fn reasons(playlist: &Playlist<'_>) -> Vec<(usize, Skip)> {
    playlist
        .skipped()
        .iter()
        .map(|skipped| (skipped.line(), skipped.reason()))
        .collect()
}

#[test]
fn a_media_playlist_s_segments_are_resolved_against_its_address() {
    let read = playlist("#EXTM3U\n#EXTINF:6.0,\nseg-1.ts\n#EXTINF:6.0,\n/library/1/seg-2.ts\n");
    assert_eq!(read.kind(), PlaylistKind::Media);
    assert_eq!(
        resolved(&read),
        [
            Some("https://door.home:8443/library/1/seg-1.ts"),
            Some("https://door.home:8443/library/1/seg-2.ts")
        ]
    );
    assert!(
        read.addresses()
            .iter()
            .all(|address| address.role() == Role::Segment)
    );
    assert_eq!(read.tags().len(), 3);
    assert_eq!(read.skipped(), &[] as &[Skipped]);
}

#[test]
fn every_address_a_tag_names_is_found_from_the_key_and_the_map_to_a_rendition() {
    let read = playlist(
        "#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI=\"key.bin\",IV=0x1\n#EXT-X-MAP:URI=\"init.mp4\"\n#EXT-X-PART:DURATION=1,URI=\"p.mp4\"\n#EXT-X-PRELOAD-HINT:TYPE=PART,URI=\"h.mp4\"\n#EXT-X-RENDITION-REPORT:URI=\"../2/m.m3u8\"\n#EXT-X-DATERANGE:ID=\"ad\",CLASS=\"com.apple.hls.interstitial\",START-DATE=\"2026-01-01T00:00:00Z\",X-ASSET-URI=\"ad.m3u8\"\n#EXT-X-DATERANGE:ID=\"p\",CLASS=\"com.apple.hls.preload\",START-DATE=\"2026-01-01T00:00:00Z\",X-URI=\"pre.m3u8\"\n#EXT-X-DATERANGE:ID=\"x\",START-DATE=\"2026-01-01T00:00:00Z\",X-ASSET-URI=\"not.m3u8\"\n",
    );
    let named: Vec<(Option<&str>, Option<&str>)> = read
        .addresses()
        .iter()
        .map(|address| (address.tag(), address.attribute()))
        .collect();
    assert_eq!(
        named,
        [
            (Some("EXT-X-KEY"), Some("URI")),
            (Some("EXT-X-MAP"), Some("URI")),
            (Some("EXT-X-PART"), Some("URI")),
            (Some("EXT-X-PRELOAD-HINT"), Some("URI")),
            (Some("EXT-X-RENDITION-REPORT"), Some("URI")),
            (Some("EXT-X-DATERANGE"), Some("X-ASSET-URI")),
            (Some("EXT-X-DATERANGE"), Some("X-URI")),
        ]
    );
    assert_eq!(
        read.addresses()[4].resolved(),
        Some("https://door.home:8443/library/2/m.m3u8")
    );
    let key = &read.addresses()[0];
    assert_eq!((key.line(), key.role()), (2, Role::Attribute));
    assert_eq!(&read.text()[key.span()], "key.bin");
    assert_eq!(
        read.tags()[1].attribute("IV").and_then(Value::as_hex),
        Some("1")
    );
}

#[test]
fn a_multivariant_playlist_s_variants_are_the_lines_after_their_tags() {
    let read = playlist(
        "#EXTM3U\n#EXT-X-CONTENT-STEERING:SERVER-URI=\"steer.json\"\n#EXT-X-SESSION-KEY:METHOD=AES-128,URI=\"k.bin\"\n#EXT-X-SESSION-DATA:DATA-ID=\"x\",URI=\"d.json\"\n#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"a\",NAME=\"English, described\",URI=\"a/en.m3u8\"\n#EXT-X-I-FRAME-STREAM-INF:BANDWIDTH=1,URI=\"i.m3u8\"\n#EXT-X-STREAM-INF:BANDWIDTH=1,CODECS=\"avc1.64001f,mp4a.40.2\"\n\n# the low one\n  v.m3u8  \n",
    );
    assert_eq!(read.kind(), PlaylistKind::Multivariant);
    let roles: Vec<Role> = read.addresses().iter().map(Address::role).collect();
    assert_eq!(
        roles,
        [
            Role::Attribute,
            Role::Attribute,
            Role::Attribute,
            Role::Attribute,
            Role::Attribute,
            Role::Variant
        ]
    );
    let variant = &read.addresses()[5];
    assert_eq!(&read.text()[variant.span()], "v.m3u8");
    assert_eq!(variant.line(), 10);
    assert_eq!(reasons(&read), [(8, Skip::Blank), (9, Skip::Comment)]);
}

#[test]
fn lines_end_in_a_line_feed_or_a_carriage_return_before_one() {
    let read = playlist("#EXTM3U\r\n#EXTINF:1,\r\nseg-1.ts\r\n");
    assert_eq!(&read.text()[read.addresses()[0].span()], "seg-1.ts");
    assert_eq!(read.tags()[1].span(), 9..19);
    assert_eq!(refused("#EXTM3U\r#EXTINF:1,\nx"), ("control_character", 1));
    assert_eq!(
        refused("#EXTM3U\n#EXTINF:1,\nx\r"),
        ("control_character", 3)
    );
    assert_eq!(
        refused("#EXTM3U\n#EXTINF:1,\tx\nx"),
        ("control_character", 2)
    );
    assert_eq!(refused("#EXTM3U\n# \u{85}\n"), ("control_character", 2));
}

#[test]
fn a_playlist_opens_with_its_header_in_utf_8_and_no_byte_order_mark() {
    assert_eq!(refused(""), ("not_a_playlist", 1));
    assert_eq!(refused("#extm3u\n"), ("not_a_playlist", 1));
    assert_eq!(refused("#EXTM3U \n"), ("not_a_playlist", 1));
    assert_eq!(refused("\u{feff}#EXTM3U\n"), ("byte_order_mark", 1));
    let error = read(b"#EXTM3U\n# \xff\n", &options()).unwrap_err();
    assert_eq!(
        (error.kind(), error.at(), error.line()),
        ("encoding", 10, 2)
    );
    assert_eq!(refused("#EXTM3U\n#EXTM3U"), ("repeated_tag", 2));
}

#[test]
fn a_tag_is_known_only_in_its_own_case() {
    let read = playlist(
        "#EXTM3U\n#ext-x-map:uri=\"https://elsewhere.example/init.mp4\"\n#EXT-x-key:URI=\"k\"\n#EXT-X-UNKNOWN:URI=\"u\"\n#ext-x-unknown\n#EXTINF:1,\nx\n",
    );
    assert_eq!(
        reasons(&read),
        [
            (2, Skip::TagCase),
            (3, Skip::TagCase),
            (4, Skip::UnknownTag),
            (5, Skip::Comment)
        ]
    );
    assert_eq!(read.addresses().len(), 1);
}

#[test]
fn a_tag_with_a_required_attribute_it_does_not_know_is_skipped_with_its_variant() {
    let read = playlist(
        "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=1,REQ-FUTURE=YES\nfuture.m3u8\n#EXT-X-STREAM-INF:BANDWIDTH=1,REQ-VIDEO-LAYOUT=\"CH-STEREO\"\nstereo.m3u8\n#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"a\",NAME=\"b\",REQ-VIDEO-LAYOUT=\"x\",URI=\"m\"\n",
    );
    assert_eq!(
        reasons(&read),
        [
            (2, Skip::RequiredAttribute),
            (3, Skip::SkippedVariant),
            (6, Skip::RequiredAttribute)
        ]
    );
    assert_eq!(
        resolved(&read),
        [Some("https://door.home:8443/library/1/stereo.m3u8")]
    );
    let skipped_then_none = playlist(
        "#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=1,REQ-X=1\n#EXT-X-STREAM-INF:BANDWIDTH=2\nv.m3u8\n",
    );
    assert_eq!(skipped_then_none.addresses()[0].role(), Role::Variant);
    let skipped_at_the_end = playlist("#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=1,REQ-X=1\n");
    assert_eq!(skipped_at_the_end.addresses(), &[] as &[Address]);
}

#[test]
fn a_variant_has_its_address_on_a_line_after_it() {
    assert_eq!(
        refused("#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=1\n"),
        ("variant_without_address", 2)
    );
    assert_eq!(
        refused("#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=1\n#EXT-X-STREAM-INF:BANDWIDTH=2\nv.m3u8"),
        ("variant_without_address", 2)
    );
    let read = playlist("#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=1\n#EXT-X-UNKNOWN\n\nv.m3u8");
    assert_eq!(read.addresses()[0].role(), Role::Variant);
}

#[test]
fn a_playlist_is_of_one_kind() {
    assert_eq!(
        refused("#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=1\nv.m3u8\n#EXTINF:1,\ns.ts"),
        ("mixed_kinds", 4)
    );
    assert_eq!(
        refused(
            "#EXTM3U\n#EXT-X-TARGETDURATION:1\n#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"a\",NAME=\"b\""
        ),
        ("mixed_kinds", 3)
    );
    assert_eq!(
        refused("#EXTM3U\n#EXT-X-SESSION-DATA:DATA-ID=\"a\",VALUE=\"b\"\nstray.ts"),
        ("mixed_kinds", 3)
    );
    let empty = playlist("#EXTM3U\n#EXT-X-VERSION:7\n#EXT-X-INDEPENDENT-SEGMENTS");
    assert_eq!(empty.kind(), PlaylistKind::Either);
    assert_eq!(empty.version(), Some(7));
    assert_eq!(playlist("#EXTM3U\n").kind(), PlaylistKind::Either);
    assert_eq!(
        playlist("#EXTM3U\n#EXT-X-TARGETDURATION:1\n").kind(),
        PlaylistKind::Media
    );
    assert_eq!(
        playlist("#EXTM3U\n#EXT-X-SESSION-DATA:DATA-ID=\"a\",VALUE=\"b\"\n").kind(),
        PlaylistKind::Multivariant
    );
    // A skipped tag says nothing of the kind.
    let skipped = playlist("#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=1,REQ-X=1\nv.m3u8\n");
    assert_eq!(skipped.kind(), PlaylistKind::Either);
}

/// A line with spaces before its `#` is a tag or a comment to a player that
/// trims it and an address to one that does not, so it is neither here.
#[test]
fn a_line_with_spaces_before_its_hash_is_skipped_for_them() {
    let read = playlist(
        "#EXTM3U\n #EXT-X-KEY:METHOD=AES-128,URI=\"https://elsewhere.example/k\"\n  # a comment\n#EXTINF:1,\ns.ts\n",
    );
    assert_eq!(reasons(&read), [(2, Skip::Indented), (3, Skip::Indented)]);
    assert_eq!(
        resolved(&read),
        [Some("https://door.home:8443/library/1/s.ts")]
    );
    assert_eq!(read.tags().len(), 2);
    // It is no address of the variant before it, whose address comes after.
    let variant = playlist("#EXTM3U\n#EXT-X-STREAM-INF:BANDWIDTH=1\n #v.m3u8\nv.m3u8\n");
    assert_eq!(reasons(&variant), [(3, Skip::Indented)]);
    assert_eq!(variant.addresses()[0].line(), 4);
    assert_eq!(variant.kind(), PlaylistKind::Multivariant);
    // Nor does it make a playlist a media one, as an address would.
    assert_eq!(playlist("#EXTM3U\n #s.ts\n").kind(), PlaylistKind::Either);
    // A `#` inside an address is the address's.
    let inside = playlist("#EXTM3U\n#EXTINF:1,\n s.ts#t=1\n");
    assert_eq!(inside.addresses()[0].reference(), "s.ts#t=1");
}

#[test]
fn a_known_tag_s_value_is_in_its_form() {
    for good in [
        "#EXT-X-ENDLIST",
        "#EXT-X-TARGETDURATION:6",
        "#EXT-X-PLAYLIST-TYPE:VOD",
        "#EXTINF:6.006,",
        "#EXTINF:6,a title, with commas",
        "#EXT-X-BYTERANGE:1000",
        "#EXT-X-BYTERANGE:1000@20",
        "#EXT-X-PROGRAM-DATE-TIME:2026-01-01T00:00:00.000Z",
    ] {
        assert!(
            read(format!("#EXTM3U\n{good}").as_bytes(), &options()).is_ok(),
            "{good}"
        );
    }
    for bad in [
        "#EXT-X-ENDLIST:",
        "#EXT-X-ENDLIST:YES",
        "#EXT-X-TARGETDURATION",
        "#EXT-X-TARGETDURATION:6.0",
        "#EXT-X-PLAYLIST-TYPE:\"VOD\"",
        "#EXT-X-PLAYLIST-TYPE:",
        "#EXTINF:6",
        "#EXTINF:-1,",
        "#EXT-X-BYTERANGE:1000@",
        "#EXT-X-BYTERANGE:@1",
        "#EXT-X-PROGRAM-DATE-TIME:",
        "#EXT-X-KEY",
    ] {
        assert_eq!(refused(&format!("#EXTM3U\n{bad}")), ("bad_tag", 2), "{bad}");
    }
}

#[test]
fn an_attribute_list_is_held_to_its_grammar() {
    assert_eq!(refused("#EXTM3U\n#EXT-X-MAP:"), ("bad_attributes", 2));
    assert_eq!(
        refused("#EXTM3U\n#EXT-X-MAP:URI=\"init.mp4"),
        ("bad_attributes", 2)
    );
    assert_eq!(
        refused("#EXTM3U\n#EXT-X-MAP:uri=\"init.mp4\""),
        ("bad_attributes", 2)
    );
    assert_eq!(
        refused("#EXTM3U\n#EXT-X-MAP:URI=\"a\",URI=\"b\""),
        ("repeated_attribute", 2)
    );
    let error = read(b"#EXTM3U\n#EXT-X-MAP:URI=\"a\",X", &options()).unwrap_err();
    assert_eq!(error.at(), 28);
}

#[test]
fn an_address_attribute_is_a_quoted_string_that_says_something() {
    assert_eq!(
        refused("#EXTM3U\n#EXT-X-MAP:URI=init.mp4"),
        ("unquoted_address", 2)
    );
    assert_eq!(
        refused("#EXTM3U\n#EXT-X-MAP:URI=\"\""),
        ("empty_address", 2)
    );
    let quoted = playlist("#EXTM3U\n#EXT-X-MAP:URI=\"a,URI=b\"");
    assert_eq!(quoted.addresses()[0].reference(), "a,URI=b");
}

#[test]
fn a_value_that_only_looks_like_an_address_attribute_is_read_by_its_own() {
    let read = playlist("#EXTM3U\n#EXT-X-MEDIA:NAME=\"x,URI=seg.ts\",URI=\"a.m3u8\",XURI=\"no\"");
    assert_eq!(read.addresses().len(), 1);
    assert_eq!(read.addresses()[0].reference(), "a.m3u8");
}

#[test]
fn variables_are_defined_before_they_are_used_and_replaced_once() {
    let text = "#EXTM3U\n#EXT-X-DEFINE:QUERYPARAM=\"base\"\n#EXT-X-DEFINE:NAME=\"iv\",VALUE=\"0A\"\n#EXT-X-DEFINE:NAME=\"seg\",VALUE=\"{$base}\"\n#EXT-X-KEY:METHOD=AES-128,URI=\"{$base}k\",IV=0x{$iv}\n#EXTINF:1,\n{$seg}a.ts\n";
    let at = Options::new()
        .address("https://a.example/m.m3u8?base=https%3A%2F%2Fcdn.example%2F%7B%24iv%7D");
    let read = read(text.as_bytes(), &at).unwrap();
    assert_eq!(
        resolved(&read),
        [
            Some("https://cdn.example/{$iv}k"),
            Some("https://cdn.example/{$iv}a.ts")
        ]
    );
    assert_eq!(
        read.tags()[4].attribute("IV").and_then(Value::as_hex_bytes),
        Some(vec![0x0a])
    );
    assert_eq!(read.variables().len(), 3);
    assert_eq!(
        read.variables().get("seg"),
        Some("https://cdn.example/{$iv}")
    );
}

#[test]
fn a_reference_to_no_variable_before_it_is_refused() {
    assert_eq!(
        refused("#EXTM3U\n#EXTINF:1,\n{$a}.ts\n#EXT-X-DEFINE:NAME=\"a\",VALUE=\"x\""),
        ("undefined_variable", 3)
    );
    let error = read(b"#EXTM3U\n#EXT-X-MAP:URI=\"x{$a}\"", &options()).unwrap_err();
    assert_eq!((error.kind(), error.at()), ("undefined_variable", 25));
    assert_eq!(
        refused("#EXTM3U\n#EXT-X-DEFINE:NAME=\"a\",VALUE=\"{$a}\""),
        ("undefined_variable", 2)
    );
    let unread =
        playlist("#EXTM3U\n#EXT-X-MEDIA:TYPE=AUDIO,GROUP-ID=\"a\",NAME=\"b\",CHANNELS={$x}");
    assert_eq!(
        unread.tags()[1].attribute("CHANNELS").map(Value::text),
        Some("{$x}")
    );
}

#[test]
fn a_definition_names_one_variable_in_one_way() {
    for bad in [
        "#EXT-X-DEFINE:VALUE=\"x\"",
        "#EXT-X-DEFINE:NAME=\"a\"",
        "#EXT-X-DEFINE:NAME=\"a\",IMPORT=\"b\",VALUE=\"x\"",
        "#EXT-X-DEFINE:NAME=a,VALUE=\"x\"",
        "#EXT-X-DEFINE:NAME=\"a.b\",VALUE=\"x\"",
        "#EXT-X-DEFINE:NAME=\"a\",VALUE=x",
        "#EXT-X-DEFINE:IMPORT=\"a\",VALUE=\"x\"",
        "#EXT-X-DEFINE:NAME=\"{$a}\",VALUE=\"x\"",
    ] {
        assert_eq!(
            refused(&format!("#EXTM3U\n{bad}")),
            ("bad_define", 2),
            "{bad}"
        );
    }
    assert_eq!(
        refused(
            "#EXTM3U\n#EXT-X-DEFINE:NAME=\"a\",VALUE=\"1\"\n#EXT-X-DEFINE:NAME=\"a\",VALUE=\"2\""
        ),
        ("repeated_variable", 3)
    );
    let other = playlist("#EXTM3U\n#EXT-X-DEFINE:NAME=\"a\",VALUE=\"\",X-OTHER=1");
    assert_eq!(other.variables().get("a"), Some(""));
}

#[test]
fn an_import_reads_the_multivariant_playlist_s_variables() {
    let imported = Variables::new().with("token", "t1").unwrap();
    let text = "#EXTM3U\n#EXT-X-DEFINE:IMPORT=\"token\"\n#EXTINF:1,\ns.ts?t={$token}\n";
    let read = read(text.as_bytes(), &options().imported(imported.clone())).unwrap();
    assert_eq!(read.addresses()[0].reference(), "s.ts?t=t1");
    assert_eq!(refused(text), ("unimported_variable", 2));
    let other = Variables::new().with("other", "x").unwrap();
    let error = super::read(text.as_bytes(), &options().imported(other)).unwrap_err();
    assert_eq!(error.kind(), "unimported_variable");
    let multivariant =
        "#EXTM3U\n#EXT-X-DEFINE:IMPORT=\"token\"\n#EXT-X-STREAM-INF:BANDWIDTH=1\nv.m3u8";
    let error = super::read(
        multivariant.as_bytes(),
        &options().imported(imported.clone()),
    )
    .unwrap_err();
    assert_eq!((error.kind(), error.line()), ("bad_define", 2));
    // A playlist no line makes multivariant may import, and is of neither
    // kind.
    let header = "#EXTM3U\n#EXT-X-DEFINE:IMPORT=\"token\"\n";
    let read = super::read(header.as_bytes(), &options().imported(imported)).unwrap();
    assert_eq!(read.kind(), PlaylistKind::Either);
    assert_eq!(read.variables().get("token"), Some("t1"));
}

#[test]
fn a_query_parameter_is_read_from_the_playlist_s_address() {
    let text = "#EXTM3U\n#EXT-X-DEFINE:QUERYPARAM=\"token\"\n#EXTINF:1,\ns.ts?t={$token}\n";
    let at = Options::new().address("https://a.example/p/m.m3u8?token=a%2Fb");
    let read = read(text.as_bytes(), &at).unwrap();
    assert_eq!(read.addresses()[0].reference(), "s.ts?t=a/b");
    assert_eq!(refused(text), ("missing_query_parameter", 2));
    let without = super::read(text.as_bytes(), &Options::new()).unwrap_err();
    assert_eq!(without.kind(), "missing_query_parameter");
    let bad = Options::new().address("https://a.example/m.m3u8?token=%22");
    assert_eq!(
        super::read(text.as_bytes(), &bad).unwrap_err().kind(),
        "bad_query_parameter"
    );
}

#[test]
fn without_an_address_only_an_absolute_reference_is_resolved() {
    let read = super::read(
        b"#EXTM3U\n#EXTINF:1,\nrelative.ts\n#EXTINF:1,\nHTTPS://A.example/./b/../c.ts?x#y\n",
        &Options::new(),
    )
    .unwrap();
    assert_eq!(resolved(&read), [None, Some("HTTPS://A.example/c.ts?x#y")]);
    assert_eq!(
        super::read(b"#EXTM3U", &Options::new().address("/main.m3u8"))
            .unwrap_err()
            .kind(),
        "relative_base"
    );
}

#[test]
fn an_address_line_empty_once_replaced_is_refused() {
    assert_eq!(
        refused("#EXTM3U\n#EXT-X-DEFINE:NAME=\"e\",VALUE=\"\"\n#EXTINF:1,\n{$e}"),
        ("empty_address", 4)
    );
}

#[test]
fn a_playlist_is_read_within_its_limits() {
    let text = "#EXTM3U\n#EXTINF:1,\na.ts\n";
    let exact = Limits::default().bytes(text.len()).lines(3).expanded(0);
    assert!(read(text.as_bytes(), &Options::new().limits(exact)).is_ok());
    let short = Options::new().limits(exact.bytes(text.len() - 1));
    let error = read(text.as_bytes(), &short).unwrap_err();
    assert_eq!(
        error.reason(),
        Kind::TooLarge {
            limit: text.len() - 1
        }
    );
    let few = Options::new().limits(Limits::default().bytes(100).lines(2).expanded(0));
    let error = read(text.as_bytes(), &few).unwrap_err();
    assert_eq!(
        (error.reason(), error.line()),
        (Kind::TooManyLines { limit: 2 }, 3)
    );
    let large = read(
        b"#EXTM3U\n# \xff",
        &Options::new().limits(Limits::default().bytes(5).lines(9).expanded(9)),
    );
    assert_eq!(large.unwrap_err().kind(), "too_large");
    let cut = read(
        b"#EXTM3U\n# \xc3\xa9",
        &Options::new().limits(Limits::default().bytes(11).lines(9).expanded(9)),
    );
    assert_eq!(cut.unwrap_err().line(), 2);
}

#[test]
fn what_variables_add_is_held_to_its_limit() {
    let text = "#EXTM3U\n#EXT-X-DEFINE:NAME=\"a\",VALUE=\"1234\"\n#EXTINF:1,\n{$a}{$a}\n";
    let enough = Options::new().limits(Limits::default().bytes(100).lines(9).expanded(8));
    assert!(read(text.as_bytes(), &enough).is_ok());
    let short = Options::new().limits(Limits::default().bytes(100).lines(9).expanded(7));
    let error = read(text.as_bytes(), &short).unwrap_err();
    assert_eq!(
        (error.reason(), error.line()),
        (Kind::TooExpanded { limit: 7 }, 4)
    );
}

#[test]
fn a_playlist_never_shows_what_it_says() {
    let read = playlist(
        "#EXTM3U\n#EXT-X-DEFINE:NAME=\"t\",VALUE=\"hush\"\n#EXT-X-KEY:METHOD=AES-128,URI=\"k?token=hush\"\n#EXTINF:1,\ns.ts?token=hush\n# hush\n",
    );
    let shown = format!(
        "{read:?} {:?} {:?} {:?}",
        read.tags(),
        read.addresses(),
        read.skipped()
    );
    assert!(!shown.contains("hush"), "{shown}");
    assert!(shown.starts_with(
        "Playlist { kind: Media, version: None, tags: 4, addresses: 2, skipped: 1, variables: 1 }"
    ));
    assert!(
        shown.contains(
            "Tag { line: 3, name: \"EXT-X-KEY\", attributes: [\"METHOD\", \"URI\"], .. }"
        )
    );
    assert!(shown.contains("Address { line: 3, role: Attribute, tag: Some(\"EXT-X-KEY\"), attribute: Some(\"URI\"), .. }"));
}

#[test]
fn the_names_of_kinds_roles_and_reasons_are_the_vectors_words() {
    assert_eq!(PlaylistKind::Media.name(), "media");
    assert_eq!(PlaylistKind::Multivariant.name(), "multivariant");
    assert_eq!(PlaylistKind::Either.name(), "either");
    assert_eq!(Role::Segment.name(), "segment");
    assert_eq!(Role::Variant.name(), "variant");
    assert_eq!(Role::Attribute.name(), "attribute");
    let names = [
        (Skip::Blank, "blank"),
        (Skip::Comment, "comment"),
        (Skip::TagCase, "tag_case"),
        (Skip::UnknownTag, "unknown_tag"),
        (Skip::RequiredAttribute, "required_attribute"),
        (Skip::SkippedVariant, "skipped_variant"),
        (Skip::Indented, "indented"),
    ];
    for (skip, name) in names {
        assert_eq!(skip.name(), name);
    }
}

#[test]
fn a_tag_answers_its_parts() {
    let read = playlist("#EXTM3U\n#EXTINF:6.006,title\n#EXT-X-MAP:URI=\"i\"\nx");
    let inf = &read.tags()[1];
    assert_eq!(
        (inf.line(), inf.name(), inf.value()),
        (2, "EXTINF", Some("6.006,title"))
    );
    assert_eq!(inf.attributes(), &[] as &[Attribute]);
    assert_eq!(inf.attribute("URI"), None);
    let map = &read.tags()[2];
    assert_eq!(map.attributes()[0].name(), "URI");
    assert_eq!(map.attributes()[0].value().as_quoted(), Some("i"));
    assert_eq!(read.tags()[0].value(), None);
    assert_eq!(read.skipped().first().map(Skipped::span), None);
    let blank = playlist("#EXTM3U\n \n");
    assert_eq!(blank.skipped()[0].span(), 8..9);
}

#[test]
fn what_a_tag_says_outlives_the_playlist_it_was_read_in() {
    let text = "#EXTM3U\n#EXT-X-MAP:URI=\"i\"\n#EXTINF:6.006,a title\ns\n";
    let said: Vec<(&'static str, Option<&str>)> = {
        let playlist = read(text.as_bytes(), &Options::new()).unwrap();
        let tags = playlist.tags().iter();
        tags.map(|tag| (tag.name(), tag.value())).collect()
    };
    assert_eq!(
        said,
        [
            ("EXTM3U", None),
            ("EXT-X-MAP", Some("URI=\"i\"")),
            ("EXTINF", Some("6.006,a title")),
        ]
    );
}

#[test]
fn a_tag_s_form_is_checked_whatever_its_value() {
    assert!(formed(Form::Bare, None));
    assert!(!formed(Form::Attributes, None));
    assert!(!formed(Form::Text, None));
    assert!(!formed(Form::Inf, None));
}
