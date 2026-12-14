//! The glue to the JavaScript host: the classes and functions the module
//! exports, each a thin turn of what the bridge answers.
//!
//! It compiles for `wasm32-unknown-unknown` alone, where there is a host to
//! hand a value to. `vectors.sh` runs every vector through it.

use js_sys::{Error, Object, Reflect};
use lunarlight_bridge::Failure;
use wasm_bindgen::prelude::*;

/// The engines this build carries, each with its version, as JSON.
#[wasm_bindgen]
#[must_use]
pub fn versions() -> String {
    crate::versions()
}

/// `failure` as what the host catches: an `Error` with a `kind`, and a
/// `detail` that holds each text the failure says more by its name, as
/// `timing` names which time of a delivery is refused. The detail is an
/// object of its own, so no name of it stands in for one of the error's.
fn thrown(
    Failure {
        kind,
        message,
        detail,
    }: Failure,
) -> JsValue {
    let error = Error::new(&message);
    let said = Object::new();
    // A property set on an object just made, which nothing else can see
    // yet, is set: `Reflect.set` fails only on a frozen object or a proxy.
    for (name, value) in &detail {
        if let Some(text) = value.as_str() {
            let _kept = Reflect::set(&said, &name.as_str().into(), &text.into());
        }
    }
    let _kept = Reflect::set(&error, &"kind".into(), &kind.into());
    let _kept = Reflect::set(&error, &"detail".into(), &said.into());
    error.into()
}

#[cfg(feature = "redact")]
mod redact {
    use js_sys::{Date, Function, Reflect};
    use lunarlight_bridge::redact;
    use send_wrapper::SendWrapper;
    use wasm_bindgen::prelude::*;

    use super::thrown;

    /// A redactor, made once from its rules and used for every text.
    #[wasm_bindgen]
    pub struct Redactor(redact::Redactor);

    #[wasm_bindgen]
    impl Redactor {
        /// The redactor `rules`, as JSON, describe.
        ///
        /// # Errors
        ///
        /// An `Error` of kind `marker`, `pattern` or `request`.
        #[wasm_bindgen(constructor)]
        pub fn new(rules: &str) -> Result<Self, JsValue> {
            redact::Redactor::new(rules).map(Self).map_err(thrown)
        }

        /// `{ "text", "report" }`, as JSON.
        #[must_use]
        pub fn text(&self, text: &str) -> String {
            self.0.text(text)
        }

        /// What `text` takes out of a text, as a JSON list of texts.
        #[must_use]
        pub fn taken(&self, text: &str) -> String {
            self.0.taken(text)
        }

        /// `{ "value", "report" }`, as JSON, of the JSON `value`.
        ///
        /// # Errors
        ///
        /// An `Error` of kind `request` where `value` is not JSON.
        pub fn value(&self, value: &str) -> Result<String, JsValue> {
            self.0.value(value).map_err(thrown)
        }

        /// A stream, which reads lines of up to `longest_line` bytes whole.
        #[must_use]
        pub fn stream(&self, longest_line: Option<usize>) -> Stream {
            Stream(self.0.stream(longest_line))
        }
    }

    /// A chunked scrubber, which answers as the text does wherever its input
    /// is cut.
    #[wasm_bindgen]
    pub struct Stream(redact::Stream);

    #[wasm_bindgen]
    impl Stream {
        /// The redacted bytes that no later piece can change.
        #[must_use]
        pub fn push(&mut self, piece: &[u8]) -> Vec<u8> {
            self.0.push(piece)
        }

        /// The rest.
        #[must_use]
        pub fn finish(&mut self) -> Vec<u8> {
            self.0.finish()
        }

        /// What was removed so far, by rule, as JSON.
        #[must_use]
        pub fn report(&self) -> String {
            self.0.report()
        }
    }

    /// What looks for known secrets, however a text writes them.
    #[wasm_bindgen]
    pub struct Gate(redact::Gate);

    #[wasm_bindgen]
    impl Gate {
        /// A gate for `secrets`, a JSON list of texts.
        ///
        /// # Errors
        ///
        /// An `Error` of kind `known` or `request`.
        #[wasm_bindgen(constructor)]
        pub fn new(secrets: &str) -> Result<Self, JsValue> {
            redact::Gate::new(secrets).map(Self).map_err(thrown)
        }

        /// Whether `text` holds a secret, however it is written in it.
        #[must_use]
        pub fn finds(&self, text: &[u8]) -> bool {
            self.0.finds(text)
        }
    }

    /// Which values are held to their shape alone.
    #[wasm_bindgen]
    pub struct Alike(redact::Alike);

