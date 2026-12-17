//! What one signature covers: its components and its parameters, the base
//! they make of a message, and the fields they travel in.

use std::collections::HashSet;
use std::fmt::Write as _;

use jiff::Timestamp;
use lunarlight_clock::whole_second;
use lunarlight_http::structured::{Bare, InnerList, Item, Member, Parameters, write_dictionary};
use lunarlight_secret::Secret;

use super::{BaseError, Component, Message, SIGNATURE, SIGNATURE_INPUT};

/// The name of the base's last line, which holds the parameters.
const PARAMS: &str = "@signature-params";
/// When the signature was made.
const CREATED: &str = "created";
/// When the signature expires.
const EXPIRES: &str = "expires";
/// A value used once.
const NONCE: &str = "nonce";
/// The algorithm, as RFC 9421's registry names it.
const ALG: &str = "alg";
/// The key's id.
const KEYID: &str = "keyid";
/// What the signature is for, by which a receiver finds it among others.
const TAG: &str = "tag";

/// What one signature covers: the components of the message, in order, and
/// its parameters, in the order they are written.
///
/// The order of both is signed, so an input read from a message keeps them
/// as they were written, with any parameter this crate does not know.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Input {
    components: Vec<Component>,
    identifiers: Vec<Item>,
    parameters: Parameters,
}

impl Input {
    /// An input covering `components`, in order, with no parameter yet.
    #[must_use]
    pub fn new(components: impl IntoIterator<Item = Component>) -> Self {
        let components: Vec<Component> = components.into_iter().collect();
        let identifiers = components.iter().map(Component::identifier).collect();
        Self {
            components,
            identifiers,
            parameters: Parameters::new(),
        }
    }

    /// The input a `Signature-Input` member writes: its items, each a
    /// component, kept as it was written, and its parameters, in their
    /// order. Nothing where an item names a component this crate does not
    /// derive.
    #[must_use]
    pub fn from_inner_list(list: InnerList) -> Option<Self> {
        let components = list
            .items
            .iter()
            .map(Component::from_identifier)
            .collect::<Option<Vec<_>>>()?;
        Some(Self {
            components,
            identifiers: list.items,
            parameters: list.parameters,
        })
    }

    /// With the parameter `key` set to `value`: in its place where it is
    /// set, and after the others where it is not.
    #[must_use]
    pub fn with(mut self, key: &str, value: Bare) -> Self {
        match self.parameters.iter_mut().find(|(held, _)| held == key) {
            Some((_, held)) => *held = value,
            None => self.parameters.push((key.to_owned(), value)),
        }
        self
    }

    /// With `created`, when the signature is made: the whole second `at`
    /// is in.
    #[must_use]
    pub fn with_created(self, at: Timestamp) -> Self {
        self.with(CREATED, Bare::Integer(whole_second(at)))
    }

    /// With `expires`, after which the signature is not to be accepted: the
    /// whole second `at` is in.
    #[must_use]
    pub fn with_expires(self, at: Timestamp) -> Self {
        self.with(EXPIRES, Bare::Integer(whole_second(at)))
    }

    /// With `nonce`, a value never used twice, by which a receiver refuses
    /// a replay.
    #[must_use]
    pub fn with_nonce(self, nonce: &str) -> Self {
        self.with(NONCE, Bare::String(nonce.to_owned()))
    }

    /// With `alg`, the algorithm as RFC 9421 names it, such as `ed25519`.
    #[must_use]
    pub fn with_alg(self, alg: &str) -> Self {
        self.with(ALG, Bare::String(alg.to_owned()))
    }

    /// With `keyid`, the key's id.
    #[must_use]
    pub fn with_keyid(self, keyid: &str) -> Self {
        self.with(KEYID, Bare::String(keyid.to_owned()))
    }

    /// With `tag`, what the signature is for.
    #[must_use]
    pub fn with_tag(self, tag: &str) -> Self {
        self.with(TAG, Bare::String(tag.to_owned()))
    }

    /// The components covered, in order.
    #[must_use]
    pub fn components(&self) -> &[Component] {
        &self.components
    }

    /// Every parameter, in the order it is written.
    #[must_use]
    pub fn parameters(&self) -> &[(String, Bare)] {
        &self.parameters
    }

    /// When the signature was made, where it says and that is a time.
    #[must_use]
    pub fn created(&self) -> Option<Timestamp> {
        self.time(CREATED)
    }

