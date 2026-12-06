use super::*;

fn kind(text: &str, at: usize, cdata: bool) -> String {
    match token(text, at, cdata).expect("it is a token") {
        Token::Text(range) => format!("text {range:?}"),
        Token::Start(tag) => format!("start {} {:?} {}", tag.name, tag.outer, tag.slash),
        Token::End { outer, name } => format!("end {name} {outer:?}"),
        Token::Comment(markup) => format!("comment {:?} {:?}", markup.outer, markup.inner()),
        Token::Doctype(markup) => format!("doctype {:?} {:?}", markup.outer, markup.inner()),
        Token::CData(outer, inner) => format!("cdata {outer:?} {inner:?}"),
        Token::Stray(outer) => format!("stray {outer:?}"),
        Token::Eof => "eof".to_owned(),
    }
}

#[test]
fn each_token_says_where_it_ends() {
    let cases = [
        ("a<b>", 0, "text 0..1"),
        ("a<b>", 1, "start b 1..4 false"),
        ("a<b>", 4, "eof"),
        ("a < b <", 0, "text 0..7"),
        ("<br/>", 0, "start br 0..5 true"),
        ("<br / >", 0, "start br 0..7 false"),
        ("</p >", 0, "end p 0..5"),
        ("</p a='>'>", 0, "end p 0..10"),
        ("</>x", 0, "stray 0..3"),
        ("<!--a-->", 0, "comment 0..8 4..5"),
        ("<!-->", 0, "comment 0..5 4..4"),
        ("<!--->", 0, "comment 0..6 4..4"),
        ("<!--a--", 0, "comment 0..7 4..5"),
        ("<?a>b", 0, "comment 0..4 1..3"),
        ("</ a>b", 0, "comment 0..5 2..4"),
        ("<!a", 0, "comment 0..3 2..3"),
        ("<!DocType  html >", 0, "doctype 0..17 11..16"),
        ("<!doctype", 0, "doctype 0..9 9..9"),
        ("<![CDATA[a]]>", 0, "cdata 0..13 9..10"),
        ("<![CDATA[a", 0, "cdata 0..10 9..10"),
        ("<![CDATA[a]]>", 1, "text 1..13"),
    ];
    for (text, at, said) in cases {
        let cdata = text.contains("CDATA") && at == 0;
        assert_eq!(kind(text, at, cdata), said, "{text}");
    }
    assert_eq!(kind("<![CDATA[a]]>", 0, false), "comment 0..13 2..12");
}

#[test]
fn a_tag_the_text_ends_in_is_refused_at_its_start() {
    for text in [
        "<a", "<a ", "<a b", "<a b=", "<a b=\"", "<a b=c", "<a/", "x<a",
    ] {
        let at = text.find('<').unwrap();
        let error = token(text, at, false).expect_err("it is refused");
        assert_eq!((error.reason(), error.at()), (Kind::Syntax, at), "{text}");
    }
}

#[test]
fn an_attribute_knows_where_its_name_and_value_are() {
    let text = "<a b c=d e = 'f' =g h=\"i\"j>";
    let Ok(Token::Start(tag)) = token(text, 0, false) else {
        panic!("a start tag")
    };
    let read: Vec<(&str, Range<usize>, Written)> = tag
        .attributes
        .iter()
        .map(|attribute| {
            (
                attribute.name(),
                attribute.value_span(),
                attribute.written(),
            )
        })
        .collect();
    assert_eq!(
        read,
        [
            ("b", 4..4, Written::NameOnly),
            ("c", 7..8, Written::Unquoted),
            ("e", 14..15, Written::Quoted(Quote::Single)),
            ("=g", 19..19, Written::NameOnly),
            ("h", 23..24, Written::Quoted(Quote::Double)),
            ("j", 26..26, Written::NameOnly),
        ]
    );
}

#[test]
fn raw_text_ends_at_the_end_tag_of_its_element() {
    let style = "a</sty></style x>";
    assert_eq!(raw_end(style, 0, Raw::Text, "style"), 7);
    assert_eq!(raw_end("a</STYLE>", 0, Raw::Escapable, "style"), 1);
    assert_eq!(raw_end("a</style", 0, Raw::Text, "style"), 8);
    assert_eq!(raw_end("a</stylex>", 0, Raw::Text, "style"), 10);
    assert_eq!(raw_end("a</style>", 0, Raw::Plain, "plaintext"), 9);
    assert_eq!(raw_end("<!--</script>", 0, Raw::Script, "script"), 4);
    assert_eq!(
        raw_end(
            "<!--<script></script>-->x</script>",
            0,
            Raw::Script,
            "script"
        ),
        25
    );
    assert_eq!(raw_end("x<!--", 0, Raw::Script, "script"), 5);
    assert!(is_space(b'\x0c') && !is_space(b'x'));
}
