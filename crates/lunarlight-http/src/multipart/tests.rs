use super::*;

/// The line that starts a part of the tests' bodies.
const OPEN: &str = "--b\r\n";

/// The headers of a field named `a`, and the empty line after them.
const A: &str = "Content-Disposition: form-data; name=\"a\"\r\n\r\n";

fn boundary() -> Boundary {
    Boundary::new("b").unwrap()
}

fn read(body: &str) -> Result<Multipart, MultipartError> {
    Multipart::read(body.as_bytes(), &boundary(), Limits::new())
}

/// A body of one part whose headers are `headers`, each line with its
/// end, and whose content is `content`.
fn one(headers: &str, content: &str) -> String {
    format!("{OPEN}{headers}\r\n{content}\r\n--b--\r\n")
}

/// A body of one part whose `Content-Disposition` is `value`.
fn disposed(value: &str) -> String {
    one(&format!("Content-Disposition: {value}\r\n"), "v")
}

/// The kind, the byte and the part `body` is refused with within `limits`.
fn refused_within(body: &[u8], limits: Limits) -> (&'static str, usize, Option<usize>) {
    let refused = Multipart::read(body, &boundary(), limits).unwrap_err();
    (refused.kind(), refused.at(), refused.part())
}

fn refused(body: &str) -> (&'static str, usize, Option<usize>) {
    refused_within(body.as_bytes(), Limits::new())
}

#[test]
fn the_parts_of_a_form_are_read_in_order_with_what_each_says_of_itself() {
    let file = "Content-Disposition: form-data; name=\"f\"; filename=\"x.txt\"\r\n\
        Content-Type: text/plain\r\nX-Note:  \t kept\tas it is \t\r\n\r\n";
    let body = format!("{OPEN}{A}one\r\n{OPEN}{file}two\r\n--b--\r\n");
    let form = read(&body).unwrap();
    let [field, upload] = form.parts() else {
        panic!("two parts were written");
    };
    assert_eq!(
        (field.name(), field.file_name(), field.safe_name()),
        ("a", None, None)
    );
    assert_eq!((field.content(), field.text()), (&b"one"[..], Some("one")));
    assert_eq!((field.content_type(), field.at()), (None, OPEN.len()));
    assert_eq!(
        field.headers().collect::<Vec<_>>(),
        [("content-disposition", "form-data; name=\"a\"")]
    );
    assert_eq!(
        (upload.name(), upload.file_name(), upload.safe_name()),
        ("f", Some("x.txt"), Some("x.txt"))
    );
    assert_eq!(upload.content_type(), Some("text/plain"));
    assert_eq!(upload.at(), OPEN.len() * 2 + A.len() + "one\r\n".len());
    assert_eq!(
        upload.headers().collect::<Vec<_>>(),
        [
            (
                "content-disposition",
                "form-data; name=\"f\"; filename=\"x.txt\""
            ),
            ("content-type", "text/plain"),
            ("x-note", "kept\tas it is"),
        ]
    );
    assert_eq!(upload.clone().into_content(), b"two");
    assert_eq!(form.clone().into_parts(), [field.clone(), upload.clone()]);
}

#[test]
fn what_is_before_the_first_boundary_and_after_the_last_is_passed_over() {
    let part = format!("{OPEN}{A}one\r\n--b--");
    for body in [
        part.clone(),
        format!("{part}\r\n"),
        format!("{part}\r\nan epilogue, with --b in a line\r\n"),
        format!("a preamble, with --b in a line\r\n{part}"),
        format!("\r\n{part}"),
    ] {
        let form = read(&body).unwrap();
        assert_eq!(form.parts().len(), 1, "{body:?}");
        assert_eq!(form.parts()[0].content(), b"one");
    }
    // A body may hold no part at all.
    for none in ["--b--", "--b--\r\n", "before\r\n--b--\r\nafter"] {
        assert_eq!(read(none).unwrap(), Multipart::default(), "{none:?}");
    }
}

