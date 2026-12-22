use super::*;

fn attachment(filename: &str, media_type: &str, content: &[u8]) -> Attachment {
    Attachment::new(filename, media_type, content.to_vec()).unwrap()
}

/// The part's header lines, unfolded into one value for each field.
fn fields(part: &str) -> Vec<String> {
    let (head, _) = part.split_once("\r\n\r\n").unwrap();
    let mut fields: Vec<String> = Vec::new();
    for line in head.split("\r\n") {
        assert!(line.len() <= MOST_HEADER_LINE, "{line}");
        match line.strip_prefix(' ') {
            Some(folded) => {
                let last = fields.last_mut().unwrap();
                last.push(' ');
                last.push_str(folded);
            }
            None => fields.push(line.to_owned()),
        }
    }
    fields
}

/// The name RFC 2231's parameters of `disposition` write, put together
/// and decoded.
fn extended_name(disposition: &str) -> String {
    let mut bytes = Vec::new();
    for (at, parameter) in disposition.split("; ").skip(1).enumerate() {
        let value = if at == 0 {
            parameter
                .strip_prefix("filename*=UTF-8''")
                .or_else(|| parameter.strip_prefix("filename*0*=UTF-8''"))
                .unwrap()
        } else {
            parameter.strip_prefix(&format!("filename*{at}*=")).unwrap()
        };
        let mut rest = value.as_bytes();
        while let Some((&byte, after)) = rest.split_first() {
            if byte == b'%' {
                let hex = std::str::from_utf8(&after[..2]).unwrap();
                bytes.push(u8::from_str_radix(hex, 16).unwrap());
                rest = &after[2..];
            } else {
                assert!(ATTRIBUTE_CHARACTERS.keeps(byte));
                bytes.push(byte);
                rest = after;
            }
        }
    }
    String::from_utf8(bytes).unwrap()
}

#[test]
fn a_plain_name_is_written_quoted_and_the_bytes_in_base64() {
    let part = attachment("report.pdf", "Application/PDF", b"%PDF-1.4").part();
    assert_eq!(
        part,
        "Content-Type: application/pdf; name=\"report.pdf\"\r\n\
         Content-Disposition: attachment; filename=\"report.pdf\"\r\n\
         Content-Transfer-Encoding: base64\r\n\
         \r\n\
         JVBERi0xLjQ=\r\n"
    );
}

#[test]
fn a_name_beyond_ascii_is_written_as_rfc_2047_and_rfc_2231_write_it() {
    let part = attachment("Überblick.pdf", "application/pdf", b"").part();
    assert_eq!(
        part,
        "Content-Type: application/pdf; name=\"=?UTF-8?Q?=C3=9Cberblick=2Epdf?=\"\r\n\
         Content-Disposition: attachment; filename*=UTF-8''%C3%9Cberblick.pdf\r\n\
         Content-Transfer-Encoding: base64\r\n\
         \r\n"
    );
}

#[test]
fn a_plain_name_that_looks_like_an_encoded_word_is_encoded() {
    let fields = fields(&attachment("=?a?=.txt", "text/plain", b"").part());
    assert_eq!(
        fields[0],
        "Content-Type: text/plain; name=\"=?UTF-8?Q?=3D=3Fa=3F=3D=2Etxt?=\""
    );
    assert_eq!(
        fields[1],
        "Content-Disposition: attachment; filename*=UTF-8''%3D%3Fa%3F%3D.txt"
    );
}

#[test]
fn a_long_name_is_continued_over_lines_and_reads_back_whole() {
    for filename in [
        "a".repeat(80),
        "ü".repeat(100),
        format!(
            "{} {}.tar.gz",
            "quarterly report".repeat(5),
            "日本語🚀".repeat(10)
        ),
        "x".repeat(MOST_FILENAME),
        "🚀".repeat(MOST_FILENAME / 4),
    ] {
        let part = attachment(&filename, "application/octet-stream", b"x").part();
        let fields = fields(&part);
        assert_eq!(fields.len(), 3);
        assert!(fields[1].starts_with("Content-Disposition: attachment; filename*0*=UTF-8''"));
        assert_eq!(extended_name(&fields[1]), filename);
        let name = fields[0]
            .strip_prefix("Content-Type: application/octet-stream; name=\"")
            .and_then(|name| name.strip_suffix('"'))
            .unwrap();
        for line in part.split("\r\n") {
            if line.contains("=?") {
                assert!(line.len() <= 76, "{line}");
            }
        }
        assert!(name.split(' ').all(|word| word.len() <= 75));
        assert_eq!(fields[2], "Content-Transfer-Encoding: base64");
    }
}

