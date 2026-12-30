//! The gate a cassette passes before anyone is handed it.

use lunarlight_redact::Gate;

use crate::cassette::{Cassette, Exchange};
use crate::credentials;
use crate::json::{self, Rewrite};
use crate::messages;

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

impl Leaks {
    pub(crate) fn message(&self) -> lunarlight_said::Message<'static> {
        messages::refused_leak(&listed(&self.0)).into_owned()
    }
}

lunarlight_said::says!(Leaks);

/// Each of `lines` on a line of its own, after the sentence they follow.
pub(crate) fn listed(lines: &[String]) -> String {
    let mut text = String::new();
    for line in lines {
        text.push_str("\n- ");
        text.push_str(line);
    }
    text
}

/// Nothing, where `cassette` holds none of the secrets `gate` looks for and no
/// credential in the clear, but in the headers `shown`, which a test keeps.
pub(crate) fn check(gate: &Gate, cassette: &Cassette, shown: &[String]) -> Result<(), Leaks> {
    let mut found = Vec::new();
    for (index, exchange) in cassette.exchanges.iter().enumerate() {
        let Exchange {
            request, answer, ..
        } = exchange;
        if gate.finds(request.url.as_bytes()) {
            found.push(format!("exchange {index}, in the URL"));
        }
        let response = answer.as_ref().ok();
        let messages = [
            Some(("request", &request.headers, &request.body)),
            response.map(|response| ("response", &response.headers, &response.body)),
        ];
        for (of, headers, body) in messages.into_iter().flatten() {
            let held = headers.iter().filter(|(name, value)| {
                (credentials::carries(name, shown) && credentials::masked(name, value) != *value)
                    || gate.finds(format!("{name}: {value}").as_bytes())
            });
            found.extend(
                held.map(|(name, _)| format!("exchange {index}, in a header of the {of}: {name}")),
            );
            let body = body.bytes().unwrap_or_default();
            if in_clear(body) || gate.finds(body) {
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
            leaks.places(),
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
            check(&gate(), &found, &[]).unwrap_err().places(),
            ["exchange 1, in the body of the response"]
        );
    }

    #[test]
    fn a_header_named_for_a_credential_is_one_unless_a_test_shows_it() {
        let mut request = asked("https://api.example/");
        request.headers = headers(&["X-Hub-Signature: sha1=a"]);
        let told = answered(200, r#"{"name":"X-Csrf-Token","value":"a"}"#);
        let found = cassette(vec![exchange(request, told)]);
        assert_eq!(
            check(&gate(), &found, &[]).unwrap_err().places(),
            [
                "exchange 0, in a header of the request: X-Hub-Signature",
                "exchange 0, in the body of the response",
            ]
        );
        assert_eq!(
            check(&gate(), &found, &["x-hub-signature".to_owned()])
                .unwrap_err()
                .places(),
            ["exchange 0, in the body of the response"]
        );
    }
}