#[test]
fn a_part_may_be_empty_and_its_content_is_every_byte_up_to_the_boundary_s_line() {
    let content = |written: &str| {
        let form = read(&format!("{OPEN}{A}{written}\r\n--b--")).unwrap();
        form.parts()[0].content().to_vec()
    };
    assert_eq!(content(""), b"");
    assert_eq!(content("\r\n"), b"\r\n");
    // The boundary parts nothing where it does not start a line that ends
    // in CR LF.
    assert_eq!(content("x--b\r\ny"), b"x--b\r\ny");
    assert_eq!(content("x\n--b\r\ny"), b"x\n--b\r\ny");
    assert_eq!(content("x\r--b--"), b"x\r--b--");
    assert_eq!(content("\u{0}\u{ff}"), "\u{0}\u{ff}".as_bytes());
    // A part with headers and no content at all: the boundary's line end
    // is the empty line's.
    let headers = A.trim_end_matches("\r\n");
    let bare = read(&format!("{OPEN}{headers}\r\n\r\n--b--")).unwrap();
    assert_eq!(bare.parts()[0].content(), b"");
    // Content that is no UTF-8 is bytes, and no text.
    let mut bytes = format!("{OPEN}{A}").into_bytes();
    bytes.extend_from_slice(b"\xff\xfe\r\n--b--");
    let form = Multipart::read(&bytes, &boundary(), Limits::new()).unwrap();
    assert_eq!(form.parts()[0].content(), b"\xff\xfe");
    assert_eq!(form.parts()[0].text(), None);
}

#[test]
fn a_body_with_no_line_of_its_boundary_is_unopened() {
    assert_eq!(refused(""), ("unopened", 0, None));
    assert_eq!(refused("nothing"), ("unopened", 7, None));
    // A line feed alone ends no line, so the boundary starts none.
    assert_eq!(refused("\n--b\r\n"), ("unopened", 6, None));
    assert_eq!(refused("x--b--"), ("unopened", 6, None));
    assert_eq!(refused("--c--"), ("unopened", 5, None));
}

#[test]
fn a_line_of_the_boundary_that_neither_starts_a_part_nor_ends_the_body_is_refused() {
    for body in [
        "--b",
        "--b-",
        "--b\n",
        "--b\r",
        "--bX\r\n",
        "--b \r\n",
        "--b\t--",
        "--b--x",
        "--b--\n",
        "--b--\r",
        "--b-- \r\n",
    ] {
        assert_eq!(refused(body), ("delimiter", 0, None), "{body:?}");
    }
    let start = format!("{OPEN}{A}one\r\n");
    for end in ["--b", "--bb--", "--b\n", "--b--x"] {
        let body = format!("{start}{end}");
        assert_eq!(refused(&body), ("delimiter", start.len(), None), "{end:?}");
    }
    let preamble = "before\r\n--bX";
    assert_eq!(refused(preamble), ("delimiter", 8, None));
}

#[test]
fn a_line_of_the_boundary_after_the_one_that_ends_the_body_is_refused() {
    assert_eq!(refused("--b--\r\n--b\r\n"), ("after_close", 7, None));
    assert_eq!(refused("--b--\r\nxx\r\n--b--"), ("after_close", 11, None));
    let closed = format!("{OPEN}{A}one\r\n--b--");
    let body = format!("{closed}\r\n{OPEN}{A}two\r\n--b--");
    assert_eq!(refused(&body), ("after_close", closed.len() + 2, None));
}

#[test]
fn a_body_that_ends_within_a_part_is_unclosed() {
    let start = format!("{OPEN}{A}one");
    for end in ["", "\r\n", "\r\n--", "\n--b--", "\r\n-b--"] {
        let body = format!("{start}{end}");
        assert_eq!(refused(&body), ("unclosed", body.len(), Some(0)), "{end:?}");
    }
    let second = format!("{OPEN}{A}one\r\n{OPEN}{A}");
    assert_eq!(refused(&second), ("unclosed", second.len(), Some(1)));
    // Headers that never end are unclosed where the limits read as much.
    let headers = format!("{OPEN}Content-Disposition: form-data; name=\"a\"\r\n");
    let left = headers.len() - OPEN.len();
    let within = |most| refused_within(headers.as_bytes(), Limits::new().header_bytes(most));
    assert_eq!(within(left), ("unclosed", headers.len(), Some(0)));
    assert_eq!(within(left - 1), ("header_too_long", OPEN.len(), Some(0)));
    assert_eq!(refused(OPEN), ("unclosed", OPEN.len(), Some(0)));
}