#[test]
fn a_name_that_fits_one_parameter_is_not_numbered() {
    let one = fields(&attachment(&"é".repeat(10), "text/plain", b"").part());
    assert!(one[1].starts_with("Content-Disposition: attachment; filename*=UTF-8''"));
    assert_eq!(extended_name(&one[1]), "é".repeat(10));
    let continued = fields(&attachment(&"é".repeat(11), "text/plain", b"").part());
    assert!(continued[1].starts_with("Content-Disposition: attachment; filename*0*=UTF-8''"));
}

#[test]
fn bytes_are_folded_at_76_characters() {
    let content: Vec<u8> = (0..=255).collect();
    let part = attachment("bytes.bin", "application/octet-stream", &content).part();
    let (_, body) = part.split_once("\r\n\r\n").unwrap();
    let lines: Vec<&str> = body.strip_suffix("\r\n").unwrap().split("\r\n").collect();
    assert_eq!(lines.len(), 5);
    assert!(lines[..4].iter().all(|line| line.len() == MOST_BASE64_LINE));
    assert_eq!(
        lunarlight_encoding::decode_base64(&lines.concat()).unwrap(),
        content
    );
}

#[test]
fn its_length_is_known_before_it_is_written() {
    for length in [0, 1, 2, 3, 56, 57, 58, 113, 114, 115, 1_000] {
        let attachment = attachment("a.bin", "application/octet-stream", &vec![7; length]);
        assert_eq!(attachment.length(), attachment.part().len(), "{length}");
        let inline = attachment.inline("a@example.org").unwrap();
        assert_eq!(inline.length(), inline.part().len(), "{length}");
    }
    assert_eq!(base64_length(usize::MAX), usize::MAX);
}

#[test]
fn a_name_that_could_break_the_structure_is_refused() {
    for filename in [
        "",
        ".",
        "..",
        "a\r\nb.txt",
        "a\nb.txt",
        "a\0b",
        "a\u{85}b",
        "a\u{2028}b",
        "a\u{2029}b",
        "a\"b",
        "a\\b",
        "dir/b.txt",
        "gpj\u{202e}.exe",
        "a\u{200b}b",
        &"x".repeat(MOST_FILENAME + 1),
    ] {
        assert_eq!(
            Attachment::new(filename, "text/plain", Vec::new())
                .unwrap_err()
                .reason(),
            Kind::BadFilename,
            "{filename:?}"
        );
    }
    assert!(Attachment::new("...", "text/plain", Vec::new()).is_ok());
    assert!(Attachment::new(&"x".repeat(MOST_FILENAME), "text/plain", Vec::new()).is_ok());
}

#[test]
fn a_media_type_that_could_break_the_structure_is_refused() {
    let longest = "x".repeat(127);
    for media_type in [
        "",
        "text",
        "text/",
        "/plain",
        "text/plain; charset=utf-8",
        "text/plain\r\nBcc: victim@example.org",
        "text/pl\"ain",
        "text/plain/x",
        "text /plain",
        "-text/plain",
        "text/.plain",
        "multipart/mixed",
        "Multipart/alternative",
        "message/rfc822",
        "téxt/plain",
        &format!("{longest}x/plain"),
        &format!("text/{longest}x"),
    ] {
        assert_eq!(
            Attachment::new("a.txt", media_type, Vec::new())
                .unwrap_err()
                .reason(),
            Kind::BadMediaType,
            "{media_type:?}"
        );
    }
    let attachment = attachment("a.txt", &format!("{longest}/{longest}"), b"");
    assert_eq!(attachment.media_type().len(), MOST_MEDIA_TYPE);
    for media_type in ["application/vnd.ms-excel", "image/svg+xml", "a/b!#$&-^_.+"] {
        assert!(Attachment::new("a", media_type, Vec::new()).is_ok());
    }
}

