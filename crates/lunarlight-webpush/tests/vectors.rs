//! The shared vectors of `vectors/webpush/`, run through this crate.
//!
//! They hold which endpoints, subscriptions and topics are taken, the whole
//! request a message is pushed with, and how each push service's answer is
//! read.
//!
//! # The shapes
//!
//! Bytes are in base64 with its padding, and the random bytes a sealing
//! draws are in hex; a browser's keys are in base64url, as it writes them.
//! The case's directory says what is asked of its input:
//!
//! - `endpoint/`: `{ "endpoint" }`, the text of an endpoint. `ok` is
//!   `{ "origin", "host", "service" }`, the push service's name, or `null`
//!   where it is at none that is known.
//! - `topic/`: `{ "topic" }`. `ok` is the topic.
//! - `subscription/`: `{ "json" }`, the text a browser's
//!   `PushSubscription.toJSON()` writes, or
//!   `{ "endpoint", "p256dh", "auth" }`, with `"known": true` where it is
//!   held to the push services that are known. `ok` is
//!   `{ "endpoint", "p256dh" }`, the key written again in base64url without
//!   padding.
//! - `request/`: `{ "key", "subject", "now", "lifetime", "subscription",
//!   "message", "drawn" }`. `key` is the application server's,
//!   `{ "public", "private" }` in base64url; `now` is the time the clock
//!   gives, in RFC 3339; `lifetime` is how long the token lasts in seconds,
//!   12 hours where absent; `subscription` is
//!   `{ "endpoint", "p256dh", "auth" }`; `message` is
//!   `{ "payload", "ttl", "urgency", "topic", "padding" }`, the TTL in
//!   seconds, a wake with no payload where `payload` is absent, `normal`
//!   where `urgency` is, none where `topic` is and 0 where `padding` is;
//!   and `drawn` is what the sealing draws, the sender's private key and
//!   then the salt. `ok` is
//!   `{ "method", "url", "headers", "token", "body" }`: the headers a list
//!   of `[name, value]` pairs in their order, with the token in the
//!   `Authorization` written as `<token>`; `token` is
//!   `{ "header", "claims" }`, the texts it signs; and the body in base64.
//!   An ECDSA signature is random, so the token's is not compared: it is
//!   checked by the key's public half, and a token whose signature does not
//!   hold is answered as one whose header is `unverified`.
//! - `answer/`: `{ "status", "headers" }`, the headers a list of
//!   `[name, value]` pairs. `ok` is `{ "answer", "retry_after_ms" }`, the
//!   wait `null` where there is none.
//!
//! `expect` is `{ "ok": … }` or `{ "error": <kind> }`. The kinds are
//! `endpoint`, `service`, `subscription`, `keys`, `topic`, `ttl`,
//! `too_long`, `lifetime`, `sealing` and `signing`.
//!
//! # Sources
//!
//! - `request/rfc8291` is RFC 8291's section 5: its keys, its message, the
//!   sender's key and salt it draws, and the body it prints. Its token is
//!   made for RFC 8292's claims with RFC 7515 A.3's key.
//! - `answer/` holds the statuses and headers each push service documents:
//!   FCM, Mozilla's autopush, Apple's and Windows' push services.

#[cfg(test)]
mod runner {
    use std::time::Duration;

    use jiff::Timestamp;
    use lunarlight_crypto::Algorithm;
    use lunarlight_crypto::jws::Compact;
    use lunarlight_crypto::vapid::{Subject, VapidKey};
    use lunarlight_crypto_rustcrypto::RustCrypto;
    use lunarlight_encoding::{decode_base64, decode_base64url, encode_base64};
    use lunarlight_secret::Secret;
    use lunarlight_testkit::exchange::response;
    use lunarlight_testkit::vectors::{Vector, unhex};
    use lunarlight_testkit::{FakeRandom, StoppedClock, answered};
    use lunarlight_webpush::{
        Answer, Endpoint, Error, Message, PushService, Sender, Subscription, Topic, Urgency,
    };
    use serde_json::{Value as Json, json};

    fn text(value: &Json) -> &str {
        value
            .as_str()
            .unwrap_or_else(|| panic!("{value} is no text"))
    }

    fn number(value: &Json) -> u64 {
        value
            .as_u64()
            .unwrap_or_else(|| panic!("{value} is no number"))
    }

    fn refused(error: &Error) -> Json {
        json!({ "error": error.kind() })
    }

    fn endpoint(input: &Json) -> Result<Json, Error> {
        let read = Endpoint::new(text(&input["endpoint"]))?;
        Ok(json!({
            "origin": read.origin(),
            "host": read.host(),
            "service": read.service().map(PushService::name),
        }))
    }

    fn topic(input: &Json) -> Result<Json, Error> {
        Topic::new(text(&input["topic"])).map(|topic| json!(topic.as_str()))
    }

    fn read_subscription(input: &Json) -> Result<Subscription, Error> {
        if let Some(written) = input.get("json") {
            return Subscription::from_json(text(written).as_bytes());
        }
        Subscription::from_base64url(
            text(&input["endpoint"]),
            text(&input["p256dh"]),
            &Secret::named("auth", text(&input["auth"]).to_owned()),
        )
    }

