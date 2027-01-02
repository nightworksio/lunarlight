//! The redactor and what is beside it.

use std::cell::RefCell;

use lunarlight_bridge::{Failure as Failed, redact};
use serde_json::Value;

use crate::Component;
use crate::bindings::exports::nightworksio::lunarlight::redact::{
    Chunks, Failure, Gate, Guest, GuestAlike, GuestChunks, GuestGate, GuestLearned, GuestRedactor,
    GuestTold, HandedText, Keys, Learned, Redacted, RedactedValue, Redactor, RedactorBorrow,
    Refusal, Report, Rules, Shape, Sighting, Spelling, ToldBorrow,
};
use crate::bindings::exports::nightworksio::lunarlight::secret::{Secret, SecretBorrow};
use crate::bindings::exports::nightworksio::lunarlight::time::Instant;
use crate::crossing::{self, Request, answered, counted, handle, kind, length, listed, quiet};
use crate::secret::Held;

/// What the failure is about, as its case holds it: the marker, or the name
/// of a shape and the reason.
pub(crate) fn about(failure: &Failed) -> Option<Value> {
    let detail = &failure.detail;
    let marker = detail.get("marker").cloned();
    marker.or_else(|| detail.contains_key("reason").then(|| detail.clone().into()))
}

impl From<Failed> for Failure {
    fn from(failure: Failed) -> Self {
        Self {
            kind: kind(&failure, about(&failure), Refusal::Other),
            said: crate::said::of(&failure),
            message: failure.message,
        }
    }
}

/// The name of `spelling`, as the bridge takes it.
const fn name(spelling: Spelling) -> &'static str {
    match spelling {
        Spelling::Written => "written",
        Spelling::Base64 => "base64",
        Spelling::Base64Unpadded => "base64_unpadded",
        Spelling::Base64url => "base64url",
        Spelling::Base64urlUnpadded => "base64url_unpadded",
    }
}

/// What was removed, by the rule that did.
///
/// # Errors
///
/// As [`answered`].
fn report(written: &str) -> Result<Report, Failed> {
    use std::collections::BTreeMap;
    let counts: BTreeMap<String, u64> = answered(written)?;
    Ok(counts.into_iter().collect())
}

/// A redactor.
pub struct Ruled(pub(crate) redact::Redactor);

impl GuestRedactor for Ruled {
    fn new(rules: Rules<'_>) -> Result<Redactor, Failure> {
        let request = Request::of(&rules)?;
        let redactor = redact::Redactor::new(&request.text(), &request.secrets())?;
        Ok(Redactor::new(Self(redactor)))
    }

    fn text(&self, text: String) -> Result<Redacted, Failure> {
        // Nothing of the text is handed on where the answer cannot be read.
        Ok(answered(&self.0.text(&text))?)
    }

    fn texts(&self, texts: Vec<String>) -> Result<Vec<Redacted>, Failure> {
        Ok(answered(&self.0.texts(&listed(&texts))?)?)
    }

    fn taken(&self, text: String) -> Vec<Secret> {
        self.0.taken(&text).into_iter().map(handle).collect()
    }

    fn scan(&self, text: String) -> Result<Vec<Sighting>, Failure> {
        Ok(answered(&self.0.scan(&text))?)
    }

    fn left_out(&self) -> Result<Vec<Option<String>>, Failure> {
        Ok(answered(&self.0.left_out())?)
    }

    fn is_marker(&self, text: String) -> bool {
        self.0.is_marker(&text)
    }

    fn value(&self, value: String) -> Result<RedactedValue, Failure> {
        Ok(answered(&self.0.value(&value)?)?)
    }

    fn stream(&self, longest_line: Option<u32>) -> Chunks {
        let stream = self.0.stream(longest_line.map(length));
        Chunks::new(Streamed(RefCell::new(stream)))
    }
}

/// A stream being scrubbed.
pub struct Streamed(RefCell<redact::Stream>);

impl GuestChunks for Streamed {
    fn push(&self, piece: Vec<u8>) -> Vec<u8> {
        self.0.borrow_mut().push(&piece)
    }

    fn finish(&self) -> Vec<u8> {
        self.0.borrow_mut().finish()
    }

    fn report(&self) -> Result<Report, Failure> {
        Ok(report(&self.0.borrow().report())?)
    }
}

/// A gate.
pub struct Gated(redact::Gate);

impl GuestGate for Gated {
    fn new(secrets: Vec<SecretBorrow<'_>>) -> Result<Gate, Failure> {
        let request = Request::of(&secrets)?;
        Ok(Gate::new(Self(redact::Gate::new(&request.secrets())?)))
    }

    fn finds(&self, text: Vec<u8>) -> bool {
        self.0.finds(&text)
    }

    fn check(&self, text: String) -> Result<String, Failure> {
        Ok(self.0.check(&text)?)
    }