    #[wasm_bindgen]
    impl Alike {
        /// Every value held to itself, but a UUID where `uuids`, a text of
        /// each number of hexadecimal digits in `hex`, and an RFC 3339
        /// moment where `moments`, each to its shape.
        #[wasm_bindgen(constructor)]
        #[must_use]
        pub fn new(uuids: bool, hex: &[u32], moments: bool) -> Self {
            Self(redact::Alike::new(uuids, hex, moments))
        }

        /// The pointers of the first difference of the JSON `taken` from the
        /// JSON `held`, as JSON, or `null`.
        ///
        /// # Errors
        ///
        /// An `Error` of kind `request` where either is no JSON it reads.
        pub fn difference(&self, held: &str, taken: &str) -> Result<String, JsValue> {
            self.0.difference(held, taken).map_err(thrown)
        }
    }

    /// Values learned while the process runs, removed by the redactor it
    /// hands out. Every method that sets something answers with the same
    /// values, so calls chain as they do in the package.
    #[wasm_bindgen]
    pub struct Learned(redact::Learned);

    #[wasm_bindgen]
    impl Learned {
        /// Values learned for a redactor of `rules`, as JSON, each left alone
        /// where it is shorter than `shortest` characters.
        ///
        /// # Errors
        ///
        /// An `Error` of kind `pattern` or `request`.
        #[wasm_bindgen(constructor)]
        pub fn new(rules: &str, shortest: u32) -> Result<Self, JsValue> {
            redact::Learned::new(rules, shortest)
                .map(Self)
                .map_err(thrown)
        }

        /// The same, letting go of a value by the host's `clock`, an object
        /// whose `now()` gives a `Date`.
        #[must_use]
        pub fn timed(&self, clock: JsValue) -> Self {
            let clock = SendWrapper::new(clock);
            Self(self.0.timed(move || read(&clock)))
        }

        /// The same, holding a value `seconds` past its expiry.
        ///
        /// # Errors
        ///
        /// An `Error` of kind `request` where `seconds` is no duration.
        pub fn margin(&self, seconds: f64) -> Result<Self, JsValue> {
            self.0.margin(seconds).map(Self).map_err(thrown)
        }

        /// The same, holding a value that was only sent for `seconds`.
        ///
        /// # Errors
        ///
        /// An `Error` of kind `request` where `seconds` is no duration.
        pub fn retained(&self, seconds: f64) -> Result<Self, JsValue> {
            self.0.retained(seconds).map(Self).map_err(thrown)
        }

        /// The same, taking `many` values for many.
        ///
        /// # Errors
        ///
        /// An `Error` of kind `request` where `many` is 0.
        #[wasm_bindgen(js_name = crowdedPast)]
        pub fn crowded_past(&self, many: u32) -> Result<Self, JsValue> {
            self.0.crowded_past(many).map(Self).map_err(thrown)
        }

        /// The same, removing each value in every spelling as well.
        #[must_use]
        pub fn spelled(&self) -> Self {
            Self(self.0.spelled())
        }

        /// The secret `secret`, `{ "value", "name" }` as JSON, held for as
        /// long as the process runs.
        ///
        /// # Errors
        ///
        /// An `Error` of kind `request` where `secret` is not of that shape.
        pub fn keep(&self, secret: &str) -> Result<(), JsValue> {
            self.0.keep(secret).map_err(thrown)
        }

        /// The secret `secret`, which expires `expires` milliseconds after
        /// the Unix epoch, held until it can no longer be valid. An invalid
        /// date is held for as long as the process runs.
        ///
        /// # Errors
        ///
        /// An `Error` of kind `request` where `secret` is not of that shape.
        #[wasm_bindgen(js_name = keepUntil)]
        pub fn keep_until(&self, secret: &str, expires: f64) -> Result<(), JsValue> {
            self.0.keep_until(secret, expires).map_err(thrown)
        }

        /// Every secret of the text `text` held until it can no longer be
        /// valid: a JSON list of `{ "plain" }` and `{ "secret" }`.
        ///
        /// # Errors
        ///
        /// An `Error` of kind `request` where `text` is not of that shape.
        pub fn sent(&self, text: &str) -> Result<(), JsValue> {
            self.0.sent(text).map_err(thrown)
        }

        /// How many values are held, where more are held than are many,
        /// told once each time it becomes so.
        #[must_use]
        pub fn crowded(&self) -> Option<usize> {
            self.0.crowded()
        }

        /// A redactor of the rules and every value held now.
        ///
        /// # Errors
        ///
        /// An `Error` of kind `marker` or `known`: write nothing then.
        pub fn redactor(&self) -> Result<Redactor, JsValue> {
            self.0.redactor().map(Redactor).map_err(thrown)
        }

