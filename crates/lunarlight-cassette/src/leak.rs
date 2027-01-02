//! The gate a cassette passes before anyone is handed it.

use lunarlight_redact::Gate;

use crate::cassette::{Cassette, Exchange};
use crate::credentials;
use crate::json::{self, Rewrite};
use crate::messages;

/// What still holds a credential after scrubbing. It says where, and never
/// what.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Leaks(pub(crate) Vec<Place>);

impl Leaks {
    /// Each place, which says itself as a sentence.
    #[must_use]
    pub fn places(&self) -> &[Place] {
        &self.0
    }
}

/// Where in a cassette a credential is.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Place {
    /// The place of its exchange in the cassette, counted from 0.
    pub exchange: usize,
    /// The part of that exchange.
    pub part: Part,
}

/// The part of an exchange a credential is in.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Part {
    /// The URL that was asked for.
    Url,
    /// A header.
    Header {
        /// The message it is a header of.
        of: Side,
        /// Its name, as it was sent.
        name: String,
    },
    /// The body of a message.
    Body {
        /// The message it is the body of.
        of: Side,
    },
}

/// A message of an exchange.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// What was asked.
    Request,
    /// What was answered.
    Response,
}

impl Place {
    fn message(&self) -> lunarlight_said::Message<'_> {
        let at = self.exchange;
        match &self.part {
            Part::Url => messages::place_url(at),
            Part::Header { of, name } => match of {
                Side::Request => messages::place_header_request(at, name),
                Side::Response => messages::place_header_response(at, name),
            },
            Part::Body { of } => match of {
                Side::Request => messages::place_body_request(at),
                Side::Response => messages::place_body_response(at),
            },
        }
    }
}

impl Leaks {
    pub(crate) fn message(&self) -> lunarlight_said::Message<'static> {
        messages::refused_leak(&listed(&self.0)).into_owned()
    }
}

lunarlight_said::says!(Leaks, Place);

/// Each of `lines` on a line of its own, after the sentence they follow.
pub(crate) fn listed(lines: impl IntoIterator<Item = impl ToString>) -> String {
    let mut text = String::new();
    for line in lines {
        text.push_str("\n- ");
        text.push_str(&line.to_string());
    }
    text
}

/// Nothing, where `cassette` holds none of the secrets `gate` looks for and no
/// credential in the clear, but in the headers `shown`, which a test keeps.
pub(crate) fn check(gate: &Gate, cassette: &Cassette, shown: &[String]) -> Result<(), Leaks> {
    let mut found = Vec::new();
    for (exchange, held) in cassette.exchanges.iter().enumerate() {
        let mut tell = |part| found.push(Place { exchange, part });
        let Exchange {
            request, answer, ..
        } = held;
        if gate.finds(request.url.as_bytes()) {
            tell(Part::Url);
        }
        let response = answer.as_ref().ok();
        let messages = [
            Some((Side::Request, &request.headers, &request.body)),
            response.map(|response| (Side::Response, &response.headers, &response.body)),
        ];
        for (of, headers, body) in messages.into_iter().flatten() {
            let held = headers.iter().filter(|(name, value)| {
                (credentials::carries(name, shown) && credentials::masked(name, value) != *value)
                    || gate.finds(format!("{name}: {value}").as_bytes())
            });
            for (name, _) in held {
                let name = name.clone();
                tell(Part::Header { of, name });
            }
            let body = body.bytes().unwrap_or_default();
            if in_clear(body) || gate.finds(body) {
                tell(Part::Body { of });
            }
        }
    }
    if found.is_empty() {
        Ok(())
    } else {
        Err(Leaks(found))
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
            credentials::withholds(name)
        }
    }

    std::str::from_utf8(body)
        .is_ok_and(|text| json::rewritten(text, &mut Told).is_some_and(|told| told != text))
}

#[cfg(test)]
mod tests {
    use lunarlight_testkit::{escaping_secret as secret, kept_secrets, long_secret};

    use super::*;
    use crate::body::{Body, OmittedKind};
    use crate::testing::{answered, asked, cassette, exchange, headers};

    fn gate() -> Gate {
        Gate::new(&kept_secrets()).unwrap()
    }

    /// Each place `found` leaks at, as it says itself.
    fn places(found: &Cassette, shown: &[String]) -> Vec<String> {
        let leaks = check(&gate(), found, shown).unwrap_err();
        leaks.places().iter().map(Place::to_string).collect()
    }

    fn escaped(text: &str) -> String {
        serde_json::Value::from(text).to_string()
    }

    #[test]
    fn each_place_is_named_and_nothing_is_quoted() {
        let mut request = asked(&format!("https://api.example/?a={}", long_secret()));
        request.headers = headers(&[
            "Authorization: Bearer token",
            "Accept: */*",
            "X-Csrf-Token: plain",
        ]);
        request.body = Body::Omitted(OmittedKind::Secret);
        let mut response = answered(200, r#"[{"name":"Cookie","value":"a"}]"#);
        response.headers = vec![("X-Echo".to_owned(), escaped(&secret()))];
        let quiet = exchange(asked("https://api.example/"), answered(200, "[1]"));
        let mut found = cassette(vec![quiet.clone(), exchange(request, response)]);
        let leaks = check(&gate(), &found, &[]).unwrap_err();
        assert_eq!(
            leaks.places().first(),
            Some(&Place {
                exchange: 1,
                part: Part::Url
            })
        );
        assert_eq!(
            places(&found, &[]),
            [
                "exchange 1, in the URL",
                "exchange 1, in a header of the request: Authorization",
                "exchange 1, in a header of the request: X-Csrf-Token",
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
        assert_eq!(check(&gate(), &found, &[]), Ok(()));
        found.exchanges.push(exchange(
            asked("https://api.example/"),
            answered(200, &secret()),
        ));
        assert_eq!(
            places(&found, &[]),
            ["exchange 1, in the body of the response"]
        );
        let mut sent = asked("https://api.example/");
        sent.body = Body::new(secret());
        found.exchanges = vec![exchange(sent, answered(200, ""))];
        assert_eq!(
            places(&found, &[]),
            ["exchange 0, in the body of the request"]
        );
    }

    #[test]
    fn a_header_named_for_a_credential_is_one_unless_a_test_shows_it() {
        let mut request = asked("https://api.example/");
        request.headers = headers(&["X-Hub-Signature: sha1=a"]);
        let told = answered(200, r#"{"name":"X-Csrf-Token","value":"a"}"#);
        let found = cassette(vec![exchange(request, told)]);
        assert_eq!(
            places(&found, &[]),
            [
                "exchange 0, in a header of the request: X-Hub-Signature",
                "exchange 0, in the body of the response",
            ]
        );
        assert_eq!(
            places(&found, &["x-hub-signature".to_owned()]),
            ["exchange 0, in the body of the response"]
        );
    }
}