#[test]
fn a_body_past_a_bound_is_refused_at_the_bound() {
    let body = format!("{OPEN}{A}one\r\n{OPEN}{A}three\r\n--b--");
    let within = |limits| Multipart::read(body.as_bytes(), &boundary(), limits);
    let refused = |limits| refused_within(body.as_bytes(), limits);
    let exact = Limits::new()
        .bytes(body.len())
        .parts(2)
        .header_bytes(A.len() - 4)
        .part_bytes(5)
        .name_bytes(1);
    assert_eq!(within(exact).unwrap().parts().len(), 2);
    assert_eq!(
        refused(exact.bytes(body.len() - 1)),
        ("too_long", body.len() - 1, None)
    );
    let second = OPEN.len() * 2 + A.len() + "one\r\n".len();
    assert_eq!(refused(exact.parts(1)), ("too_many", second, Some(1)));
    assert_eq!(refused(exact.parts(0)), ("too_many", OPEN.len(), Some(0)));
    assert_eq!(
        refused(exact.header_bytes(A.len() - 5)),
        ("header_too_long", OPEN.len(), Some(0))
    );
    assert_eq!(
        refused(exact.part_bytes(4)),
        ("part_too_long", second + A.len(), Some(1))
    );
    assert_eq!(
        refused(exact.part_bytes(2)),
        ("part_too_long", OPEN.len() + A.len(), Some(0))
    );
    assert_eq!(
        refused(exact.name_bytes(0)),
        ("name_too_long", OPEN.len(), Some(0))
    );
    // No part is no part too many, and an empty body is not too long.
    assert!(Multipart::read(b"--b--", &boundary(), Limits::new().parts(0).bytes(5)).is_ok());
    // A name is counted in the bytes of its UTF-8.
    let named = disposed("form-data; name=\"\u{e9}\"");
    let limits = Limits::new().name_bytes(2);
    assert!(Multipart::read(named.as_bytes(), &boundary(), limits).is_ok());
    assert_eq!(
        refused_within(named.as_bytes(), limits.name_bytes(1)),
        ("name_too_long", OPEN.len(), Some(0))
    );
}

#[test]
fn a_body_read_a_piece_at_a_time_is_read_as_one_in_memory() {
    let body = format!("{OPEN}{A}one\r\n--b--");
    let mut capped = Capped::new(body.len());
    capped.push(body.as_bytes()).unwrap();
    let form = Multipart::read_capped(capped, &boundary(), Limits::new()).unwrap();
    assert_eq!(form, read(&body).unwrap());
    let mut short = Capped::new(body.len() - 1);
    assert!(short.push(body.as_bytes()).is_err());
    let refused = Multipart::read_capped(short, &boundary(), Limits::new()).unwrap_err();
    assert_eq!(
        (refused.reason(), refused.at(), refused.part()),
        (MultipartKind::TooLong, body.len() - 1, None)
    );
}

#[test]
fn a_line_of_a_part_s_headers_that_is_no_header_is_refused_where_it_starts() {
    let disposition = "Content-Disposition: form-data; name=\"a\"\r\n";
    for line in [
        "no colon",
        ": no name",
        "Bad Name: x",
        " folded: x",
        "X-A: a\nb",
        "X-A: a\rb",
        "X-A: a\u{0}b",
        "X-A: a\u{7f}b",
        "--b",
    ] {
        let first = one(&format!("{line}\r\n{disposition}"), "v");
        assert_eq!(refused(&first), ("header", OPEN.len(), Some(0)), "{line:?}");
        let third = one(&format!("{disposition}X-B: b\r\n{line}\r\n"), "v");
        let at = OPEN.len() + disposition.len() + "X-B: b\r\n".len();
        assert_eq!(refused(&third), ("header", at, Some(0)), "{line:?}");
    }
    // A header that is no UTF-8 is none.
    let mut bytes = format!("{OPEN}X-A: ").into_bytes();
    bytes.extend_from_slice(b"\xff\r\n");
    bytes.extend_from_slice(format!("{disposition}\r\nv\r\n--b--").as_bytes());
    assert_eq!(
        refused_within(&bytes, Limits::new()),
        ("header", OPEN.len(), Some(0))
    );
    // A tab is no control character a header refuses, and a name is read
    // in any case.
    let tabbed = one("CONTENT-disposition:\tform-data;\tname=\"a\"\r\n", "v");
    assert_eq!(read(&tabbed).unwrap().parts()[0].name(), "a");
}

