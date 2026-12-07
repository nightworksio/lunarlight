use super::*;

/// `body` decoded from quoted-printable (RFC 2045 §6.7), written apart from
/// the encoder it judges, every rule a writer keeps checked.
fn decoded(body: &str) -> String {
    let Some(body) = body.strip_suffix("\r\n") else {
        assert!(body.is_empty(), "a body ends its last line");
        return String::new();
    };
    let mut bytes = Vec::new();
    for line in body.split("\r\n") {
        assert!(line.len() <= MOST_QUOTED_LINE, "{line}");
        let (line, soft) = match line.strip_suffix('=') {
            Some(line) => (line, true),
            None => (line, false),
        };
        if !soft {
            assert!(!line.ends_with([' ', '\t']), "no whitespace ends a line");
        }
        let mut rest = line.as_bytes();
        while let Some((&byte, after)) = rest.split_first() {
            if byte == b'=' {
                let hex = std::str::from_utf8(&after[..2]).unwrap();
                assert!(
                    hex.bytes()
                        .all(|digit| matches!(digit, b'0'..=b'9' | b'A'..=b'F'))
                );
                bytes.push(u8::from_str_radix(hex, 16).unwrap());
                rest = &after[2..];
            } else {
                assert!((b' '..=b'~').contains(&byte) || byte == b'\t');
                bytes.push(byte);
                rest = after;
            }
        }
        if !soft {
            bytes.extend_from_slice(b"\r\n");
        }
    }
    String::from_utf8(bytes).unwrap()
}

/// `text` as its lines read back: each ended by CRLF, LF or CR written as
/// CRLF, the last ended where the text does not end one.
fn as_lines(text: &str) -> String {
    if text.is_empty() {
        return String::new();
    }
    let mut text = text.replace("\r\n", "\n").replace('\r', "\n");
    if !text.ends_with('\n') {
        text.push('\n');
    }
    text.replace('\n', "\r\n")
}

#[test]
fn a_body_is_quoted_printable_within_76_characters_a_line_and_reads_back_line_for_line() {
    let exact = "e".repeat(MOST_QUOTED_LINE);
    let over = "o".repeat(MOST_QUOTED_LINE + 1);
    let equals = "=".repeat(40);
    let edge = format!("{}é", "a".repeat(MOST_QUOTED_LINE - 3));
    for (text, encoded) in [
        (exact.as_str(), exact.clone()),
        (
            over.as_str(),
            format!("{}=\r\noo", "o".repeat(MOST_QUOTED_LINE - 1)),
        ),
        (
            "trailing space \nand tab\t",
            "trailing space=20\r\nand tab=09".to_owned(),
        ),
        ("a = b", "a =3D b".to_owned()),
        ("crlf\r\ncr\rlf\n", "crlf\r\ncr\r\nlf".to_owned()),
        ("\n\n", "\r\n".to_owned()),
        (
            edge.as_str(),
            format!("{}=\r\n=C3=A9", "a".repeat(MOST_QUOTED_LINE - 3)),
        ),
        (
            equals.as_str(),
            format!("{}=\r\n{}", "=3D".repeat(25), "=3D".repeat(15)),
        ),
        (
            "--=_alternative\r\n--=_alternative--",
            "--=3D_alternative\r\n--=3D_alternative--".to_owned(),
        ),
    ] {
        let body = quoted_printable(text);
        assert_eq!(body, format!("{encoded}\r\n"), "{text:?}");
        assert_eq!(decoded(&body), as_lines(text), "{text:?}");
        assert!(!body.contains("=_"), "{text:?}");
    }
    assert_eq!(quoted_printable(""), "\r\n");
}

#[test]
fn every_byte_reads_back_as_itself() {
    let every: String = (0..=0x2ff_u32)
        .filter_map(char::from_u32)
        .filter(|character| !matches!(character, '\r' | '\n'))
        .collect();
    let body = quoted_printable(&every);
    assert_eq!(decoded(&body), as_lines(&every));
}
