use super::*;
use crate::address::Address;

fn mailbox(text: &str) -> Mailbox {
    Mailbox::parse_utf8(text).unwrap()
}

fn lines(field: &str) -> Vec<String> {
    let field = field.strip_suffix("\r\n").unwrap();
    field.split("\r\n").map(str::to_owned).collect()
}

fn subject(text: &str) -> Vec<String> {
    lines(&unstructured_field("Subject", text).unwrap())
}

#[test]
fn plain_text_is_written_as_it_is_and_folds_between_its_words() {
    assert_eq!(
        subject("Version 1.2.0 is out"),
        ["Subject: Version 1.2.0 is out"]
    );
    let long = ["release"; 40].join(" ");
    let folded = subject(&long);
    assert!(folded.len() > 3, "{folded:?}");
    assert!(folded.iter().all(|line| line.len() <= MOST_HEADER_LINE));
    assert_eq!(folded.join("").replacen("Subject: ", "", 1), long);
    assert_eq!(
        subject("under_score = equals?"),
        ["Subject: under_score = equals?"]
    );
}

#[test]
fn each_line_folds_at_its_exact_limit_and_an_encoded_word_fills_its_room_exactly() {
    let fits = "y".repeat(MOST_HEADER_LINE - "Subject: ".len());
    assert_eq!(subject(&fits), [format!("Subject: {fits}")]);
    let over = "y".repeat(MOST_HEADER_LINE - "Subject: ".len() + 1);
    assert_eq!(subject(&over), ["Subject:".to_owned(), format!(" {over}")]);
    let filled = "x".repeat(MOST_HEADER_LINE);
    assert_eq!(
        subject(&filled),
        [
            format!("Subject: =?UTF-8?Q?{}?=", "x".repeat(55)),
            format!(" =?UTF-8?Q?{}?=", "x".repeat(23)),
        ]
    );
}

#[test]
fn text_is_encoded_where_it_is_not_plain_ascii_reads_as_an_encoded_word_or_has_a_long_word() {
    let long_word = "x".repeat(MOST_HEADER_LINE);
    let fitting_word = "y".repeat(MOST_HEADER_LINE - 1);
    for (text, encoded) in [
        ("Zoë ships 🚀 v2 — finally", true),
        ("=?UTF-8?Q?spoofed?=", true),
        ("a =? b", true),
        ("two  spaces", true),
        (" leading", true),
        ("", true),
        ("line\r\nBcc: victim@example.org", true),
        (long_word.as_str(), true),
        (fitting_word.as_str(), false),
        (&"日本語のリリースノート".repeat(12), true),
        (&"🚀".repeat(40), true),
    ] {
        let lines = subject(text);
        assert_eq!(
            lines.iter().any(|line| line.contains("=?UTF-8?Q?")),
            encoded && !text.is_empty(),
            "{text:?}: {lines:?}"
        );
        for line in &lines {
            let most = if line.contains("=?") {
                MOST_ENCODED_LINE
            } else {
                MOST_HEADER_LINE
            };
            assert!(line.len() <= most, "{line}");
            assert!(line.is_ascii(), "{line}");
        }
    }
    assert_eq!(subject(""), ["Subject:"]);
}

#[test]
fn encoded_words_fill_the_room_left_on_their_line_and_fold_only_where_none_is_left() {
    assert_eq!(
        subject("Grüße from Köln: version 2.0 is out, with many improvements for everyone"),
        [
            "Subject: =?UTF-8?Q?Gr=C3=BC=C3=9Fe_from_K=C3=B6ln=3A_version_2=2E0_is_out?=",
            " =?UTF-8?Q?=2C_with_many_improvements_for_everyone?=",
        ]
    );
    let to = address_field(
        "To",
        &[
            mailbox("Plain <watcher-number-one@lists.example.org>"),
            mailbox("Zoë <z@example.org>"),
        ],
    )
    .unwrap();
    assert_eq!(
        lines(&to),
        [
            "To: \"Plain\" <watcher-number-one@lists.example.org>, =?UTF-8?Q?Zo=C3=AB?=",
            " <z@example.org>",
        ]
    );
    let to = address_field(
        "To",
        &[
            mailbox("Plain <watcher-number-ones@lists.example.org>"),
            mailbox("Zoë <z@example.org>"),
        ],
    )
    .unwrap();
    assert_eq!(
        lines(&to),
        [
            "To: \"Plain\" <watcher-number-ones@lists.example.org>,",
            " =?UTF-8?Q?Zo=C3=AB?= <z@example.org>",
        ]
    );
}