#[test]
fn a_part_is_named_by_one_content_disposition_of_form_data() {
    let named = |value: &str| {
        let form = read(&disposed(value)).unwrap();
        let part = &form.parts()[0];
        (part.name().to_owned(), part.file_name().map(str::to_owned))
    };
    let pair = |name: &str, file: Option<&str>| (name.to_owned(), file.map(str::to_owned));
    assert_eq!(named("form-data; name=\"a\""), pair("a", None));
    assert_eq!(named("FORM-Data;NAME=a"), pair("a", None));
    assert_eq!(
        named("form-data ; name=a ; filename=x.txt "),
        pair("a", Some("x.txt"))
    );
    assert_eq!(
        named("form-data; filename=\"\"; name=\"\""),
        pair("", Some(""))
    );
    assert_eq!(
        named("form-data; name=\"a\"; other=\"x; name=b\""),
        pair("a", None)
    );
    for value in [
        "attachment; name=\"a\"",
        "form-datax; name=\"a\"",
        "; name=\"a\"",
        "form-data",
        "form-data; filename=\"x\"",
        "form-data name=\"a\"",
        "form-data; name=\"a\";",
        "form-data; name=\"a\"; ;",
        "form-data; name",
        "form-data; name=",
        "form-data; name=\"a",
        "form-data; name=\"a\"x",
        "form-data; name=\"a\"; name=\"b\"",
        "form-data; name=\"a\"; NAME=\"a\"",
        "form-data; name=\"a\"; filename=\"x\"; filename=\"y\"",
        "form-data; name=\"a\"; filename*=UTF-8''x",
        "form-data; name=\"a\"; filename*0=\"x\"",
        "form-data; name*=UTF-8''a",
    ] {
        let body = disposed(value);
        assert_eq!(
            refused(&body),
            ("disposition", OPEN.len(), Some(0)),
            "{value:?}"
        );
    }
    let none = one("Content-Type: text/plain\r\n", "v");
    assert_eq!(refused(&none), ("disposition", OPEN.len(), Some(0)));
    let bare = format!("{OPEN}\r\nv\r\n--b--");
    assert_eq!(refused(&bare), ("disposition", OPEN.len(), Some(0)));
    let line = A.trim_end_matches("\r\n");
    let twice = one(&format!("{line}\r\n{line}\r\n"), "v");
    assert_eq!(refused(&twice), ("disposition", OPEN.len(), Some(0)));
}

#[test]
fn a_quoted_name_is_read_as_a_browser_writes_one() {
    let body = disposed(
        "form-data; name=\"a%22b%0D%0Ac\"; filename=\"C:\\dir\\50%.txt %2F %0a %0d %2 %22\"",
    );
    let form = read(&body).unwrap();
    let part = &form.parts()[0];
    assert_eq!(part.name(), "a\"b\r\nc");
    assert_eq!(part.file_name(), Some("C:\\dir\\50%.txt %2F %0a %0d %2 \""));
    // An unquoted name is a token, as it is written.
    let token = read(&disposed("form-data; name=a%22b")).unwrap();
    assert_eq!(token.parts()[0].name(), "a%22b");
}

#[test]
fn a_part_s_content_type_is_its_one_content_type_as_written() {
    let typed = |headers: &str| {
        let form = read(&one(&format!("{}{headers}", &A[..A.len() - 2]), "v")).unwrap();
        form.parts()[0].content_type().map(str::to_owned)
    };
    assert_eq!(typed(""), None);
    assert_eq!(
        typed("content-TYPE: Text/Plain; charset=x\r\n").as_deref(),
        Some("Text/Plain; charset=x")
    );
    assert_eq!(typed("Content-Type: a/b\r\nContent-Type: c/d\r\n"), None);
    assert_eq!(
        typed("X-A: b\r\nContent-Type: a/b\r\n").as_deref(),
        Some("a/b")
    );
}