    /// When the signature expires, where it says and that is a time.
    #[must_use]
    pub fn expires(&self) -> Option<Timestamp> {
        self.time(EXPIRES)
    }

    /// The nonce, where it carries one.
    #[must_use]
    pub fn nonce(&self) -> Option<&str> {
        self.text(NONCE)
    }

    /// The algorithm, where it names one.
    #[must_use]
    pub fn alg(&self) -> Option<&str> {
        self.text(ALG)
    }

    /// The key's id, where it names one.
    #[must_use]
    pub fn keyid(&self) -> Option<&str> {
        self.text(KEYID)
    }

    /// The tag, where it carries one.
    #[must_use]
    pub fn tag(&self) -> Option<&str> {
        self.text(TAG)
    }

    fn parameter(&self, key: &str) -> Option<&Bare> {
        self.parameters
            .iter()
            .find(|(held, _)| held == key)
            .map(|(_, value)| value)
    }

    fn text(&self, key: &str) -> Option<&str> {
        match self.parameter(key)? {
            Bare::String(text) => Some(text),
            _ => None,
        }
    }

    fn time(&self, key: &str) -> Option<Timestamp> {
        match self.parameter(key)? {
            Bare::Integer(seconds) => Timestamp::from_second(*seconds).ok(),
            _ => None,
        }
    }

    /// Whether every parameter RFC 9421 defines is of its type: the times
    /// integers that are times, the rest strings.
    pub(crate) fn typed(&self) -> bool {
        self.parameters.iter().all(|(key, value)| match key.as_str() {
            CREATED | EXPIRES => matches!(value, Bare::Integer(seconds) if Timestamp::from_second(*seconds).is_ok()),
            NONCE | ALG | KEYID | TAG => matches!(value, Bare::String(_)),
            _ => true,
        })
    }

    /// The value of the base's last line, `@signature-params`: the
    /// components and the parameters as an inner list.
    ///
    /// # Errors
    ///
    /// A parameter is not one a structured field can write.
    pub fn params(&self) -> Result<String, BaseError> {
        InnerList {
            items: self.identifiers.clone(),
            parameters: self.parameters.clone(),
        }
        .write()
        .map_err(|_| BaseError::Unwritable)
    }

    /// The signature base of `message`: the bytes the key signs, a line
    /// for each component and the parameters last.
    ///
    /// # Errors
    ///
    /// A component is covered twice, the message lacks one, its target
    /// cannot be read, a value holds a line break, or a parameter cannot
    /// be written.
    pub fn base(&self, message: &Message<'_>) -> Result<Secret<Vec<u8>>, BaseError> {
        let mut seen = HashSet::new();
        if let Some(repeated) = self
            .components
            .iter()
            .find(|component| !seen.insert(*component))
        {
            return Err(BaseError::Repeated {
                component: repeated.name().to_owned(),
            });
        }
        let mut base = String::new();
        for (component, identifier) in self.components.iter().zip(&self.identifiers) {
            let written = identifier.write().map_err(|_| BaseError::Unwritable)?;
            let value = component.value(message)?;
            let _ = writeln!(base, "{written}: {}", value.expose().as_str());
        }
        let _ = write!(base, "\"{PARAMS}\": {}", self.params()?);
        Ok(Secret::new(base.into_bytes()))
    }

    /// The two fields `signature`, made over this input, travels in under
    /// `label`: `Signature-Input` and `Signature`, each a dictionary of
    /// one member. A message with several signatures sends a line of each
    /// field for each.
    ///
    /// # Errors
    ///
    /// The label is not a key a structured field can write, or a parameter
    /// cannot be written.
    pub fn fields(
        &self,
        label: &str,
        signature: &[u8],
    ) -> Result<[(&'static str, String); 2], BaseError> {
        let member = |value: Member| {
            write_dictionary(&vec![(label.to_owned(), value)]).map_err(|_| BaseError::Unwritable)
        };
        let input = member(Member::InnerList(InnerList {
            items: self.identifiers.clone(),
            parameters: self.parameters.clone(),
        }))?;
        let signature = member(Member::Item(Item::new(Bare::Bytes(signature.to_vec()))))?;
        Ok([(SIGNATURE_INPUT, input), (SIGNATURE, signature)])
    }
}

#[cfg(test)]
mod tests;
