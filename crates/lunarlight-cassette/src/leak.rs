//! The gate a cassette passes before anyone is handed it.

use std::fmt;

use aho_corasick::AhoCorasick;
use base64::Engine;
use base64::alphabet;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use lunarlight_secret::Secret;

use crate::cassette::{Cassette, Exchange};
use crate::credentials;
use crate::json::{self, Rewrite};

/// How often a text is decoded again: a secret that is escaped in JSON that is
/// Base64 in JSON is three deep.
const DEPTH: u32 = 3;

/// What still holds a credential after scrubbing. It says where, and never
/// what.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Leaks(pub(crate) Vec<String>);

impl Leaks {
    /// Each place, as a sentence.
    #[must_use]
    pub fn places(&self) -> &[String] {
        &self.0
    }
}

impl fmt::Display for Leaks {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the cassette would hold a credential:")?;
        self.0.iter().try_for_each(|place| write!(f, "\n- {place}"))
    }
}

/// What looks for known secrets.
///
/// It has nothing in common with what removes them, and it reads a text in
/// every way a secret may have been written into it.
pub(crate) struct Gate {
    secrets: AhoCorasick,
    /// The length of the shortest, or nothing where there is none.
    shortest: Option<usize>,
}

impl Gate {
    /// A gate for `secrets`, or nothing where they are too many to look for.
    pub(crate) fn new(secrets: &[Secret<String>]) -> Option<Self> {
        let values = || secrets.iter().map(|secret| secret.expose().as_bytes());
        Some(Self {
            secrets: AhoCorasick::new(values()).ok()?,
            shortest: values().map(<[u8]>::len).min(),
        })
    }

    /// Whether `text` holds a secret, however it is written in it.
    pub(crate) fn finds(&self, text: &[u8]) -> bool {
        self.shortest
            .is_some_and(|shortest| self.within(text, shortest, DEPTH))
    }

    fn within(&self, text: &[u8], shortest: usize, depth: u32) -> bool {
        self.secrets.is_match(text)
            || (depth > 0
                && readings(text, shortest)
                    .iter()
                    .any(|reading| self.within(reading, shortest, depth.saturating_sub(1))))
    }

    /// Nothing, where `cassette` holds none of the secrets and no credential in
    /// the clear.
    pub(crate) fn check(&self, cassette: &Cassette) -> Result<(), Leaks> {
        let mut found = Vec::new();
        for (index, exchange) in cassette.exchanges.iter().enumerate() {
            let Exchange {
                request, answer, ..
            } = exchange;
            if self.finds(request.url.as_bytes()) {
                found.push(format!("exchange {index}, in the URL"));
            }
            let response = answer.as_ref().ok();
            let messages = [
                Some(("request", &request.headers, &request.body)),
                response.map(|response| ("response", &response.headers, &response.body)),
            ];
            for (of, headers, body) in messages.into_iter().flatten() {
                let held = headers.iter().filter(|(name, value)| {
                    (credentials::carries(name) && credentials::masked(name, value) != *value)
                        || self.finds(format!("{name}: {value}").as_bytes())
                });
                found.extend(
                    held.map(|(name, _)| {
                        format!("exchange {index}, in a header of the {of}: {name}")
                    }),
                );
                let body = body.bytes().unwrap_or_default();
                if in_clear(body) || self.finds(body) {
                    found.push(format!("exchange {index}, in the body of the {of}"));
                }
            }
        }
        if found.is_empty() {
            Ok(())
        } else {
            Err(Leaks(found))
        }
    }
}

/// Whether `body` is JSON that tells of a header and holds its credential:
/// `{"name": "Authorization", "value": "…"}`.
fn in_clear(body: &[u8]) -> bool {
    struct Told;

    impl Rewrite for Told {
        fn text(&mut self, text: &str) -> String {
            text.to_owned()
        }

        fn takes(&mut self, _: &str, _: &str) -> bool {
            false
        }

        fn announces(&mut self, name: &str) -> bool {
            credentials::carries(name)
        }
    }

    std::str::from_utf8(body)
        .is_ok_and(|text| json::rewritten(text, &mut Told).is_some_and(|told| told != text))
}

/// `text` read in each way a secret may be written in it, where that is
/// another text. A secret is at least `shortest` long.
fn readings(text: &[u8], shortest: usize) -> Vec<Vec<u8>> {
    let spaced = text
        .iter()
        .map(|byte| if *byte == b'+' { b' ' } else { *byte });
    let mut readings = vec![
        decoded(text, escape),
        decoded(text, percent),
        decoded(text, entity),
        spaced.collect(),
    ];
    readings.retain(|reading| reading != text);
    readings.extend((0..4).map(|skip| from_base64(text, shortest, skip)));
    readings.extend((0..2).map(|skip| from_hex(text, shortest, skip)));
    readings.retain(|reading| !reading.is_empty());
    readings
}

/// What an escape says, and what is after it.
type Escaped<'t> = Option<(Vec<u8>, &'t [u8])>;

/// `text` with what `one` reads in place of each escape it starts with.
fn decoded(mut text: &[u8], one: fn(&[u8]) -> Escaped<'_>) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    while let Some((first, after)) = text.split_first() {
        if let Some((said, after)) = one(text) {
            out.extend(said);
            text = after;
        } else {
            out.push(*first);
            text = after;
        }
    }
    out
}

fn hex(digits: &[u8]) -> Option<u32> {
    digits.iter().try_fold(0_u32, |number, digit| {
        Some(
            number
                .saturating_mul(16)
                .saturating_add(char::from(*digit).to_digit(16)?),
        )
    })
}

