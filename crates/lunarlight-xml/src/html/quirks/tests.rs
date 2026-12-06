use super::*;

#[test]
fn a_document_type_of_html_is_not_quirky() {
    for inner in [
        "html",
        "HTML",
        "html SYSTEM \"about:legacy-compat\"",
        "html PUBLIC \"-//W3C//DTD XHTML 1.0 Transitional//EN\" \"http://www.w3.org/TR/xhtml1/DTD/xhtml1-transitional.dtd\"",
        "html PUBLIC \"-//W3C//DTD XHTML 1.0 Strict//EN\" \"x.dtd\"",
        "html PUBLIC \"-//W3C//DTD HTML 4.01 Transitional//EN\" \"http://www.w3.org/TR/html4/loose.dtd\"",
        "html PUBLIC \"-//W3C//DTD HTML 4.01//EN\"",
        "html PUBLIC '-//W3C//DTD HTML 4.01//EN' 'x' trailing",
        "html PUBLIC\"x\"\"y\"",
    ] {
        assert!(!quirky(inner), "{inner}");
    }
}

#[test]
fn an_old_or_odd_document_type_is_quirky() {
    for inner in [
        "",
        "svg",
        "html PUBLIC \"-//W3C//DTD HTML 4.01 Transitional//EN\"",
        "html PUBLIC \"-//W3C//DTD HTML 4.01 Frameset//EN\"",
        "html PUBLIC \"-//W3C//DTD HTML 3.2 Final//EN\"",
        "html PUBLIC \"-//IETF//DTD HTML//EN\" \"x\"",
        "html PUBLIC \"HTML\"",
        "html PUBLIC \"-/W3C/DTD HTML 4.0 Transitional/EN\"",
        "html SYSTEM \"http://www.ibm.com/data/dtd/v11/ibmxhtml1-transitional.dtd\"",
        "html PUBLIC",
        "html PUBLIC x",
        "html PUBLIC \"x",
        "html PUBLIC \"x\" y",
        "html SYSTEM",
        "html SYSTEM x",
        "html other",
        "html \u{e9}xtras",
    ] {
        assert!(quirky(inner), "{inner}");
    }
}

#[test]
fn what_a_document_type_declares_is_read_from_its_parts() {
    assert_eq!(
        declared("html PUBLIC \"a\" 'b'"),
        Declared {
            name: "html",
            public: Some("a"),
            system: Some("b"),
            forced: false
        }
    );
    assert_eq!(
        declared("html\tsystem\n'b'"),
        Declared {
            name: "html",
            public: None,
            system: Some("b"),
            forced: false
        }
    );
    assert_eq!(quoted("'a'b"), Some(("a", "b")));
    assert_eq!(quoted("a"), None);
    assert_eq!(quoted(""), None);
}
