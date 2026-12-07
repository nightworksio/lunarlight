use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use lunarlight_secret::Secret;

use super::*;
use crate::spelling::Spelling;

/// Assembled, and with every sign that some way of writing escapes.
fn secret() -> String {
    ["hunt/er+2&", "\"é <'\\\n=x"].concat()
}

fn gate() -> Gate {
    Gate::new(&[Secret::new(secret()), Secret::new("long".repeat(9))]).unwrap()
}

fn escaped(text: &str) -> String {
    serde_json::Value::from(text).to_string()
}

#[test]
fn a_secret_is_found_however_it_is_written() {
    let secret = secret();
    let hex = |bytes: &str| -> String {
        bytes
            .bytes()
            .flat_map(|byte| [byte >> 4, byte & 15])
            .map(|half| char::from_digit(half.into(), 16).unwrap())
            .collect()
    };
    let form = Spelling::Form.of(&secret);
    let lines = STANDARD.encode(format!("a longer text with {secret} in it"));
    let (first, second) = lines.split_at(30);
    let xml = "hunt&#x2F;er&#43;2&amp;&quot;é &lt;&apos;\\\n=x";
    for text in [
        secret.clone(),
        escaped(&secret),
        escaped(&secret).replace('/', "\\/").replace('é', "\\u00E9"),
        form.clone(),
        form.replace('+', "%20").replace("%2B", "+"),
        escaped(&STANDARD.encode(escaped(&secret))),
        xml.to_owned(),
        xml.replace("&#x2F;", "&#X2f;").replace("=x", "=x&gt;"),
        format!("/path/{}", URL_SAFE_NO_PAD.encode(&secret)),
        format!("/pat/{}", URL_SAFE_NO_PAD.encode(&secret)),
        format!("/pa/{}", URL_SAFE_NO_PAD.encode(&secret)),
        format!("/p/{}", URL_SAFE_NO_PAD.encode(&secret)),
        format!("{first}\r\n{second}"),
        format!("{}a", URL_SAFE_NO_PAD.encode(format!("{secret}."))),
        hex(&secret),
        format!("a{}", hex(&secret).to_uppercase()),
    ] {
        assert!(gate().finds(format!("<{text}>").as_bytes()), "{text}");
    }
    for text in [
        "",
        "hunter2",
        "\\",
        "\\u12",
        "\\ud800",
        "%",
        "%zz",
        "&",
        "&#;",
        "&no;",
        "&#x110000;",
    ] {
        assert!(!gate().finds(text.as_bytes()), "{text}");
    }
    assert!(!Gate::new(&[]).unwrap().finds(b"text"));
}

#[test]
fn a_secret_is_found_in_every_spelling() {
    let secret = secret();
    for spelling in Spelling::ALL {
        let written = spelling.of(&secret);
        assert!(
            gate().finds(format!("before {written} after").as_bytes()),
            "{}",
            spelling.name()
        );
    }
}

#[test]
fn a_secret_of_whitespace_is_read_as_json_writes_it() {
    let gate = Gate::new(&[Secret::new("a\tb\rc")]).unwrap();
    assert!(gate.finds(b"a\\tb\\rc"));
}

#[test]
fn a_blank_secret_is_left_out() {
    let gate = Gate::new(&[Secret::new(" \t"), Secret::new("\u{a0}")]).unwrap();
    assert!(!gate.finds(b"a \t b\xc2\xa0"));
    assert_eq!(format!("{gate:?}"), "Gate { secrets: 0, .. }");
}

#[test]
fn a_gate_says_how_many_secrets_it_holds_and_not_which() {
    let shown = format!("{:?}", gate());
    assert_eq!(shown, "Gate { secrets: 2, .. }");
    assert!(!shown.contains("long"));
}

#[test]
fn a_checked_text_is_the_text_and_a_leak_says_nothing_of_the_secret() {
    let checked = gate().check("nothing here").unwrap();
    assert_eq!(checked.as_str(), "nothing here");
    assert_eq!(checked.as_ref(), "nothing here");
    assert_eq!(checked.to_string(), "nothing here");
    assert_eq!(serde_json::to_string(&checked).unwrap(), "\"nothing here\"");
    assert_eq!(checked.clone().into_string(), "nothing here");

    let leak = gate().check(&format!("a {}", secret())).unwrap_err();
    assert_eq!(leak, Leak);
    assert_eq!(leak.kind(), "leak");
    assert_eq!(leak.to_string(), "the text holds a known secret");
    assert_eq!(format!("{leak:?}"), "Leak");
}

#[test]
fn a_text_is_redacted_before_it_is_checked() {
    let redactor = Redactor::builder()
        .known(vec![Secret::new("long".repeat(9))])
        .build()
        .unwrap();
    let text = format!("a {} b", "long".repeat(9));
    assert_eq!(
        gate().redacted(&redactor, &text).unwrap().as_str(),
        "a [REDACTED] b"
    );
    let encoded = format!("a {} b", STANDARD.encode("long".repeat(9)));
    assert_eq!(gate().redacted(&redactor, &encoded), Err(Leak));
}
