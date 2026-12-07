//! The glue to the JavaScript host: the classes and functions the module
//! exports, each a thin turn of what the engine modules answer.
//!
//! It compiles for `wasm32-unknown-unknown` alone, where there is a host to
//! hand a value to. `vectors.sh` runs every vector through it.

use js_sys::{Error, Reflect};
use wasm_bindgen::prelude::*;

use crate::Failure;

/// The engines this build carries, each with its version, as JSON.
#[wasm_bindgen]
#[must_use]
pub fn versions() -> String {
    crate::versions()
}

/// `failure` as what the host catches: an `Error` with a `kind`.
fn thrown(Failure { kind, message }: Failure) -> JsValue {
    let error = Error::new(&message);
    // A property set on an error just made, which nothing else can see yet,
    // is set: `Reflect.set` fails only on a frozen object or a proxy.
    let _kept = Reflect::set(&error, &"kind".into(), &kind.into());
    error.into()
}

#[cfg(feature = "redact")]
mod redact {
    use lunarlight_redact::{Redactor as Engine, Stream as Running};
    use wasm_bindgen::prelude::*;

    use super::thrown;
    use crate::redact;

    /// A redactor, made once from its rules and used for every text.
    #[wasm_bindgen]
    pub struct Redactor(Engine);

    #[wasm_bindgen]
    impl Redactor {
        /// The redactor `rules`, as JSON, describe.
        ///
        /// # Errors
        ///
        /// An `Error` of kind `marker`, `pattern` or `request`.
        #[wasm_bindgen(constructor)]
        pub fn new(rules: &str) -> Result<Self, JsValue> {
            redact::redactor(rules).map(Self).map_err(thrown)
        }

        /// `{ "text", "report" }`, as JSON.
        #[must_use]
        pub fn text(&self, text: &str) -> String {
            redact::text(&self.0, text)
        }

        /// `{ "value", "report" }`, as JSON, of the JSON `value`.
        ///
        /// # Errors
        ///
        /// An `Error` of kind `request` where `value` is not JSON.
        pub fn value(&self, value: &str) -> Result<String, JsValue> {
            redact::value(&self.0, value).map_err(thrown)
        }

        /// A stream, which reads lines of up to `longest_line` bytes whole.
        #[must_use]
        pub fn stream(&self, longest_line: Option<usize>) -> Stream {
            Stream(redact::stream(&self.0, longest_line))
        }
    }

    /// A chunked scrubber, which answers as the text does wherever its input
    /// is cut.
    #[wasm_bindgen]
    pub struct Stream(Running);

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
            redact::report(&self.0)
        }
    }

    /// What looks for known secrets, however a text writes them.
    #[wasm_bindgen]
    pub struct Gate(lunarlight_redact::Gate);

    #[wasm_bindgen]
    impl Gate {
        /// A gate for `secrets`, a JSON list of texts.
        ///
        /// # Errors
        ///
        /// An `Error` of kind `known` or `request`.
        #[wasm_bindgen(constructor)]
        pub fn new(secrets: &str) -> Result<Self, JsValue> {
            redact::gate(secrets).map(Self).map_err(thrown)
        }

        /// Whether `text` holds a secret, however it is written in it.
        #[must_use]
        pub fn finds(&self, text: &[u8]) -> bool {
            self.0.finds(text)
        }
    }

    /// Which values are held to their shape alone.
    #[wasm_bindgen]
    pub struct Alike(lunarlight_redact::Alike);

    #[wasm_bindgen]
    impl Alike {
        /// Every value held to itself, but a UUID where `uuids`, a text of
        /// each number of hexadecimal digits in `hex`, and an RFC 3339
        /// moment where `moments`, each to its shape.
        #[wasm_bindgen(constructor)]
        #[must_use]
        pub fn new(uuids: bool, hex: &[u32], moments: bool) -> Self {
            Self(redact::alike(uuids, hex, moments))
        }

        /// The pointers of the first difference of the JSON `taken` from the
        /// JSON `held`, as JSON, or `null`.
        ///
        /// # Errors
        ///
        /// An `Error` of kind `request` where either is no JSON it reads.
        pub fn difference(&self, held: &str, taken: &str) -> Result<String, JsValue> {
            redact::difference(&self.0, held, taken).map_err(thrown)
        }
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
    use wasm_bindgen::prelude::*;

    use super::thrown;
    use crate::statement;

    /// The name of the format `bytes` are in, if they are in one.
    #[wasm_bindgen]
    #[must_use]
    pub fn detect(bytes: &[u8]) -> Option<String> {
        statement::detected(bytes)
    }

    /// `{ "format", "statements", "checks" }`, as JSON.
    ///
    /// # Errors
    ///
    /// An `Error` of the reader's kind, or of kind `request`.
    #[wasm_bindgen(js_name = readStatements)]
    pub fn read_statements(bytes: &[u8], options: &str) -> Result<String, JsValue> {
        statement::statements(bytes, options).map_err(thrown)
    }
}