#[test]
fn a_name_is_safe_where_it_can_be_one_segment_of_a_path() {
    for safe in [
        "a.txt",
        ".profile",
        "a.",
        "a..b",
        "r\u{e9}sum\u{e9} (1).pdf",
        " ",
        "a:b",
        "%2F",
    ] {
        assert_eq!(safe_name(safe), Some(safe));
    }
    for refused in [
        "", ".", "..", "...", "a/b", "/", "a\\b", "..\\x", "../x", "a\u{0}b", "a\nb", "a\tb",
        "a\u{7f}", "a\u{85}",
    ] {
        assert_eq!(safe_name(refused), None, "{refused:?}");
    }
    let named = |file: &str| {
        let body = disposed(&format!("form-data; name=\"a\"; filename=\"{file}\""));
        let form = read(&body).unwrap();
        let part = &form.parts()[0];
        (
            part.file_name().map(str::to_owned),
            part.safe_name().map(str::to_owned),
        )
    };
    assert_eq!(
        named("../../etc/passwd"),
        (Some("../../etc/passwd".to_owned()), None)
    );
    assert_eq!(named("a%0Ab"), (Some("a\nb".to_owned()), None));
    assert_eq!(
        named("ok.png"),
        (Some("ok.png".to_owned()), Some("ok.png".to_owned()))
    );
}

#[test]
fn a_name_given_twice_is_kept_twice_and_no_one_part_is_read_of_it() {
    let b = A.replace("\"a\"", "\"b\"");
    let body = format!("{OPEN}{A}1\r\n{OPEN}{b}2\r\n{OPEN}{A}3\r\n--b--");
    let form = read(&body).unwrap();
    let all: Vec<&[u8]> = form.all("a").map(Part::content).collect();
    assert_eq!(all, [b"1", b"3"]);
    assert_eq!(form.all("A").count(), 0);
    let refused = form.get("a").unwrap_err();
    let third = (OPEN.len() + A.len() + 3) * 2 + OPEN.len();
    assert_eq!(
        (
            refused.reason(),
            refused.kind(),
            refused.at(),
            refused.part()
        ),
        (MultipartKind::Repeated, "repeated", third, Some(2))
    );
    assert_eq!(form.repeated(), Some("a"));
    assert_eq!(form.get("b").unwrap().unwrap().content(), b"2");
    assert_eq!(form.get("c"), Ok(None));
    let once = read(&format!("{OPEN}{A}1\r\n{OPEN}{b}2\r\n--b--")).unwrap();
    assert_eq!(once.repeated(), None);
    assert_eq!(Multipart::default().repeated(), None);
}

#[test]
fn a_boundary_is_checked_as_rfc_2046_writes_one() {
    let longest = "x".repeat(MOST_BOUNDARY_BYTES);
    for boundary in [
        "b",
        "a b",
        "'()+_,-./:=?",
        "----WebKitFormBoundary7MA4YWxk",
        longest.as_str(),
    ] {
        assert_eq!(Boundary::new(boundary).unwrap().as_str(), boundary);
    }
    let longer = format!("{longest}x");
    for refused in [
        "",
        "a ",
        " ",
        "a\"b",
        "a*b",
        "a\u{e9}",
        "a\r\nb",
        longer.as_str(),
    ] {
        assert_eq!(Boundary::new(refused), None, "{refused:?}");
    }
    assert_eq!(MOST_BOUNDARY_BYTES, 70);
}

#[test]
fn a_boundary_is_the_one_a_form_s_content_type_names() {
    let of = |said: &str| Boundary::of(said).map(|boundary| boundary.as_str().to_owned());
    assert_eq!(of("multipart/form-data; boundary=b").as_deref(), Some("b"));
    assert_eq!(
        of("Multipart/Form-Data; charset=utf-8; BOUNDARY=\"a b\"").as_deref(),
        Some("a b")
    );
    for refused in [
        "multipart/form-data",
        "multipart/form-data; charset=utf-8",
        "multipart/mixed; boundary=b",
        "application/x-www-form-urlencoded; boundary=b",
        "multipart/form-data; boundary=b; boundary=b",
        "multipart/form-data; boundary=\"a*b\"",
        "multipart/form-data; boundary=",
        "not a type",
        "",
    ] {
        assert_eq!(of(refused), None, "{refused:?}");
    }
    assert_eq!(MEDIA, "multipart/form-data");
}