        /// A gate for every value held now of at least the shortest length.
        ///
        /// # Errors
        ///
        /// An `Error` of kind `known`.
        pub fn gate(&self) -> Result<Gate, JsValue> {
            self.0.gate().map(Gate).map_err(thrown)
        }
    }

    /// The milliseconds since the Unix epoch that the host's clock tells: an
    /// object whose `now()` gives a `Date`. A clock that cannot be read
    /// tells `NaN`, which the bridge takes for the first instant there is.
    fn read(clock: &JsValue) -> f64 {
        Reflect::get(clock, &"now".into())
            .ok()
            .and_then(|now| now.dyn_into::<Function>().ok())
            .and_then(|now| now.call0(clock).ok())
            .and_then(|date| date.dyn_into::<Date>().ok())
            .map_or(f64::NAN, |date| date.get_time())
    }

    /// `value` in the spelling named `spelling`.
    ///
    /// # Errors
    ///
    /// An `Error` of kind `request` for a spelling there is not.
    #[wasm_bindgen]
    pub fn spelled(spelling: &str, value: &str) -> Result<String, JsValue> {
        redact::spelled(spelling, value).map_err(thrown)
    }

    /// `value` in every spelling, and in either case where `either_case`,
    /// as a JSON list.
    #[wasm_bindgen]
    #[must_use]
    pub fn spellings(value: &str, either_case: bool) -> String {
        redact::spellings(value, either_case)
    }
}

#[cfg(feature = "statement")]
mod statement {
    use lunarlight_bridge::statement;
    use wasm_bindgen::prelude::*;

    use super::thrown;

    /// The name of the format `bytes` are in, if they are in one.
    #[wasm_bindgen]
    #[must_use]
    pub fn detect(bytes: &[u8]) -> Option<String> {
        statement::detect(bytes)
    }

    /// `{ "format", "statements", "checks" }`, as JSON.
    ///
    /// # Errors
    ///
    /// An `Error` of the reader's kind, or of kind `request`.
    #[wasm_bindgen(js_name = readStatements)]
    pub fn read_statements(bytes: &[u8], options: &str) -> Result<String, JsValue> {
        statement::read_statements(bytes, options).map_err(thrown)
    }
}

#[cfg(feature = "webhook")]
mod webhook {
    use js_sys::{Date, Function, JSON, Promise, Reflect};
    use lunarlight_bridge::{Step, webhook};
    use wasm_bindgen::prelude::*;
    use wasm_bindgen_futures::JsFuture;

    use super::thrown;

    /// The names of the vendors in the catalogue, as JSON.
    #[wasm_bindgen]
    #[must_use]
    pub fn vendors() -> String {
        webhook::vendors()
    }

    /// The delivery `request`, as JSON, with the body `body`, verified.
    ///
    /// # Errors
    ///
    /// An `Error` of the kind of the refusal, or of kind `request`.
    #[wasm_bindgen]
    pub fn verify(request: &str, body: &[u8]) -> Result<Verified, JsValue> {
        webhook::verify(request, body).map(Verified).map_err(thrown)
    }

    /// The headers that sign the delivery `request`, as JSON, with the body
    /// `body`, as a list of `[name, value]` in JSON. A build with `webhook`
    /// alone has none, so a Worker that only verifies carries no signer.
    ///
    /// # Errors
    ///
    /// An `Error` of the kind of the refusal to sign, or of kind `request`.
    #[cfg(feature = "webhook-sign")]
    #[wasm_bindgen]
    pub fn sign(request: &str, body: &[u8]) -> Result<String, JsValue> {
        webhook::sign(request, body).map_err(thrown)
    }

    /// The token pushed with the delivery `request`, as JSON, verified.
    ///
    /// # Errors
    ///
    /// An `Error` of the kind of the refusal, or of kind `request`.
    #[wasm_bindgen(js_name = verifyToken)]
    pub fn verify_token(request: &str) -> Result<Verified, JsValue> {
        webhook::verify_token(request).map(Verified).map_err(thrown)
    }

    /// The ID token `request` presents, as JSON, checked against the rules
    /// it states. A build with `webhook` alone has none, so a Worker that
    /// verifies vendors' deliveries carries no check of an ID token.
    ///
    /// # Errors
    ///
    /// An `Error` of the kind of the refusal, or of kind `request`.
    #[cfg(feature = "webhook-id-token")]
    #[wasm_bindgen(js_name = checkIdToken)]
    pub fn check_id_token(request: &str) -> Result<IdToken, JsValue> {
        webhook::check_id_token(request)
            .map(IdToken)
            .map_err(thrown)
    }

