use lunarlight_encoding::{encode_base64, encode_base64url, encode_hex};
use lunarlight_secret::Secret;

use lunarlight_testkit::{escaping_secret as secret, kept_secrets, long_secret};

use super::*;
use crate::spelling::Spelling;

fn gate() -> Gate {
    Gate::new(&kept_secrets()).unwrap()
}

fn escaped(text: &str) -> String {
    serde_json::Value::from(text).to_string()
}

#[test]
fn a_secret_is_found_however_it_is_written() {
    let secret = secret();
    let hex = |bytes: &str| encode_hex(bytes.as_bytes());
    let form = lunarlight_encoding::percent::form(secret.as_bytes());
    let lines = encode_base64(format!("a longer text with {secret} in it").as_bytes());
    let (first, second) = lines.split_at(30);
    let xml = "hunt&#x2F;er&#43;2&amp;&quot;é &lt;&apos;\\\n=x";
    for text in [
        secret.clone(),
        escaped(&secret),
        escaped(&secret).replace('/', "\\/").replace('é', "\\u00E9"),
        form.clone(),
        form.replace('+', "%20").replace("%2B", "+"),
        escaped(&encode_base64(escaped(&secret).as_bytes())),
        xml.to_owned(),
        xml.replace("&#x2F;", "&#X2f;").replace("=x", "=x&gt;"),
        format!("/path/{}", encode_base64url(secret.as_bytes())),
        format!("/pat/{}", encode_base64url(secret.as_bytes())),
        format!("/pa/{}", encode_base64url(secret.as_bytes())),
        format!("/p/{}", encode_base64url(secret.as_bytes())),
        format!("{first}\r\n{second}"),
        format!("{}a", encode_base64url(format!("{secret}.").as_bytes())),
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
        .known(vec![Secret::new(long_secret())])
        .build()
        .unwrap();
    let text = format!("a {} b", long_secret());
    assert_eq!(
        gate().redacted(&redactor, &text).unwrap().as_str(),
        "a [REDACTED] b"
    );
    let encoded = format!("a {} b", encode_base64(long_secret().as_bytes()));
    assert_eq!(gate().redacted(&redactor, &encoded), Err(Leak));
}