#[test]
fn the_limits_are_the_reader_s_own_unless_set() {
    let limits = Limits::new();
    let read = |limits: Limits| {
        [
            limits.most_bytes(),
            limits.most_parts(),
            limits.most_header_bytes(),
            limits.most_part_bytes(),
            limits.most_name_bytes(),
        ]
    };
    assert_eq!(read(limits), [32 << 20, 1000, 8192, 32 << 20, 256]);
    assert_eq!(
        read(limits),
        [
            MOST_BYTES,
            MOST_PARTS,
            MOST_HEADER_BYTES,
            MOST_PART_BYTES,
            MOST_NAME_BYTES
        ]
    );
    assert_eq!(Limits::default(), limits);
    let set = limits
        .bytes(2)
        .parts(3)
        .header_bytes(4)
        .part_bytes(5)
        .name_bytes(6);
    assert_eq!(read(set), [2, 3, 4, 5, 6]);
}

#[test]
fn a_form_shows_its_names_and_lengths_and_no_content() {
    let file = "Content-Disposition: form-data; name=\"f\"; filename=\"x.txt\"\r\n\r\n";
    let form = read(&format!("{OPEN}{A}hunter2\r\n{OPEN}{file}secret\r\n--b--")).unwrap();
    let shown = format!("{form:?}");
    assert_eq!(
        shown,
        "Multipart { parts: [Part { name: \"a\", file: false, bytes: 7, .. }, \
         Part { name: \"f\", file: true, bytes: 6, .. }] }"
    );
}

#[test]
fn an_error_says_its_kind_and_its_place_and_nothing_of_the_body() {
    let kinds = [
        (
            MultipartKind::TooLong,
            "too_long",
            true,
            "the body is longer than is read",
        ),
        (
            MultipartKind::Unopened,
            "unopened",
            false,
            "no line of the body is its boundary",
        ),
        (
            MultipartKind::Delimiter,
            "delimiter",
            false,
            "a line of the boundary neither starts a part nor ends the body",
        ),
        (
            MultipartKind::AfterClose,
            "after_close",
            false,
            "a line of the boundary follows the one that ends the body",
        ),
        (
            MultipartKind::TooMany,
            "too_many",
            false,
            "the body holds more parts than are read",
        ),
        (
            MultipartKind::HeaderTooLong,
            "header_too_long",
            false,
            "a part's headers are longer than are read",
        ),
        (
            MultipartKind::Header,
            "header",
            false,
            "a line of a part's headers is no header",
        ),
        (
            MultipartKind::Disposition,
            "disposition",
            false,
            "a part has no one Content-Disposition of form-data that names it once",
        ),
        (
            MultipartKind::NameTooLong,
            "name_too_long",
            false,
            "a part's name is longer than is read",
        ),
        (
            MultipartKind::PartTooLong,
            "part_too_long",
            true,
            "a part's content is longer than is read",
        ),
        (
            MultipartKind::Unclosed,
            "unclosed",
            false,
            "the body ends before the boundary that ends its last part",
        ),
        (
            MultipartKind::Repeated,
            "repeated",
            false,
            "more than one part has the name asked for, so which is meant cannot be told",
        ),
    ];
    for (kind, name, too_long, said) in kinds {
        assert_eq!((kind.name(), kind.is_too_long()), (name, too_long));
        assert_eq!(kind.to_string(), said);
    }
    let whole = Multipart::read(b"nothing", &boundary(), Limits::new()).unwrap_err();
    assert_eq!(
        whole.to_string(),
        "no line of the body is its boundary, at byte 7 of the body"
    );
    let within = read(&format!("{OPEN}{A}one")).unwrap_err();
    assert_eq!(
        within.to_string(),
        "the body ends before the boundary that ends its last part, at byte 52 of the body, \
         in part 0"
    );
}