    /// The ID token `request` presents, as JSON with no keys, held to the
    /// rules it states with no key: `{ "issuer", "key_id" }`, as JSON, which
    /// says which keys check it. Nothing is proven by it.
    ///
    /// # Errors
    ///
    /// An `Error` of the kind of the refusal, or of kind `request`.
    #[cfg(feature = "webhook-id-token")]
    #[wasm_bindgen(js_name = screenIdToken)]
    pub fn screen_id_token(request: &str) -> Result<String, JsValue> {
        webhook::screen_id_token(request).map_err(thrown)
    }

    /// Checks the token Microsoft's Bot Framework sent with the delivery
    /// `request` describes, as JSON: `{ "headers", "jwks", "cloud",
    /// "app_id", "channel", "now" }`. It is held to the rules of its cloud
    /// for its bot, with the keys of the set endorsed for its channel.
    ///
    /// # Errors
    ///
    /// An `Error` of the kind of the refusal, or of kind `request`.
    #[cfg(feature = "webhook-id-token")]
    #[wasm_bindgen(js_name = checkBotFramework)]
    pub fn check_bot_framework(request: &str) -> Result<IdToken, JsValue> {
        webhook::check_bot_framework(request)
            .map(IdToken)
            .map_err(thrown)
    }

    /// An ID token that was checked. What it says is asked for, and never
    /// shown.
    #[cfg(feature = "webhook-id-token")]
    #[wasm_bindgen]
    pub struct IdToken(webhook::IdToken);

    #[cfg(feature = "webhook-id-token")]
    #[wasm_bindgen]
    impl IdToken {
        /// `{ "issuer", "subject", "proven" }`, as JSON.
        #[must_use]
        pub fn said(&self) -> String {
            self.0.said()
        }

        /// Its claim `name` as text, where it carries one a pattern reads.
        #[must_use]
        pub fn claim(&self, name: &str) -> Option<String> {
            self.0.claim(name)
        }

        /// What was proven, which `once` accepts once.
        #[must_use]
        pub fn verified(&self) -> Verified {
            Verified(self.0.verified())
        }
    }

    /// A delivery that is its vendor's.
    #[wasm_bindgen]
    pub struct Verified(webhook::Verified);

    #[wasm_bindgen]
    impl Verified {
        /// `{ "proof", "id", "until" }`, as JSON.
        #[must_use]
        pub fn proven(&self) -> String {
            self.0.proven()
        }
    }

    /// A promise of `verified`, unless `seen` was told of it before. `seen` is
    /// an object with `insert(id, until)`, which answers `true` for an id it
    /// did not hold, and `until` is an instant in RFC 3339.
    ///
    /// `verified` is lent and not given: it is still the caller's after, as
    /// a delivery may be accepted once and asked about again.
    ///
    /// # Errors
    ///
    /// The promise is rejected with an `Error` of kind `replayed`,
    /// `unidentified` or `unkept`, or of kind `request` where `until` is no
    /// instant.
    #[wasm_bindgen]
    pub fn once(verified: &Verified, seen: JsValue, until: &str) -> Promise {
        let mut step = verified.0.once(until);
        wasm_bindgen_futures::future_to_promise(async move {
            // The bridge asks the store through its question loop, and each
            // question is put to `seen` here, where its promise is awaited.
            loop {
                match step {
                    Step::Done(done) => {
                        return done.map(|kept| Verified(kept).into()).map_err(thrown);
                    }
                    Step::Asks(task) => {
                        let answer = asked(&seen, task.question()).await;
                        step = task.answer(answer);
                    }
                }
            }
        })
    }

    /// What the host's store answers the question `{ "id", "until" }`, as
    /// the bridge reads an answer. Only a store that says that a delivery is
    /// new makes it one, and what the store threw is not kept: the bridge
    /// says nothing of it.
    async fn asked(seen: &JsValue, question: &str) -> &'static str {
        let Ok(promise) = insert(seen, question) else {
            return UNANSWERED;
        };
        match JsFuture::from(promise).await {
            Ok(answer) if answer == JsValue::TRUE => r#"{"ok":true}"#,
            Ok(_) => r#"{"ok":false}"#,
            Err(_) => UNANSWERED,
        }
    }

    /// The answer of a store that did not answer.
    const UNANSWERED: &str = r#"{"error":"unkept"}"#;

    /// `seen.insert(id, until)`, with `until` a `Date`, as a promise. A
    /// Worker runs one thread, so the promise is awaited on the one it was
    /// made on.
    fn insert(seen: &JsValue, question: &str) -> Result<Promise, JsValue> {
        let question = JSON::parse(question)?;
        let id = Reflect::get(&question, &"id".into())?;
        let until = Date::new(&Reflect::get(&question, &"until".into())?);
        let insert: Function = Reflect::get(seen, &"insert".into())?.dyn_into()?;
        let answer = insert.call2(seen, &id, &until)?;
        Ok(Promise::resolve(&answer))
    }
}