    fn redacted(&self, redactor: RedactorBorrow<'_>, text: String) -> Result<String, Failure> {
        Ok(self.0.redacted(&redactor.get::<Ruled>().0, &text)?)
    }
}

/// What two values are compared by.
pub struct Compared(redact::Alike);

impl GuestAlike for Compared {
    fn new(uuids: bool, hex: Vec<u32>, moments: bool) -> Self {
        quiet();
        Self(redact::Alike::new(uuids, &hex, moments))
    }

    fn difference(&self, held: String, taken: String) -> Result<Option<Vec<String>>, Failure> {
        Ok(answered(&self.0.difference(&held, &taken)?)?)
    }
}

/// A clock the host tells the time.
pub struct Clock(pub(crate) redact::Told);

impl GuestTold for Clock {
    fn new() -> Self {
        quiet();
        Self(redact::Told::new())
    }

    fn set(&self, now: Option<Instant>) -> Result<(), Failure> {
        // Told none first, so that none is told where this one is refused.
        self.0.set(None);
        self.0.set(now.map(crossing::instant).transpose()?);
        Ok(())
    }

    fn now(&self) -> Option<Instant> {
        self.0.now().map(crossing::answered_instant)
    }
}

/// Values learned.
pub struct Kept(redact::Learned);

/// `learned` as a handle.
fn learned(learned: redact::Learned) -> Learned {
    Learned::new(Kept(learned))
}

impl GuestLearned for Kept {
    fn new(rules: Rules<'_>, shortest: u32) -> Result<Learned, Failure> {
        let request = Request::of(&rules)?;
        let made = redact::Learned::new(&request.text(), shortest, &request.secrets())?;
        Ok(learned(made))
    }

    fn told(&self, told: ToldBorrow<'_>) -> Result<Learned, Failure> {
        Ok(learned(self.0.told(&told.get::<Clock>().0)?))
    }

    fn margin(&self, seconds: u64) -> Result<Learned, Failure> {
        Ok(learned(self.0.margin(seconds)?))
    }

    fn retained(&self, seconds: u64) -> Result<Learned, Failure> {
        Ok(learned(self.0.retained(seconds)?))
    }

    fn crowded_past(&self, many: u32) -> Result<Learned, Failure> {
        Ok(learned(self.0.crowded_past(many)?))
    }

    fn spelled(&self) -> Result<Learned, Failure> {
        Ok(learned(self.0.spelled()?))
    }

    fn keep(&self, secret: SecretBorrow<'_>) -> Result<(), Failure> {
        Ok(self.0.keep(&secret.get::<Held>().0)?)
    }

    fn keep_until(&self, secret: SecretBorrow<'_>, expires: Instant) -> Result<(), Failure> {
        let expires = crossing::instant(expires)?;
        Ok(self.0.keep_until(&secret.get::<Held>().0, expires)?)
    }

    fn sent(&self, text: HandedText<'_>) -> Result<(), Failure> {
        let request = Request::of(&text)?;
        Ok(self.0.sent(&request.text(), &request.secrets())?)
    }

    fn many(&self) -> u32 {
        counted(self.0.many())
    }

    fn crowded(&self) -> Option<u32> {
        self.0.crowded().map(counted)
    }

    fn redactor(&self) -> Result<Redactor, Failure> {
        Ok(Redactor::new(Ruled(self.0.redactor()?)))
    }

    fn gate(&self) -> Result<Gate, Failure> {
        Ok(Gate::new(Gated(self.0.gate()?)))
    }
}

impl Guest for Component {
    type Alike = Compared;
    type Chunks = Streamed;
    type Gate = Gated;
    type Learned = Kept;
    type Redactor = Ruled;
    type Told = Clock;

    fn standard() -> Result<Vec<String>, Failure> {
        quiet();
        Ok(answered(&redact::standard()?)?)
    }

    fn check_shape(shape: Shape) -> Result<(), Failure> {
        Ok(redact::check_shape(&Request::of(&shape)?.text())?)
    }

    fn holds(keys: Keys, name: String) -> Result<bool, Failure> {
        Ok(redact::holds(&Request::of(&keys)?.text(), &name)?)
    }

    fn is_reference(name: Vec<u8>) -> bool {
        quiet();
        redact::is_reference(&name)
    }

    fn spelled(spelling: Spelling, value: SecretBorrow<'_>) -> Result<Secret, Failure> {
        quiet();
        let value = &value.get::<Held>().0;
        Ok(handle(redact::spelled(name(spelling), value)?))
    }

    fn spellings(value: SecretBorrow<'_>, either_case: bool) -> Result<Vec<Secret>, Failure> {
        quiet();
        let value = &value.get::<Held>().0;
        let spelled = redact::spellings(value, either_case)?;
        Ok(spelled.into_iter().map(handle).collect())
    }
}
