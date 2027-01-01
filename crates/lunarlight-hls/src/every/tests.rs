use super::*;
use crate::read;

fn every<'t>(text: &'t str, options: &Options) -> Every<'t> {
    read_every(text.as_bytes(), options).unwrap()
}

/// Each address of `text`: its line, its role, its tag and attribute, and
/// what it names.
fn found(text: &str) -> Vec<(usize, &'static str, String, String)> {
    every(text, &Options::new())
        .addresses()
        .iter()
        .map(|address| {
            let named = [address.tag(), address.attribute()].map(Option::unwrap_or_default);
            (
                address.line(),
                address.role().name(),
                named.join(" "),
                address.reference().to_owned(),
            )
        })
        .collect()
}

fn line(
    number: usize,
    role: &'static str,
    reference: &str,
) -> (usize, &'static str, String, String) {
    (number, role, " ".to_owned(), reference.to_owned())
}

fn attribute(number: usize, named: &str, reference: &str) -> (usize, &'static str, String, String) {
    (number, "attribute", named.to_owned(), reference.to_owned())
}

#[test]
fn each_line_that_is_no_tag_and_no_comment_is_an_address() {
    assert_eq!(found(""), []);
    assert_eq!(found("\n \t\n\u{feff}\n"), []);
    assert_eq!(
        found("\u{feff}a.ts\n\t b c.ts \t\r\n# d.ts\n\u{feff} #e.ts\nf.ts\rg.ts"),
        [
            line(1, "segment", "a.ts"),
            line(2, "segment", "b c.ts"),
            line(5, "segment", "f.ts"),
            line(6, "segment", "g.ts"),
        ]
    );
}

#[test]
fn the_first_address_after_a_variant_s_tag_is_its_own() {
    let text = "#ext-x-stream-inf:\n# a comment\n#EXT-X-OTHER\nv.m3u8\nw.m3u8\n\
                #EXT-X-STREAM-INF\n#EXT-X-STREAM-INF:\nx.m3u8\ny.m3u8\n#EXT-X-STREAM-INFO:\nz.m3u8\n";
    assert_eq!(
        found(text),
        [
            line(4, "variant", "v.m3u8"),
            line(5, "segment", "w.m3u8"),
            line(8, "variant", "x.m3u8"),
            line(9, "segment", "y.m3u8"),
            line(11, "segment", "z.m3u8"),
        ]
    );
}