#[cfg(feature = "webhook")]
mod webhook {
    use std::future::Future;

    use jiff::Timestamp;
    use js_sys::{Date, Function, Promise, Reflect};
    use lunarlight_webhook::openid::IdToken as Checked;
    use lunarlight_webhook::{Refused, Seen as Port, SeenError, Verified as Engine};
    use send_wrapper::SendWrapper;
    use wasm_bindgen::prelude::*;
    use wasm_bindgen_futures::JsFuture;

    use super::thrown;
    use crate::{Failure, id_token, webhook};

    /// The names of the vendors in the catalogue, as JSON.
    #[wasm_bindgen]
    #[must_use]
    pub fn vendors() -> String {
        webhook::names()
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
    /// `body`, as a list of `[name, value]` in JSON.
    ///
    /// # Errors
    ///
    /// An `Error` of the kind of the refusal to sign, or of kind `request`.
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
    /// it states.
    ///
    /// # Errors
    ///
    /// An `Error` of the kind of the refusal, or of kind `request`.
    #[wasm_bindgen(js_name = checkIdToken)]
    pub fn check_id_token(request: &str) -> Result<IdToken, JsValue> {
        id_token::check(request).map(IdToken).map_err(thrown)
    }

    /// An ID token that was checked. What it says is asked for, and never
    /// shown.
    #[wasm_bindgen]
    pub struct IdToken(Checked);

    #[wasm_bindgen]
    impl IdToken {
        /// `{ "issuer", "subject", "proven" }`, as JSON.
        #[must_use]
        pub fn said(&self) -> String {
            id_token::said(&self.0)
        }

        /// Its claim `name` as text, where it carries one a pattern reads.
        #[must_use]
        pub fn claim(&self, name: &str) -> Option<String> {
            self.0.claim(name)
        }

        /// What was proven, which `once` accepts once.
        #[must_use]
        pub fn verified(&self) -> Verified {
            Verified(self.0.verified().clone())
        }
    }

    /// A delivery that is its vendor's.
    #[wasm_bindgen]
    pub struct Verified(Engine);

    #[wasm_bindgen]
    impl Verified {
        /// `{ "proof", "id", "until" }`, as JSON.
        #[must_use]
        pub fn proven(&self) -> String {
            webhook::proven(&self.0)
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
    pub fn once(verified: &Verified, seen: JsValue, until: String) -> Promise {
        let verified = verified.0.clone();
        wasm_bindgen_futures::future_to_promise(async move {
            let until = webhook::instant(&until).map_err(thrown)?;
            let store = Store(SendWrapper::new(seen));
            match verified.once(&store, until).await {
                Ok(kept) => Ok(Verified(kept).into()),
                // What the store said stays out of what is thrown: it is the
                // store's own words, and may name where it lives and how it
                // is logged in to.
                Err(Refused::Unkept { .. }) => Err(thrown(Failure::new(
                    "unkept",
                    "whether the delivery was accepted before could not be kept",
                ))),
                Err(refused) => Err(thrown(webhook::refusal(&refused))),
            }
        })
    }

    /// The host's store of the deliveries that were accepted.
    struct Store(SendWrapper<JsValue>);

    impl Port for Store {
        fn insert(
            &self,
            id: &str,
            until: Timestamp,
        ) -> impl Future<Output = Result<bool, SeenError>> + Send {
            let asked = ask(&self.0, id, until);
            // A Worker runs one thread, so the promise is awaited on the one
            // it was made on.
            SendWrapper::new(async move {
                let answer = JsFuture::from(asked.map_err(unkept)?)
                    .await
                    .map_err(unkept)?;
                // Only a store that says that a delivery is new makes it one.
                Ok(answer == JsValue::TRUE)
            })
        }
    }

    fn ask(seen: &JsValue, id: &str, until: Timestamp) -> Result<Promise, JsValue> {
        let insert: Function = Reflect::get(seen, &"insert".into())?.dyn_into()?;
        let until = Date::new(&until.to_string().into());
        let answer = insert.call2(seen, &id.into(), &until)?;
        Ok(Promise::resolve(&answer))
    }

    /// What the store threw is not kept: `once` says nothing of it.
    fn unkept(_: JsValue) -> SeenError {
        SeenError::new("the store did not answer")
    }
}