#[test]
fn its_debug_shows_its_length_and_not_its_bytes() {
    let attachment = attachment("a.txt", "text/plain", b"secret words");
    assert_eq!(
        format!("{attachment:?}"),
        "Attachment { filename: \"a.txt\", media_type: \"text/plain\", content_id: None, \
         length: 12 }"
    );
    assert_eq!(attachment.filename(), "a.txt");
    assert_eq!(attachment.content(), b"secret words");
    let inline = attachment.inline("a@example.org").unwrap();
    assert_eq!(
        format!("{inline:?}"),
        "Attachment { filename: \"a.txt\", media_type: \"text/plain\", content_id: \
         Some(\"a@example.org\"), length: 12 }"
    );
}

#[test]
fn an_inline_part_is_disposed_inline_and_named_by_its_content_id() {
    let plain = attachment("logo.png", "image/png", b"\x89PNG");
    assert_eq!(plain.content_id(), None);
    assert_eq!(plain.url(), None);
    let inline = plain.clone().inline("<logo@example.org>").unwrap();
    assert_eq!(inline.content_id(), Some("logo@example.org"));
    assert_eq!(inline.url().as_deref(), Some("cid:logo@example.org"));
    assert_eq!(
        inline.part(),
        "Content-Type: image/png; name=\"logo.png\"\r\n\
         Content-Disposition: inline; filename=\"logo.png\"\r\n\
         Content-ID: <logo@example.org>\r\n\
         Content-Transfer-Encoding: base64\r\n\
         \r\n\
         iVBORw==\r\n"
    );
    assert_eq!(inline.filename(), plain.filename());
    assert_eq!(inline.content(), plain.content());
    assert_eq!(
        plain
            .inline("logo@example.org")
            .unwrap()
            .inline("other@example.org")
            .unwrap()
            .content_id(),
        Some("other@example.org")
    );
}

#[test]
fn a_content_id_is_written_in_its_url_as_rfc_2392_escapes_it() {
    let inline = attachment("a", "image/png", b"")
        .inline("a%b/c?d#e&f'g+h=i!j~k_l-m.n@Example.org")
        .unwrap();
    assert_eq!(
        inline.url().as_deref(),
        Some("cid:a%25b%2Fc%3Fd%23e%26f%27g%2Bh%3Di%21j~k_l-m.n@Example.org")
    );
}

#[test]
fn the_longest_content_id_stands_alone_on_one_line() {
    let domain = "@example.org";
    let left = "x".repeat(crate::MOST_MESSAGE_ID - domain.len());
    let inline = attachment("a", "image/png", b"")
        .inline(&format!("{left}{domain}"))
        .unwrap();
    assert!(
        inline
            .part()
            .contains(&format!("\r\nContent-ID:\r\n <{left}{domain}>\r\n"))
    );
    assert!(inline.part().split("\r\n").all(|line| line.len() <= 998));
    assert_eq!(
        attachment("a", "image/png", b"")
            .inline(&format!("x{left}{domain}"))
            .unwrap_err()
            .reason(),
        Kind::BadContentId
    );
}

#[test]
fn a_content_id_that_is_no_message_id_is_refused() {
    for id in [
        "",
        "<>",
        "logo",
        "logo.example.org",
        "lo go@example.org",
        "logo@example.org\r\nBcc: x@example.org",
        "logo@[192.0.2.1]",
        "lögo@example.org",
        "logo@exämple.org",
        "lo..go@example.org",
        ".logo@example.org",
        "<logo@example.org",
        "logo@example.org>",
        "<<logo@example.org>>",
        "\"logo\"@example.org",
        "lo>go@example.org",
        "logo@@example.org",
        "logo@-example.org",
        "logo@example.org.",
    ] {
        assert_eq!(
            attachment("a", "image/png", b"")
                .inline(id)
                .unwrap_err()
                .reason(),
            Kind::BadContentId,
            "{id:?}"
        );
    }
}
