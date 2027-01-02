use super::*;

const FILE: &str = "<?xml version=\"1.0\"?>\n<config>\n  <!-- Where it listens. -->\n  <port>80</port> <!-- inside -->\n  <server name='a'>\n    <url>http://a</url>\n  </server>\n  <server name='b'/>\n</config>\n";

fn steps(path: &str) -> Vec<&str> {
    path.split('.').collect()
}

fn got(text: &str, path: &str) -> Option<String> {
    get(text, &steps(path), Limits::new()).unwrap()
}

fn put(text: &str, path: &str, value: &str) -> Result<String, &'static str> {
    set(text, &steps(path), value, Limits::new()).map_err(|error| error.kind())
}

#[test]
fn an_element_and_an_attribute_are_reached_from_the_root_s_name_on() {
    assert_eq!(got(FILE, "config.port").as_deref(), Some("80"));
    assert_eq!(got(FILE, "config.server.url").as_deref(), Some("http://a"));
    assert_eq!(got(FILE, "config.server.@name").as_deref(), Some("a"));
    assert_eq!(got(FILE, "config.server.0.@name").as_deref(), Some("a"));
    assert_eq!(got(FILE, "config.server.1.@name").as_deref(), Some("b"));
    assert_eq!(got(FILE, "config.server.1").as_deref(), Some(""));
    assert_eq!(got(FILE, "config.0.port").as_deref(), Some("80"));
    for nothing in [
        "config",
        "port",
        "config.server",
        "config.server.2",
        "config.server.2.url",
        "config.server.0.0",
        "config.server.1.url",
        "config.server.00.url",
        "config.@name",
        "config.1",
        "0",
    ] {
        assert_eq!(got(FILE, nothing), None, "{nothing}");
    }
    // A name is the one written, its prefix with it, and what is said is
    // said whole.
    let text = "<s:a x:b='1&#9;'> v<!-- c --><![CDATA[<w>]]>&amp; </s:a>";
    assert_eq!(got(text, "s:a").as_deref(), Some(" v<w>& "));
    assert_eq!(got(text, "s:a.@x:b").as_deref(), Some("1\t"));
    assert_eq!(got(text, "a"), None);
    assert_eq!(got(text, "s:a.@b"), None);
}

#[test]
fn a_path_no_element_can_have_is_refused() {
    for path in [
        &["@a"][..],
        &[],
        &["a", "@"],
        &["a", "@b", "c"],
        &["a", "@b", "@c"],
    ] {
        let read = get("<a/>", path, Limits::new()).map_err(|error| error.kind());
        assert_eq!(read, Err("path"), "{path:?}");
        let written = set("<a/>", path, "x", Limits::new()).map_err(|error| error.kind());
        assert_eq!(written, Err("path"), "{path:?}");
    }
}

#[test]
fn a_value_written_over_changes_its_own_bytes() {
    assert_eq!(
        put(FILE, "config.port", "8<1"),
        Ok(FILE.replace(">80<", ">8&lt;1<"))
    );
    assert_eq!(
        put(FILE, "config.server.1.@name", "it's"),
        Ok(FILE.replace("'b'", "'it&apos;s'"))
    );
    assert_eq!(
        put(FILE, "config.server.1", "x"),
        Ok(FILE.replace("<server name='b'/>", "<server name='b'>x</server>"))
    );
    for (text, path, value, written) in [
        ("<a />", "a", "x", "<a>x</a>"),
        ("<a b='1' />", "a", "x", "<a b='1'>x</a>"),
        ("<a></a>", "a", "x", "<a>x</a>"),
        ("<a><![CDATA[1]]></a>", "a", "2&", "<a>2&amp;</a>"),
        ("<a>1</a>\r\n", "a", "x\ny", "<a>x\r\ny</a>\r\n"),
        ("<a>1</a>\n", "a", "x\ry", "<a>x&#13;y</a>\n"),
        // What says the value already stays as it is written.
        (
            "<a><![CDATA[1]]><!-- c --></a>",
            "a",
            "1",
            "<a><![CDATA[1]]><!-- c --></a>",
        ),
        ("<a b='&#49;'/>", "a.@b", "1", "<a b='&#49;'/>"),
        ("<a/>", "a", "", "<a/>"),
        // An attribute is added after the last.
        ("<a/>", "a.@b", "\"", "<a b=\"&quot;\"/>"),
        ("<a >x</a>", "a.@b", "1", "<a b=\"1\" >x</a>"),
        ("<a b='1' />", "a.@c", "2", "<a b='1' c=\"2\" />"),
    ] {
        assert_eq!(put(text, path, value), Ok(written.to_owned()), "{text}");
    }
}