fn character(code: u32) -> Option<Vec<u8>> {
    Some(char::from_u32(code)?.to_string().into_bytes())
}

/// `\/` and `/`, as JSON writes a character.
fn escape(text: &[u8]) -> Escaped<'_> {
    match text {
        [b'\\', b'u', a, b, c, d, after @ ..] => Some((character(hex(&[*a, *b, *c, *d])?)?, after)),
        [b'\\', sign, after @ ..] => {
            let said = match sign {
                b'n' => b'\n',
                b'r' => b'\r',
                b't' => b'\t',
                _ => *sign,
            };
            Some((vec![said], after))
        }
        _ => None,
    }
}

/// `%2F`, as a URL and a form write a byte.
fn percent(text: &[u8]) -> Escaped<'_> {
    let [b'%', high, low, after @ ..] = text else {
        return None;
    };
    Some((vec![u8::try_from(hex(&[*high, *low])?).ok()?], after))
}

/// `&amp;` and `&#x2F;`, as XML and HTML write a character.
fn entity(text: &[u8]) -> Escaped<'_> {
    const LONGEST: usize = 8;
    let written = text.strip_prefix(b"&")?;
    let end = written
        .iter()
        .take(LONGEST)
        .position(|byte| *byte == b';')?;
    let (name, after) = written.split_at(end);
    let said = match std::str::from_utf8(name).ok()? {
        "amp" => "&".into(),
        "lt" => "<".into(),
        "gt" => ">".into(),
        "quot" => "\"".into(),
        "apos" => "'".into(),
        name => {
            let number = name.strip_prefix('#')?;
            let code = match number.strip_prefix(['x', 'X']) {
                Some(digits) => hex(digits.as_bytes())?,
                None => number.parse().ok()?,
            };
            character(code)?
        }
    };
    Some((said, after.strip_prefix(b";")?))
}

/// What the runs of Base64 in `text` say, read from the character `skip` of
/// each: a run may start before the secret's own does, as after a `/`, and one
/// of four places is where that begins a byte.
fn from_base64(text: &[u8], shortest: usize, skip: usize) -> Vec<u8> {
    const LENIENT: GeneralPurpose = GeneralPurpose::new(
        &alphabet::STANDARD,
        GeneralPurposeConfig::new()
            .with_decode_allow_trailing_bits(true)
            .with_decode_padding_mode(DecodePaddingMode::Indifferent),
    );
    // A mail breaks its Base64 in lines, and a URL has signs of its own for it.
    let written = text.iter().filter(|byte| !matches!(byte, b'\r' | b'\n'));
    let written: Vec<u8> = written
        .map(|byte| match byte {
            b'-' => b'+',
            b'_' => b'/',
            other => *other,
        })
        .collect();
    written
        .split(|byte| !(byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/')))
        .filter(|run| run.len() >= shortest)
        .filter_map(|run| run.get(skip..))
        .flat_map(|run| {
            // One character is not enough for a byte.
            let whole = run.len().saturating_sub(usize::from(run.len() % 4 == 1));
            let run = run.get(..whole).unwrap_or_default();
            LENIENT.decode(run).unwrap_or_default()
        })
        .collect()
}

/// What the runs of hexadecimal digits in `text` say, read from the digit
/// `skip` of each.
fn from_hex(text: &[u8], shortest: usize, skip: usize) -> Vec<u8> {
    text.split(|byte| !byte.is_ascii_hexdigit())
        .filter(|run| run.len() >= shortest)
        .filter_map(|run| run.get(skip..))
        .flat_map(|run| run.as_chunks::<2>().0)
        .filter_map(|pair| u8::try_from(hex(pair)?).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};

    use super::*;
    use crate::body::{Body, OmittedKind};
    use crate::testing::{answered, asked, cassette, exchange, headers};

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
        let form: String = form_urlencoded::byte_serialize(secret.as_bytes()).collect();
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
    fn a_secret_of_whitespace_is_read_as_json_writes_it() {
        let gate = Gate::new(&[Secret::new("a\tb\rc")]).unwrap();
        assert!(gate.finds(b"a\\tb\\rc"));
    }

    #[test]
    fn each_place_is_named_and_nothing_is_quoted() {
        let mut request = asked(&format!("https://api.example/?a={}", "long".repeat(9)));
        request.headers = headers(&["Authorization: Bearer token", "Accept: */*"]);
        request.body = Body::Omitted(OmittedKind::Secret);
        let mut response = answered(200, r#"[{"name":"Cookie","value":"a"}]"#);
        response.headers = vec![("X-Echo".to_owned(), escaped(&secret()))];
        let quiet = exchange(asked("https://api.example/"), answered(200, "[1]"));
        let mut found = cassette(vec![quiet.clone(), exchange(request, response)]);
        let leaks = gate().check(&found).unwrap_err();
        assert_eq!(
            leaks.places(),
            [
                "exchange 1, in the URL",
                "exchange 1, in a header of the request: Authorization",
                "exchange 1, in a header of the response: X-Echo",
                "exchange 1, in the body of the response",
            ]
        );
        assert!(
            leaks
                .to_string()
                .starts_with("the cassette would hold a credential:\n- exchange 1, in the URL\n- ")
        );
        found.exchanges = vec![quiet];
        assert_eq!(gate().check(&found), Ok(()));
        found.exchanges.push(exchange(
            asked("https://api.example/"),
            answered(200, &secret()),
        ));
        assert_eq!(
            gate().check(&found).unwrap_err().places(),
            ["exchange 1, in the body of the response"]
        );
    }
}