#[test]
fn a_name_is_quoted_where_it_is_plain_and_fits_a_line_and_encoded_where_not() {
    let plain = "p".repeat(MOST_HEADER_LINE - 3);
    let long = "q".repeat(MOST_HEADER_LINE - 2);
    for (name, quoted) in [
        ("Plain Name", true),
        (plain.as_str(), true),
        (long.as_str(), false),
        ("Looks =?UTF-8?Q?x?=", false),
        ("Zoë", false),
        ("O'Brien, Ops (on call)", true),
    ] {
        let from = Mailbox::new(Some(name), Address::parse("n@example.org").unwrap()).unwrap();
        let field = address_field("From", &[from]).unwrap();
        assert_eq!(
            field.contains(&format!("\"{name}\"")),
            quoted,
            "{name}: {field}"
        );
        assert!(field.ends_with(" <n@example.org>\r\n"), "{field}");
    }
}

#[test]
fn many_mailboxes_fold_after_their_commas() {
    let to: Vec<Mailbox> = (0..30)
        .map(|n| mailbox(&format!("Watcher number {n} <watcher-{n}@example.org>")))
        .collect();
    let field = address_field("To", &to).unwrap();
    let lines = lines(&field);
    assert!(lines.len() > 10);
    assert!(lines.iter().all(|line| line.len() <= MOST_HEADER_LINE));
    assert!(lines.iter().all(|line| !line.ends_with(' ')));
    assert!(lines.iter().skip(1).all(|line| line.starts_with(' ')));
    assert_eq!(field.matches('<').count(), 30);
}

#[test]
fn an_address_beyond_ascii_is_written_in_utf8_between_its_brackets() {
    let field = address_field("To", &[mailbox("jörg@example.org")]).unwrap();
    assert_eq!(field, "To: <jörg@example.org>\r\n");
}

#[test]
fn a_field_is_named_in_printable_ascii_without_a_colon_and_lists_at_least_one_mailbox() {
    for name in [
        "",
        "Sub ject",
        "Subject:",
        "Süb",
        "X\r\nBcc",
        &"X".repeat(MOST_FIELD_NAME + 1),
    ] {
        assert_eq!(
            unstructured_field(name, "x").unwrap_err().reason(),
            Kind::BadFieldName,
            "{name:?}"
        );
        assert_eq!(
            address_field(name, &[mailbox("a@example.org")])
                .unwrap_err()
                .reason(),
            Kind::BadFieldName
        );
    }
    let longest = "X".repeat(MOST_FIELD_NAME);
    let field = unstructured_field(&longest, "value").unwrap();
    assert_eq!(lines(&field), [format!("{longest}:"), " value".to_owned()]);
    let encoded = unstructured_field(&longest, "é").unwrap();
    assert_eq!(
        lines(&encoded),
        [format!("{longest}:"), " =?UTF-8?Q?=C3=A9?=".to_owned()]
    );
    assert_eq!(
        address_field("To", &[]).unwrap_err().reason(),
        Kind::NoRecipient
    );
}

#[test]
fn q_encoding_writes_letters_digits_and_five_marks_as_themselves_and_a_space_as_underscore() {
    assert_eq!(q_encoded('a'), "a");
    assert_eq!(q_encoded('Z'), "Z");
    assert_eq!(q_encoded('7'), "7");
    for mark in ['!', '*', '+', '-', '/'] {
        assert_eq!(q_encoded(mark), mark.to_string());
    }
    assert_eq!(q_encoded(' '), "_");
    assert_eq!(q_encoded('_'), "=5F");
    assert_eq!(q_encoded('='), "=3D");
    assert_eq!(q_encoded('?'), "=3F");
    assert_eq!(q_encoded('\r'), "=0D");
    assert_eq!(q_encoded('🚀'), "=F0=9F=9A=80");
}