#[test]
fn an_element_is_added_after_the_last_as_that_one_stands() {
    assert_eq!(
        put(FILE, "config.user.name", "x"),
        Ok(FILE.replace(
            "'b'/>\n",
            "'b'/>\n  <user>\n    <name>x</name>\n  </user>\n"
        ))
    );
    assert_eq!(
        put(FILE, "config.server.1.url", "x"),
        Ok(FILE.replace(
            "<server name='b'/>",
            "<server name='b'>\n    <url>x</url>\n  </server>"
        ))
    );
    for (text, path, written) in [
        ("<a/>", "a.b", "<a>\n  <b>v</b>\n</a>"),
        ("\u{feff}<a/>", "a.b", "\u{feff}<a>\n  <b>v</b>\n</a>"),
        ("<a></a>\r\n", "a.b", "<a>\r\n  <b>v</b>\r\n</a>\r\n"),
        ("<a>  </a>", "a.b", "<a>\n  <b>v</b>\n</a>"),
        ("<a>\n</a>", "a.b", "<a>\n  <b>v</b>\n</a>"),
        (
            "<a>\n\t<b/>\n</a>",
            "a.b.c.d",
            "<a>\n\t<b>\n\t\t<c>\n\t\t\t<d>v</d>\n\t\t</c>\n\t</b>\n</a>",
        ),
        ("<a>\n<b/>\n</a>", "a.c", "<a>\n<b/>\n<c>v</c>\n</a>"),
        (
            "<a>\n<b/>\n</a>",
            "a.b.c",
            "<a>\n<b>\n  <c>v</c>\n</b>\n</a>",
        ),
        // Where the last one has no line of its own, nor has the new one.
        ("<a><b/></a>", "a.c.d", "<a><b/><c><d>v</d></c></a>"),
        ("<a><b/></a>", "a.b.c", "<a><b><c>v</c></b></a>"),
        ("<a><b> </b></a>", "a.b.c", "<a><b><c>v</c> </b></a>"),
        ("<a>\n  <b/></a>", "a.c", "<a>\n  <b/>\n  <c>v</c></a>"),
        // A comment after the last is the last one's.
        (
            "<a>\n  <b/> <!-- b -->\n</a>",
            "a.c",
            "<a>\n  <b/> <!-- b -->\n  <c>v</c>\n</a>",
        ),
        (
            "<a><!-- c --></a>",
            "a.b",
            "<a><!-- c -->\n  <b>v</b>\n</a>",
        ),
        ("<a/>", "a.b.@c", "<a>\n  <b c=\"v\"/>\n</a>"),
        (
            "<a/>",
            "a.b.c.@d",
            "<a>\n  <b>\n    <c d=\"v\"/>\n  </b>\n</a>",
        ),
    ] {
        assert_eq!(
            put(text, path, "v"),
            Ok(written.to_owned()),
            "{text} {path}"
        );
    }
}