#[test]
fn a_uri_of_any_tag_is_an_address() {
    for (tag, named, reference) in [
        (r#"#EXT-X-KEY:METHOD=AES-128,URI="k""#, "EXT-X-KEY URI", "k"),
        (r#"  #ext-x-new:uri="k""#, "EXT-X-NEW URI", "k"),
        (r#"#EXT-X-NEW URI="k""#, "EXT-X-NEW URI", "k"),
        ("#EXTINF\tURI=\"k\"", "EXTINF URI", "k"),
        (r#"#EXTINF:6.0 uri = "k",title"#, "EXTINF URI", "k"),
        (
            r#"#EXT-X-STEER:SERVER-URI="k""#,
            "EXT-X-STEER SERVER-URI",
            "k",
        ),
        (r#"#EXT-X-A:X-Asset-List="k""#, "EXT-X-A X-ASSET-LIST", "k"),
        // A value that holds what would be another is one value.
        (r#"#EXT-X-A:NAME="x,URI=",URI="k""#, "EXT-X-A URI", "k"),
        // A stray quote hides nothing after it.
        (r#"#EXT-X-A:NAME=it"s,URI="k""#, "EXT-X-A URI", "k"),
        (r#"#EXT-X-A:"a=",="b",URI="k""#, "EXT-X-A URI", "k"),
        (r#"#EXT-X-A:NAME="x"URI="k""#, "EXT-X-A URI", "k"),
    ] {
        assert_eq!(found(tag), [attribute(1, named, reference)], "{tag}");
    }
    assert_eq!(
        found("#EXT-X-A:URI=\"k\",URI=\"l\"\n"),
        [
            attribute(1, "EXT-X-A URI", "k"),
            attribute(1, "EXT-X-A URI", "l"),
        ]
    );
    for none in [
        "#EXT-X-A:URI=",
        "#EXT-X-A:URI= ,B=k",
        r#"#EXT-X-A:URI=""#,
        r#"#EXT-X-A:URI="""#,
        r#"#EXT-X-A:"URI=k""#,
        "#EXT-X-A:X=URI=k",
        "#EXT-X-A:X=https://a.example/?uri=k",
        r#"#EXT-X-A:X="uri=k""#,
        "#EXTINF:6,a title",
        r#"#EXT-X-A:URI"k""#,
        r#"#EXT-X-A:URL="k""#,
        r#"#EXT-X-A:CURI="k""#,
        r#"#EXT-X-A:URI-X="k""#,
        r#"#EXT-X-A:X-ASSET-LISTS="k""#,
        r#"#EX-X-A:URI="k""#,
        r#"# URI="k""#,
        r#"#URI="k""#,
        "#EX\u{e9}:URI=\"k\"",
    ] {
        assert_eq!(found(none), [], "{none}");
    }
}

#[test]
fn a_value_with_no_quotes_runs_to_the_next_comma() {
    for (tag, reference, written) in [
        ("#EXT-X-A:URI=k", "k", r#"#EXT-X-A:URI="/1""#),
        (
            "#EXT-X-A:uri = k l ,B=1",
            "k l",
            r#"#EXT-X-A:uri = "/1" ,B=1"#,
        ),
        ("#EXT-X-A URI=k", "k", r#"#EXT-X-A URI="/1""#),
        ("#EXT-X-A:B=1,URI=k", "k", r#"#EXT-X-A:B=1,URI="/1""#),
        ("#EXT-X-A:B=1 URI=k", "k", r#"#EXT-X-A:B=1 URI="/1""#),
        (r#"#EXT-X-A:B="1"URI=k"#, "k", r#"#EXT-X-A:B="1"URI="/1""#),
        // A quote in it, or one that nothing closes, is a part of it.
        (
            r#"#EXT-X-A:URI=k"l,B="1""#,
            r#"k"l"#,
            r#"#EXT-X-A:URI="/1",B="1""#,
        ),
        (r#"#EXT-X-A:URI="k"#, "k", r#"#EXT-X-A:URI="/1""#),
        (r#"#EXT-X-A:URI="k,B=1"#, "k", r#"#EXT-X-A:URI="/1",B=1"#),
        (
            r#"#EXT-X-A:URI="k,B="1""#,
            "k",
            r#"#EXT-X-A:URI="/1",B="1""#,
        ),
        (r#"#EXT-X-A:B="1,URI="k""#, "k", r#"#EXT-X-A:B="1,URI="/1""#),
        // An address is not parted at the names in its query.
        ("#EXT-X-A:URI=k?uri=l", "k?uri=l", r#"#EXT-X-A:URI="/1""#),
    ] {
        let every = every(tag, &Options::new());
        let references: Vec<_> = every.addresses().iter().map(Address::reference).collect();
        assert_eq!(references, [reference], "{tag}");
        let replaced = every.rewrite(|address| Some(format!("/{}", address.line())));
        assert_eq!(replaced.as_deref(), Ok(written), "{tag}");
        assert_eq!(every.rewrite(|_| None).as_deref(), Ok(tag), "{tag}");
        // What is written in its place is found there again.
        let again = self::every(written, &Options::new());
        assert_eq!(again.addresses().len(), 1, "{written}");
        assert_eq!(again.addresses()[0].reference(), "/1", "{written}");
    }
    let refused = every("#EXT-X-A:URI=k", &Options::new())
        .rewrite(|_| Some("a\"b".to_owned()))
        .unwrap_err();
    assert_eq!((refused.kind(), refused.at()), ("bad_replacement", 13));
}

#[test]
fn the_quotes_a_new_address_is_given_count_in_the_bytes() {
    let text = "#EXT:URI=k";
    let limits = |bytes| Options::new().limits(Limits::default().bytes(bytes));
    let to = |_: &Address| Some("l".to_owned());
    assert_eq!(
        every(text, &limits(12)).rewrite(to).as_deref(),
        Ok(r#"#EXT:URI="l""#)
    );
    let refused = every(text, &limits(11)).rewrite(to).unwrap_err();
    assert_eq!((refused.kind(), refused.at()), ("too_large", 9));
}

#[test]
fn the_whole_value_of_a_tag_may_be_an_address() {
    for (tag, named, reference) in [
        ("#EXT-X-PREFETCH:k.ts", "EXT-X-PREFETCH ", "k.ts"),
        (
            "#ext-x-new-prefetch : k.ts?uri=l ",
            "EXT-X-NEW-PREFETCH ",
            "k.ts?uri=l",
        ),
        ("#EXT-X-PREFETCH k.ts", "EXT-X-PREFETCH ", "k.ts"),
        ("#EXT-X-PREFETCH:URI=k", "EXT-X-PREFETCH URI", "k"),
        (
            "#EXT-X-A:https://a.example/,URI=k",
            "EXT-X-A ",
            "https://a.example/,URI=k",
        ),
        ("#EXT-X-A:x+1-.://k", "EXT-X-A ", "x+1-.://k"),
    ] {
        assert_eq!(found(tag), [attribute(1, named, reference)], "{tag}");
    }
    for none in [
        "#EXT-X-PREFETCH",
        "#EXT-X-PREFETCH: ",
        "#EXT-X-PREFETCHED:k.ts",
        "#EXT-X-A:k.ts",
        "#EXT-X-A:://k",
        "#EXT-X-A:1x://k",
        "#EXT-X-A:x_y://k",
        "#EXTINF:6,https://a.example/",
    ] {
        assert_eq!(found(none), [], "{none}");
    }
    let every = every("#EXT-X-PREFETCH: k.ts ", &Options::new());
    let to = |new: &'static str| every.rewrite(move |_| Some(new.to_owned()));
    assert_eq!(to("a\"b").as_deref(), Ok("#EXT-X-PREFETCH: a\"b "));
    assert_eq!(to(" a").unwrap_err().kind(), "bad_replacement");
}

#[test]
fn a_variable_is_defined_by_values_with_no_quotes_too() {
    let text = "#EXT-X-DEFINE:NAME=a,VALUE=https://a.example\n{$a}/b\n";
    assert_eq!(found(text), [line(2, "segment", "https://a.example/b")]);
}

#[test]
fn a_variable_is_replaced_where_it_is_defined_and_kept_where_it_is_not() {
    let imported = Variables::new().with("i", "imp").unwrap();
    let options = Options::new()
        .address("https://a.example/p/main.m3u8?q=que&bad=%ff")
        .imported(imported);
    let text = "{$a}/early\n\
                #EXT-X-DEFINE:NAME=\"a\",VALUE=\"one\"\n\
                #ext-x-define:name=\"a\",value=\"two\"\n\
                #EXT-X-DEFINE:NAME=\"b\",VALUE=\"{$a}+\"\n\
                #EXT-X-DEFINE:NAME=\"empty\",VALUE=\"\"\n\
                #EXT-X-DEFINE:NAME=\"no value\"\n\
                #EXT-X-DEFINE:IMPORT=\"i\"\n#EXT-X-DEFINE:IMPORT=\"j\"\n\
                #EXT-X-DEFINE:QUERYPARAM=\"q\"\n#EXT-X-DEFINE:QUERYPARAM=\"bad\"\n\
                {$a}/{$b}/{$i}/{$q}\n{$a}/{$j}\n{$bad}\n{$empty}\n{$empty}x\n\
                #EXT-X-KEY:URI=\"{$a}\"\n";
    let every = every(text, &options);
    let references: Vec<_> = every.addresses().iter().map(Address::reference).collect();
    assert_eq!(
        references,
        [
            "{$a}/early",
            "one/one+/imp/que",
            "{$a}/{$j}",
            "{$bad}",
            "{$empty}",
            "x",
            "one"
        ]
    );
    assert_eq!(
        every.addresses()[1].resolved(),
        Some("https://a.example/p/one/one+/imp/que")
    );
    // With nothing to import from and no address, neither defines one.
    let alone = "#EXT-X-DEFINE:IMPORT=\"i\"\n#EXT-X-DEFINE:QUERYPARAM=\"q\"\n{$i}{$q}\n";
    assert_eq!(found(alone), [line(3, "segment", "{$i}{$q}")]);
}

#[test]
fn every_address_of_a_playlist_is_found_as_its_reader_finds_it() {
    let text = "#EXTM3U\n#EXT-X-KEY:METHOD=AES-128,URI=\"key\"\n\
                #EXT-X-DATERANGE:ID=\"a\",CLASS=\"com.apple.hls.interstitial\",X-ASSET-URI=\"ad.m3u8\"\n\
                #EXT-X-DATERANGE:ID=\"b\",CLASS=\"com.apple.hls.interstitial\",X-ASSET-LIST=\"ads.json\"\n\
                #EXT-X-DATERANGE:ID=\"c\",CLASS=\"com.apple.hls.preload\",X-URI=\"next.m3u8\"\n\
                #EXTINF:6,\n  seg.ts \n";
    let options = Options::new().address("https://a.example/main.m3u8");
    let playlist = read(text.as_bytes(), &options).unwrap();
    assert_eq!(playlist.addresses().len(), 5);
    assert_eq!(every(text, &options).addresses(), playlist.addresses());
}

#[test]
fn an_address_is_written_again_and_every_other_byte_is_kept() {
    let text = "\u{feff}#EXT-X-NEW:uri=\"a\" ,x\t\r\n\u{1}b\n#\u{e9}\rc ";
    let every = every(text, &Options::new());
    assert_eq!(every.text(), text);
    assert_eq!(
        every.rewrite(|address| Some(format!("/{}", address.line()))),
        Ok("\u{feff}#EXT-X-NEW:uri=\"/1\" ,x\t\r\n/2\n#\u{e9}\r/4 ".to_owned())
    );
    assert_eq!(every.rewrite(|_| None), Ok(text.to_owned()));
    let refused = every.rewrite(|_| Some("#x\"".to_owned())).unwrap_err();
    assert_eq!((refused.kind(), refused.line()), ("bad_replacement", 1));
    assert_eq!(format!("{every:?}"), "Every { addresses: 3, .. }");
}

#[test]
fn what_bounds_the_work_is_refused() {
    let limits = |lines, expanded| {
        Options::new().limits(Limits::default().bytes(200).lines(lines).expanded(expanded))
    };
    let refused = |text: &str, options: &Options| {
        let refused = read_every(text.as_bytes(), options).unwrap_err();
        (refused.kind(), refused.at())
    };
    let long = "a".repeat(201);
    assert_eq!(refused(&long, &limits(1, 0)), ("too_large", 200));
    assert_eq!(refused("a\nb\n", &limits(1, 0)), ("too_many_lines", 2));
    assert_eq!(every("a\nb\n", &limits(2, 0)).addresses().len(), 2);
    // Each address of a tag past its first counts as a line.
    let two = "#EXT:URI=\"a\",URI=\"b\"\n";
    assert_eq!(refused(two, &limits(1, 0)), ("too_many_lines", 18));
    assert_eq!(every(two, &limits(2, 0)).addresses().len(), 2);
    let after = format!("{two}c\n");
    assert_eq!(refused(&after, &limits(2, 0)), ("too_many_lines", 21));
    assert_eq!(every(&after, &limits(3, 0)).addresses().len(), 3);
    let defined = "#EXT-X-DEFINE:NAME=\"a\",VALUE=\"xy\"\n{$a}\n";
    assert_eq!(refused(defined, &limits(9, 1)), ("too_expanded", 34));
    assert_eq!(every(defined, &limits(9, 2)).addresses().len(), 1);
    let again = "#EXT-X-DEFINE:NAME=\"a\",VALUE=\"xy\"\n#EXT-X-DEFINE:NAME=\"b\",VALUE=\"{$a}\"\n";
    assert_eq!(refused(again, &limits(9, 1)), ("too_expanded", 64));
    let bytes = read_every(b"a\xff", &Options::new()).unwrap_err();
    assert_eq!((bytes.kind(), bytes.at()), ("encoding", 1));
    let relative = Options::new().address("/main.m3u8");
    assert_eq!(refused("a", &relative), ("relative_base", 0));
}

#[test]
fn a_line_of_many_quotes_is_read_in_one_pass() {
    let text = format!("#EXT:{}URI=\"k\"", "a \" = ".repeat(200_000));
    assert_eq!(found(&text), [attribute(1, "EXT URI", "k")]);
    for part in ["a=", "a=\"", "= ", "a=\"b=\"c", "=", "a =  "] {
        let text = format!("#EXT:{}", part.repeat(200_000));
        assert_eq!(found(&text), [], "{part}");
    }
}
