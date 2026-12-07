use super::*;

/// The one reply `bytes` hold, by its count of lines, or why they are none.
fn read_whole(bytes: &[u8]) -> Result<Option<usize>, Kind> {
    let mut replies = Replies::default();
    replies.take(bytes);
    replies
        .reply()
        .map(|reply| reply.map(|reply| reply.lines().len()))
        .map_err(|error| error.reason())
}

fn named(line: &str) -> String {
    let mut replies = Replies::default();
    replies.take(line.as_bytes());
    replies.reply().unwrap().unwrap().named()
}

#[test]
fn replies_are_read_whole_across_reads_and_bounded() {
    let mut replies = Replies::default();
    assert!(!replies.pending());
    replies.take(b"250-first\r\n250-SIZE 10");
    assert_eq!(replies.reply(), Ok(None));
    assert!(replies.pending());
    replies.take(b"\r\n250 last\r\n354 go\r\n");
    let reply = replies.reply().unwrap().unwrap();
    assert_eq!(reply.code(), 250);
    assert_eq!(reply.lines(), ["first", "SIZE 10", "last"]);
    assert_eq!(reply.enhanced(), None);
    assert!(!reply.transient());
    assert!(replies.pending());
    assert_eq!(replies.reply().unwrap().unwrap().code(), 354);
    assert!(!replies.pending());
    replies.take(b"250-one\r\n251 two\r\n");
    assert_eq!(replies.reply().unwrap_err().reason(), Kind::UnreadableReply);
    assert_eq!(read_whole(&[b'2'; 4_096]), Err(Kind::ReplyTooLong));
}

#[test]
fn a_line_is_three_digits_from_200_to_599_then_a_space_a_hyphen_or_nothing() {
    for (bytes, read) in [
        (&b"250\r\n"[..], Ok(Some(1))),
        (b"250 \r\n", Ok(Some(1))),
        (b"599 x\r\n", Ok(Some(1))),
        (b"200 x\r\n", Ok(Some(1))),
        (b"199 x\r\n", Err(Kind::UnreadableReply)),
        (b"600 x\r\n", Err(Kind::UnreadableReply)),
        (b"25 x\r\n", Err(Kind::UnreadableReply)),
        (b"2a0 x\r\n", Err(Kind::UnreadableReply)),
        (b"+50 x\r\n", Err(Kind::UnreadableReply)),
        (b"250x\r\n", Err(Kind::UnreadableReply)),
        (b"\r\n", Err(Kind::UnreadableReply)),
        (b"HTTP/1.1 400 Bad Request\r\n", Err(Kind::UnreadableReply)),
        (b"250 ok\n", Ok(None)),
        (b"250 \xff\xfe\r\n", Ok(Some(1))),
    ] {
        assert_eq!(
            read_whole(bytes),
            read,
            "{:?}",
            String::from_utf8_lossy(bytes)
        );
    }
    let mut lossy = Replies::default();
    lossy.take(b"250 ok\xe9\r\n");
    assert_eq!(lossy.reply().unwrap().unwrap().lines(), ["ok\u{fffd}"]);
}

#[test]
fn a_reply_is_named_by_its_codes_alone() {
    let mut named_replies = Replies::default();
    named_replies.take(b"535 5.7.8 Error: authentication failed: secret\r\n");
    let reply = named_replies.reply().unwrap().unwrap();
    assert_eq!(reply.named(), "535 5.7.8");
    assert_eq!(reply.enhanced(), Some("5.7.8"));
    named_replies.take(b"450 no enhanced code\r\n");
    let reply = named_replies.reply().unwrap().unwrap();
    assert_eq!(reply.named(), "450");
    assert!(reply.transient());
}

#[test]
fn an_enhanced_status_code_is_a_class_of_2_4_or_5_and_two_parts_of_one_to_three_digits() {
    for (line, name) in [
        ("550 5.7.8 refused\r\n", "550 5.7.8"),
        ("250 2.0.0\r\n", "250 2.0.0"),
        ("450 4.123.999 later\r\n", "450 4.123.999"),
        ("550 3.7.8 refused\r\n", "550"),
        ("550 5.7 refused\r\n", "550"),
        ("550 5.7.8.9 refused\r\n", "550"),
        ("550 5.1234.1 refused\r\n", "550"),
        ("550 5.7.1234 refused\r\n", "550"),
        ("550 5.x.1 refused\r\n", "550"),
        ("550 5..1 refused\r\n", "550"),
        ("550\r\n", "550"),
    ] {
        assert_eq!(named(line), name, "{line}");
    }
}