#[test]
fn an_edit_that_would_lose_or_guess_is_refused_by_why_and_where() {
    for (text, path, kind, at) in [
        ("\n<a><b/></a>", "a", Kind::NotScalar, Some(1)),
        ("<a>1<!-- c --></a>", "a", Kind::NotScalar, Some(0)),
        ("<a>1<?p?></a>", "a", Kind::NotScalar, Some(0)),
        ("<!-- c --><a/>", "b", Kind::NoPath, Some(10)),
        ("<!-- c --><a/>", "0", Kind::NoPath, Some(10)),
        ("<a><b/></a>", "a.b.1", Kind::NoPath, Some(3)),
        ("<a><b/></a>", "a.b.c.0", Kind::NoPath, Some(3)),
        ("<a><b>x</b></a>", "a.b.c", Kind::Mismatch, Some(3)),
        ("<a>x<b/></a>", "a.c", Kind::Mismatch, Some(0)),
        ("<a/>", "a.b c", Kind::Key, None),
        ("<a/>", "a.-b", Kind::Key, None),
        ("<a/>", "a.b><c/><b", Kind::Key, None),
        ("<a/>", "a.!DOCTYPE", Kind::Key, None),
        ("<a/>", "a.@b='1' c", Kind::Key, None),
        ("<a/>", "a.b.@c d", Kind::Key, None),
    ] {
        let error = set(text, &steps(path), "v", Limits::new()).unwrap_err();
        assert_eq!((error.reason(), error.at()), (kind, at), "{text} {path}");
        let named = error.path().map(<[String]>::len);
        assert_eq!(named, Some(steps(path).len()), "{path}");
    }
    for path in ["a", "a.@b", "a.c", "a.c.@d"] {
        let error = set("<a/>", &steps(path), "x\u{1}", Limits::new()).unwrap_err();
        assert_eq!(error.reason(), Kind::Xml(Reason::Unwritable));
        assert_eq!((error.at(), error.path().is_some()), (None, true));
    }
}

#[test]
fn a_file_that_does_not_read_is_refused_by_why() {
    let deep = "<a>".repeat(MOST_DEPTH) + &"</a>".repeat(MOST_DEPTH);
    assert!(get(&deep, &["a"], Limits::new()).is_ok());
    let deeper = format!("<a>{deep}</a>");
    for (text, reason, name, says) in [
        (
            "<!DOCTYPE a><a/>",
            Reason::Doctype,
            "xml_doctype",
            "a document type is not read",
        ),
        (
            "<a>&e;</a>",
            Reason::Entity,
            "xml_entity",
            "an entity is not one of the five XML defines",
        ),
        ("", Reason::NoRoot, "xml_no_root", "the file has no element"),
        ("<a/><b/>", Reason::Malformed, "xml", "the file is not XML"),
    ] {
        for read in [
            get(text, &["a"], Limits::new()).unwrap_err(),
            set(text, &["a"], "x", Limits::new()).unwrap_err(),
        ] {
            assert_eq!(read.reason(), Kind::Xml(reason));
            assert_eq!((read.kind(), read.path()), (name, None));
            assert_eq!(reason.to_string(), says);
        }
    }
    // Elements nested past the depth are a bound, as in every format.
    for read in [
        get(&deeper, &["a"], Limits::new()).unwrap_err(),
        set(&deeper, &["a"], "x", Limits::new()).unwrap_err(),
    ] {
        let limit = MOST_DEPTH;
        assert_eq!(read.reason(), Kind::TooDeep { most: limit });
        assert_eq!((read.kind(), read.path()), ("too_deep", None));
        assert_eq!(read.at(), Some(3 * MOST_DEPTH));
        assert!(read.reason().is_bound());
    }
    assert_eq!(Reason::Unwritable.name(), "xml_unwritable");
    assert_eq!(
        Reason::Unwritable.to_string(),
        "the value holds a character XML cannot hold"
    );
    let ids = [
        (Reason::Doctype, "config.xml.doctype"),
        (Reason::Entity, "config.xml.entity"),
        (Reason::NoRoot, "config.xml.no_root"),
        (Reason::Malformed, "config.xml.malformed"),
        (Reason::Unwritable, "config.xml.unwritable"),
    ];
    for (reason, id) in ids {
        assert_eq!(lunarlight_said::Says::said(&reason).id(), id);
    }
}

