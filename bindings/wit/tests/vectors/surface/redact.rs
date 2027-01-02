//! `redact`, over the component.

use serde_json::{Value, json};

use super::secret::{Secret, here};
use super::{Failure, Instant, failed, handed, typed, unsaid, whole, written};
use crate::caller::nightworksio::lunarlight::redact as wit;

impl From<wit::Failure> for Failure {
    fn from(failure: wit::Failure) -> Self {
        failed(&failure.kind, failure.message, |about| match about {
            Value::String(marker) => json!({ "marker": marker }),
            other => other,
        })
    }
}

/// The rules `rules` writes, or why the bridge refuses what no value of the
/// world's says.
fn ruled<'a>(rules: &str, secrets: &[&'a Secret]) -> Result<wit::Rules<'a>, Failure> {
    whole(rules, secrets).ok_or_else(|| {
        unsaid("redact.rules");
        let refused = lunarlight_bridge::redact::Redactor::new(rules, &here(secrets));
        refused.expect_err("rules the bridge takes are said")
    })
}

pub struct Redactor(pub(super) wit::Redactor);

impl Redactor {
    pub fn new(rules: &str, secrets: &[&Secret]) -> Result<Self, Failure> {
        Ok(Self(wit::Redactor::new(&ruled(rules, secrets)?)?))
    }

    pub fn text(&self, text: &str) -> String {
        let redacted = self.0.text(text).unwrap();
        // A batch of one is answered as the one.
        let batch = self.0.texts(&[text.to_owned()]).unwrap();
        assert_eq!(written(&batch), format!("[{}]", written(&redacted)));
        written(&redacted)
    }

    pub fn taken(&self, text: &str) -> Vec<Secret> {
        self.0.taken(text).into_iter().map(Secret::made).collect()
    }

    pub fn scan(&self, text: &str) -> String {
        written(&self.0.scan(text).unwrap())
    }

    pub fn left_out(&self) -> String {
        json!(self.0.left_out().unwrap()).to_string()
    }

    pub fn is_marker(&self, text: &str) -> bool {
        self.0.is_marker(text)
    }

    pub fn value(&self, value: &str) -> Result<String, Failure> {
        let redacted = self.0.value(value)?;
        let report: serde_json::Map<String, Value> = redacted
            .report
            .into_iter()
            .map(|(rule, times)| (rule, times.into()))
            .collect();
        // The value is as deep as the engine reads one, so its text is put in
        // place rather than read again.
        Ok(format!(
            "{{\"value\":{},\"report\":{}}}",
            redacted.value,
            json!(report)
        ))
    }

    pub fn stream(&self, longest_line: Option<usize>) -> Stream {
        Stream(
            self.0
                .stream(longest_line.map(|longest| u32::try_from(longest).unwrap())),
        )
    }
}

pub struct Stream(wit::Chunks);

impl Stream {
    pub fn push(&mut self, piece: &[u8]) -> Vec<u8> {
        self.0.push(piece)
    }

    pub fn finish(&mut self) -> Vec<u8> {
        self.0.finish()
    }

    pub fn report(&self) -> String {
        let report: std::collections::BTreeMap<_, _> =
            self.0.report().unwrap().into_iter().collect();
        json!(report).to_string()
    }
}

pub struct Gate(wit::Gate);

impl Gate {
    pub fn new(secrets: &[&Secret]) -> Result<Self, Failure> {
        let handles: Vec<_> = secrets.iter().map(|secret| secret.handle).collect();
        Ok(Self(wit::Gate::new(&handles)?))
    }

    pub fn finds(&self, text: &[u8]) -> bool {
        self.0.finds(text)
    }

    pub fn check(&self, text: &str) -> Result<String, Failure> {
        Ok(self.0.check(text)?)
    }

    pub fn redacted(&self, redactor: &Redactor, text: &str) -> Result<String, Failure> {
        Ok(self.0.redacted(&redactor.0, text)?)
    }
}

pub struct Alike(wit::Alike);

impl Alike {
    pub fn new(uuids: bool, hex: &[u32], moments: bool) -> Self {
        Self(wit::Alike::new(uuids, hex, moments))
    }

    pub fn difference(&self, held: &str, taken: &str) -> Result<String, Failure> {
        Ok(written(&self.0.difference(held, taken)?))
    }
}

pub struct Told(wit::Told);

impl Told {
    pub fn new() -> Self {
        Self(wit::Told::new())
    }

    pub fn set(&self, now: Option<Instant>) {
        let now = now.map(handed);
        self.0.set(now).unwrap();
        let told = self.0.now().map(|told| told.milliseconds);
        assert_eq!(told, now.map(|now| now.milliseconds));
    }
}

pub struct Learned(wit::Learned);

impl Learned {
    pub fn new(rules: &str, shortest: u32, secrets: &[&Secret]) -> Result<Self, Failure> {
        Ok(Self(wit::Learned::new(&ruled(rules, secrets)?, shortest)?))
    }

    pub fn told(&self, told: &Told) -> Result<Self, Failure> {
        Ok(Self(self.0.told(&told.0)?))
    }

    pub fn margin(&self, seconds: u64) -> Result<Self, Failure> {
        Ok(Self(self.0.margin(seconds)?))
    }

    pub fn retained(&self, seconds: u64) -> Result<Self, Failure> {
        Ok(Self(self.0.retained(seconds)?))
    }

    pub fn crowded_past(&self, many: u32) -> Result<Self, Failure> {
        Ok(Self(self.0.crowded_past(many)?))
    }

    pub fn spelled(&self) -> Result<Self, Failure> {
        Ok(Self(self.0.spelled()?))
    }

    pub fn keep(&self, secret: &Secret) -> Result<(), Failure> {
        Ok(self.0.keep(secret.handle)?)
    }

    pub fn keep_until(&self, secret: &Secret, expires: Instant) -> Result<(), Failure> {
        Ok(self.0.keep_until(secret.handle, handed(expires))?)
    }

    pub fn sent(&self, text: &str, secrets: &[&Secret]) -> Result<(), Failure> {
        let text: wit::HandedText<'_> = typed(text, secrets).unwrap();
        Ok(self.0.sent(&text)?)
    }

    pub fn many(&self) -> u32 {
        self.0.many()
    }

    pub fn crowded(&self) -> Option<u32> {
        self.0.crowded()
    }

    pub fn redactor(&self) -> Result<Redactor, Failure> {
        Ok(Redactor(self.0.redactor()?))
    }
}

pub fn standard() -> Result<String, Failure> {
    Ok(written(&wit::standard()?))
}

pub fn holds(keys: &str, name: &str) -> Result<bool, Failure> {
    let keys: wit::Keys = typed(keys, &[]).unwrap();
    Ok(wit::holds(&keys, name)?)
}

pub fn is_reference(name: &[u8]) -> bool {
    wit::is_reference(name)
}

pub fn spellings(value: &Secret, either_case: bool) -> Result<Vec<Secret>, Failure> {
    let spelled = wit::spellings(value.handle, either_case)?;
    Ok(spelled.into_iter().map(Secret::made).collect())
}