    fn subscription(input: &Json) -> Result<Json, Error> {
        let mut read = read_subscription(input)?;
        if input.get("known") == Some(&json!(true)) {
            read = read.known()?;
        }
        Ok(json!({
            "endpoint": read.endpoint().expose(),
            "p256dh": read.keys().public().to_base64url(),
        }))
    }

    /// The texts the token signs, where its signature holds by `key`.
    fn token(token: &str, key: &VapidKey) -> Json {
        let read = Compact::read(token).unwrap();
        let holds = RustCrypto::verifying().verified(
            Algorithm::EcdsaP256Sha256,
            key.public().into(),
            read.signing_input().as_bytes(),
            read.signature(),
        );
        let written = read.signing_input().split('.').next().unwrap_or_default();
        let header = if holds == Ok(true) {
            String::from_utf8(decode_base64url(written).unwrap()).unwrap()
        } else {
            "unverified".to_owned()
        };
        let claims = String::from_utf8(read.payload().to_vec()).unwrap();
        json!({ "header": header, "claims": claims })
    }

    fn request(input: &Json) -> Result<Json, Error> {
        let keys = &input["key"];
        let key = VapidKey::from_base64url(
            text(&keys["public"]),
            &Secret::named("vapid", text(&keys["private"]).to_owned()),
        )
        .unwrap();
        let subject = Subject::new(text(&input["subject"])).unwrap();
        let now: Timestamp = text(&input["now"]).parse().unwrap();
        let mut sender = Sender::new(
            RustCrypto::new(FakeRandom::seeded(8291)),
            RustCrypto::new(FakeRandom::of(unhex(text(&input["drawn"])).unwrap())),
            StoppedClock::at(now),
            key.clone(),
            subject,
        );
        if let Some(lifetime) = input.get("lifetime") {
            sender = sender.lasting(Duration::from_secs(number(lifetime)));
        }
        let to = read_subscription(&input["subscription"])?;
        let asked = &input["message"];
        let payload = asked
            .get("payload")
            .map(|bytes| decode_base64(text(bytes)).unwrap());
        let ttl = Duration::from_secs(number(&asked["ttl"]));
        let mut message = payload
            .as_deref()
            .map_or_else(|| Message::wake(ttl), |payload| Message::new(payload, ttl));
        if let Some(urgency) = asked.get("urgency") {
            message = message.with_urgency(Urgency::named(text(urgency)).unwrap());
        }
        if let Some(topic) = asked.get("topic") {
            message = message.with_topic(Topic::new(text(topic))?);
        }
        if let Some(padding) = asked.get("padding") {
            message = message.padded(usize::try_from(number(padding)).unwrap());
        }
        let written = answered(sender.request(&to, &message)).unwrap()?;
        let mut signed = Json::Null;
        let headers: Vec<Json> = written
            .headers
            .iter()
            .map(|(name, value)| {
                let value = value.expose().to_string();
                let value = match value
                    .strip_prefix("vapid t=")
                    .and_then(|rest| rest.split_once(", k="))
                {
                    Some((made, k)) if name.as_str() == "Authorization" => {
                        signed = token(made, &key);
                        format!("vapid t=<token>, k={k}")
                    }
                    _ => value,
                };
                json!([name.as_str(), value])
            })
            .collect();
        Ok(json!({
            "method": written.method.as_str(),
            "url": written.url.expose().as_str(),
            "headers": headers,
            "token": signed,
            "body": encode_base64(&written.body),
        }))
    }

    fn answer(input: &Json) -> Json {
        let headers: Vec<(&str, &str)> = input["headers"]
            .as_array()
            .map(|pairs| {
                pairs
                    .iter()
                    .map(|pair| (text(&pair[0]), text(&pair[1])))
                    .collect()
            })
            .unwrap_or_default();
        let status = u16::try_from(number(&input["status"])).unwrap();
        let read = Answer::read(&response(status, &headers, b""));
        let wait = read
            .retry_after()
            .map(|wait| u64::try_from(wait.as_millis()).unwrap());
        json!({ "answer": read.name(), "retry_after_ms": wait })
    }

    fn answer_case(case: &str, input: &Json) -> Json {
        let answer = match case.split('/').next() {
            Some("endpoint") => endpoint(input),
            Some("topic") => topic(input),
            Some("subscription") => subscription(input),
            Some("request") => request(input),
            Some("answer") => Ok(answer(input)),
            _ => panic!("a case the runner does not know: {case}"),
        };
        answer.map_or_else(|error| refused(&error), |ok| json!({ "ok": ok }))
    }

    #[test]
    fn every_vector_is_answered_as_it_expects() {
        lunarlight_testkit::vectors::answer_vectors(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../vectors/webpush"),
            "webpush",
            |vector: Vector| {
                let answer = answer_case(&vector.case, &vector.input);
                (vector.expect, answer)
            },
        )
        .unwrap();
    }
}