#[test]
fn a_file_is_held_to_the_limits_as_it_is_read_and_as_it_is_written() {
    let kind = |limits, path: &str| {
        set("<a>1</a>", &steps(path), "12", limits).map_err(|error| error.kind())
    };
    let limits = Limits::new().bytes(9);
    assert_eq!(kind(limits, "a"), Ok("<a>12</a>".to_owned()));
    assert_eq!(kind(limits.bytes(8), "a"), Err("too_large"));
    assert_eq!(kind(limits.bytes(7), "a"), Err("too_large"));
    let read = get("<a>1</a>", &["a"], limits.bytes(7)).unwrap_err();
    assert_eq!(read.kind(), "too_large");
    let added = |lines| {
        let limits = Limits::new().lines(lines);
        set("<a/>", &["a", "b"], "1", limits).map_err(|error| error.kind())
    };
    assert_eq!(added(3), Ok("<a>\n  <b>1</b>\n</a>".to_owned()));
    assert_eq!(added(2), Err("too_many_lines"));
    // Elements added past the depth are refused for it.
    let path = vec!["a"; MOST_DEPTH + 1];
    let refused =
        |path: &[&str]| set("<a/>", path, "1", Limits::new()).map_err(|error| error.kind());
    assert_eq!(refused(&path), Err("too_deep"));
    assert!(refused(&path[1..]).is_ok());
}

#[test]
fn a_path_far_past_the_depth_is_refused_before_its_elements_are_built() {
    let path = vec!["a"; 100_000];
    let error = set("<a/>", &path, "1", Limits::new()).unwrap_err();
    assert_eq!(error.reason(), Kind::TooDeep { most: MOST_DEPTH });
    assert_eq!(
        (error.at(), error.path().map(<[String]>::len)),
        (None, Some(100_000))
    );
    // An index names an element beside another, so it is no level deeper.
    let mut indexed = vec!["a"; MOST_DEPTH];
    indexed.insert(1, "0");
    let written = set("<a/>", &indexed, "1", Limits::new()).unwrap();
    assert!(written.contains("<a>1</a>"));
}

#[test]
fn elements_added_are_written_only_until_they_pass_the_bytes() {
    let text = "<r>\n  <a/>\n</r>\n";
    let root = read(text, Limits::new()).unwrap();
    let written = |most| added(text, &root, &root, &["b", "c"], "<d>1</d>", most).1;
    // An element is opened while what is written is no longer than
    // `most`, as long as it included.
    assert_eq!(written(2), "\n  <d>1</d>");
    assert_eq!(written(3), "\n  <b>\n    <d>1</d>\n  </b>");
    assert_eq!(
        written(11),
        "\n  <b>\n    <c>\n      <d>1</d>\n    </c>\n  </b>"
    );
}

#[test]
fn elements_added_under_a_wide_indentation_stop_at_the_bytes() {
    // The file indents by half its bytes, so each element added is indented
    // as wide as the file, and wider: what is written stops once it passes
    // the bytes, and is refused for them at the byte the whole would be.
    let text = format!("<r>\n{}<a/>\n</r>\n", " ".repeat(500_000));
    let names: Vec<String> = (0..60).map(|name| format!("e{name}")).collect();
    let mut path = vec!["r"];
    path.extend(names.iter().map(String::as_str));
    let error = set(&text, &path, "1", Limits::new()).unwrap_err();
    let limit = Limits::new().most_bytes();
    // The file's first two lines, and the first element's, end before that
    // byte, and the second element's indentation holds it.
    assert_eq!(
        (error.reason(), error.at(), error.line()),
        (Kind::TooLarge { most: limit }, Some(limit), Some(4))
    );
}