#[test]
fn a_reply_is_bounded_by_its_lines_and_by_every_byte_of_them() {
    let mut many = Replies::default();
    many.take("250-\r\n".repeat(MOST_REPLY_LINES).as_bytes());
    assert_eq!(many.reply(), Ok(None));
    many.take(b"250-\r\n");
    assert_eq!(many.reply().unwrap_err().reason(), Kind::ReplyTooLong);
    let text = "x".repeat(125);
    let lines = MOST_REPLY / (text.len() + 6) + 1;
    assert!(lines <= MOST_REPLY_LINES && lines * text.len() <= MOST_REPLY);
    let mut long = Replies::default();
    long.take(format!("250-{text}\r\n").repeat(lines).as_bytes());
    assert_eq!(long.reply().unwrap_err().reason(), Kind::ReplyTooLong);
    let mut whole = Replies::default();
    whole.take(format!("250-{text}\r\n").repeat(lines - 2).as_bytes());
    whole.take(b"250 last\r\n");
    assert_eq!(
        whole
            .reply()
            .map(|reply| reply.map(|reply| reply.lines().len())),
        Ok(Some(lines - 1))
    );
    assert!(!whole.pending());
}

#[test]
fn a_reply_at_each_bound_is_read_and_one_byte_past_it_is_not() {
    let line = |code: &str, length: usize| format!("{code}{}\r\n", "x".repeat(length - 4));
    assert_eq!(
        read_whole(line("250 ", MOST_REPLY_LINE).as_bytes()),
        Ok(Some(1))
    );
    assert_eq!(
        read_whole(line("250 ", MOST_REPLY_LINE + 1).as_bytes()),
        Err(Kind::ReplyTooLong)
    );
    assert_eq!(read_whole(&vec![b'2'; MOST_REPLY_LINE]), Ok(None));
    assert_eq!(
        read_whole(&vec![b'2'; MOST_REPLY_LINE + 1]),
        Err(Kind::ReplyTooLong)
    );
    let lines = MOST_REPLY / MOST_REPLY_LINE;
    let most = format!(
        "{}{}",
        line("250-", MOST_REPLY_LINE - 2).repeat(lines - 1),
        line("250 ", MOST_REPLY_LINE - 2)
    );
    assert_eq!(most.len(), MOST_REPLY);
    assert_eq!(read_whole(most.as_bytes()), Ok(Some(lines)));
    let over = format!(
        "{}{}",
        line("250-", MOST_REPLY_LINE - 2).repeat(lines - 1),
        line("250 ", MOST_REPLY_LINE - 1)
    );
    assert_eq!(read_whole(over.as_bytes()), Err(Kind::ReplyTooLong));
    let counted = format!("{}250 \r\n", "250-\r\n".repeat(MOST_REPLY_LINES - 1));
    assert_eq!(read_whole(counted.as_bytes()), Ok(Some(MOST_REPLY_LINES)));
    let more = format!("{}250 \r\n", "250-\r\n".repeat(MOST_REPLY_LINES));
    assert_eq!(read_whole(more.as_bytes()), Err(Kind::ReplyTooLong));
}

#[test]
fn bytes_cut_anywhere_read_as_the_same_replies() {
    let bytes = b"220-smtp.example.org\r\n220 ready\r\n250-a\r\n250-SIZE 10\r\n250 last\r\n";
    let mut whole = Replies::default();
    whole.take(bytes);
    let mut expected = Vec::new();
    while let Some(reply) = whole.reply().unwrap() {
        expected.push(reply);
    }
    assert_eq!(expected.len(), 2);
    for cut in 0..bytes.len() {
        let mut replies = Replies::default();
        let mut read = Vec::new();
        for piece in [&bytes[..cut], &bytes[cut..]] {
            replies.take(piece);
            while let Some(reply) = replies.reply().unwrap() {
                read.push(reply);
            }
        }
        assert_eq!(read, expected, "cut at {cut}");
    }
}
