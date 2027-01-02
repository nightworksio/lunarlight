//! A signature a message carries, found by its label or its tag, and what
//! a receiver demands of it.

use std::borrow::Cow;

use jiff::{SignedDuration, Timestamp};
use lunarlight_http::Headers;
use lunarlight_http::structured::{Bare, Item, Member, parse_dictionary};
use lunarlight_secret::Secret;

use crate::messages;

use super::{BaseError, Component, Input, Message, SIGNATURE, SIGNATURE_INPUT};

/// Which of the signatures a message carries a receiver checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick<'a> {
    /// The one under this label, which the receiver and the sender agreed
    /// on.
    Label(&'a str),
    /// The first whose `tag` parameter is this, as an application tags the
    /// signatures it makes.
    Tag(&'a str),
}

/// A signature a message carries: its label, what it covers, and its bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Presented {
    label: String,
    input: Input,
    signature: Vec<u8>,
}

impl Presented {
    /// The signature `pick` names among those `headers` carry, each of the
    /// two fields read only where it holds at most `most` bytes, all its
    /// lines joined.
    ///
    /// # Errors
    ///
    /// The message carries no such signature, a field is too long or no
    /// dictionary, the signature's input names a component this crate does
    /// not derive or a parameter of the wrong type, or no bytes travel
    /// under its label.
    pub fn find(headers: &Headers, pick: Pick<'_>, most: usize) -> Result<Self, CheckError> {
        let inputs = dictionary(headers, SIGNATURE_INPUT, most)?;
        let (label, list) = inputs
            .into_iter()
            .find_map(|(label, member)| match member {
                Member::InnerList(list) => {
                    let picked = match pick {
                        Pick::Label(wanted) => label == wanted,
                        Pick::Tag(wanted) => {
                            list.parameter("tag") == Some(&Bare::String(wanted.to_owned()))
                        }
                    };
                    picked.then_some((label, list))
                }
                Member::Item(_) => None,
            })
            .ok_or(CheckError::Unsigned)?;
        let input = Input::from_inner_list(list).ok_or(CheckError::Component)?;
        if !input.typed() {
            return Err(CheckError::Parameter);
        }
        let signature = dictionary(headers, SIGNATURE, most)?
            .into_iter()
            .find_map(|(held, member)| match member {
                Member::Item(Item {
                    bare: Bare::Bytes(bytes),
                    ..
                }) if held == label => Some(bytes),
                _ => None,
            })
            .ok_or(CheckError::NoSignature)?;
        Ok(Self {
            label,
            input,
            signature,
        })
    }

    /// The label it travels under.
    #[must_use]
    pub fn label(&self) -> &str {
        &self.label
    }

    /// What it covers.
    #[must_use]
    pub const fn input(&self) -> &Input {
        &self.input
    }

    /// Its bytes, to be checked over [`base`](Self::base).
    ///
    /// They are no name of the message: a second ECDSA signature that holds
    /// is made of the first by whoever sees it. Nor is the label, which
    /// nothing signs. A receiver that knows a message it has seen goes by
    /// the nonce it demanded of it, or by the base, once it is verified.
    #[must_use]
    pub fn signature(&self) -> &[u8] {
        &self.signature
    }

    /// The signature base of `message` it must be the signature of, built
    /// from its input as it was written.
    ///
    /// # Errors
    ///
    /// As [`Input::base`].
    pub fn base(&self, message: &Message<'_>) -> Result<Secret<Vec<u8>>, BaseError> {
        self.input.base(message)
    }

    /// The signature as it meets `demands` at `now`, which alone can be
    /// [verified](Met::verify): it covers every component they name,
    /// carries what they ask for, and is live now, within the skew, for no
    /// longer than they allow.
    ///
    /// A signature checked before it meets what is demanded of it may hold
    /// for a message it was never meant for, or for one long gone, so the
    /// crate checks it through what this answers and no other way.
    ///
    /// # Errors
    ///
    /// The first demand it fails.
    pub fn meets(&self, demands: &Demands<'_>, now: Timestamp) -> Result<Met<'_>, CheckError> {
        let input = &self.input;
        if let Some(left_out) = demands
            .components
            .iter()
            .find(|component| !input.components().contains(component))
        {
            return Err(CheckError::Uncovered {
                component: left_out.name().to_owned(),
            });
        }
        if let (Some(wanted), Some(named)) = (demands.alg, input.alg())
            && wanted != named
        {
            return Err(CheckError::Algorithm);
        }
        if demands.nonce && input.nonce().is_none() {
            return Err(CheckError::Unnonced);
        }
        let created = input.created();
        let expires = input.expires();
        if demands.created && created.is_none() {
            return Err(CheckError::Undated);
        }
        if demands.expires && expires.is_none() {
            return Err(CheckError::Unexpiring);
        }
        if created.is_some_and(|created| created > now.saturating_add(demands.skew).unwrap_or(now))
        {
            return Err(CheckError::Early);
        }
        if expires.is_some_and(|expires| expires < now.saturating_sub(demands.skew).unwrap_or(now))
        {
            return Err(CheckError::Expired);
        }
        if let (Some(longest), Some(created)) = (demands.longest, created) {
            // A lifetime is measured on the sender's clock alone; an age
            // against the receiver's, so the skew is allowed for.
            let lived = match expires {
                Some(expires) => expires.duration_since(created),
                None => now.duration_since(created).saturating_sub(demands.skew),
            };
            if lived > longest {
                return Err(CheckError::Lasting);
            }
        }
        Ok(Met {
            presented: Cow::Borrowed(self),
        })
    }
}

/// A signature that meets what its receiver demands of it, still to be
/// [verified](Met::verify).
///
/// Only [`Presented::meets`] makes one, so a signature is checked only
/// once it covers what its receiver demands and is live.
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use = "a signature that meets its demands is verified before it is trusted"]
pub struct Met<'a> {
    presented: Cow<'a, Presented>,
}

impl Met<'_> {
    /// The signature that meets the demands.
    #[must_use]
    pub fn presented(&self) -> &Presented {
        &self.presented
    }

    /// The same, holding its own signature, for a receiver that verifies
    /// it after the message it came with is gone.
    pub fn into_owned(self) -> Met<'static> {
        Met {
            presented: Cow::Owned(self.presented.into_owned()),
        }
    }
}

/// The value of the field `name` in `headers`, every line joined, read as a
/// dictionary where it holds at most `most` bytes.
fn dictionary(
    headers: &Headers,
    name: &'static str,
    most: usize,
) -> Result<Vec<(String, Member)>, CheckError> {
    let mut joined = String::new();
    for line in headers.all(name) {
        let line = line.expose();
        let separator = if joined.is_empty() { "" } else { ", " };
        if joined
            .len()
            .saturating_add(separator.len())
            .saturating_add(line.len())
            > most
        {
            return Err(CheckError::TooLong { field: name, most });
        }
        joined.push_str(separator);
        joined.push_str(&line);
    }
    if joined.is_empty() {
        return Err(CheckError::Unsigned);
    }
    parse_dictionary(&joined).map_err(|_| CheckError::Malformed { field: name })
}

/// What a receiver demands of a signature.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Demands<'a> {
    /// The components it must cover.
    pub components: &'a [Component],
    /// The algorithm the receiver's key is for, as RFC 9421 names it. A
    /// signature that names another is refused; one that names none is
    /// checked with the key as it is.
    pub alg: Option<&'a str>,
    /// Whether it must carry a nonce, for a request that changes anything.
    pub nonce: bool,
    /// Whether it must say when it was made.
    pub created: bool,
    /// Whether it must say when it expires.
    pub expires: bool,
    /// How far the sender's clock and the receiver's may differ: how long
    /// its creation may lie ahead of now, and its expiry behind.
    pub skew: SignedDuration,
    /// The longest it may live: from its creation to its expiry, or, where
    /// it names no expiry, to now, less the skew. `None` lets a signature
    /// live for ever, which a receiver names itself: a captured request
    /// then replays at any later time.
    pub longest: Option<SignedDuration>,
}

impl<'a> Demands<'a> {
    /// That it covers `components`, says when it was made, within a minute
    /// of skew, and lives for five minutes at most. A minute covers clocks
    /// kept by NTP and the time a message takes on its way; five minutes
    /// is what `cavage` allows too, so a request caught on the way cannot
    /// be sent again later.
    #[must_use]
    pub const fn new(components: &'a [Component]) -> Self {
        Self {
            components,
            alg: None,
            nonce: false,
            created: true,
            expires: false,
            skew: SignedDuration::from_mins(1),
            longest: Some(SignedDuration::from_mins(5)),
        }
    }
}

/// Why a signature shown with a message is refused before, or instead of,
/// its bytes being checked.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum CheckError {
    /// The message carries no signature the receiver picked.
    Unsigned,
    /// A signature field is longer than the receiver reads.
    TooLong {
        /// The field.
        field: &'static str,
        /// The most bytes read.
        most: usize,
    },
    /// A signature field is not a dictionary.
    Malformed {
        /// The field.
        field: &'static str,
    },
    /// The signature covers a component this crate does not derive, or
    /// names one as no component is named.
    Component,
    /// A parameter RFC 9421 defines is not of its type.
    Parameter,
    /// No bytes travel under the signature's label.
    NoSignature,
    /// The signature names another algorithm than the receiver's key is
    /// for.
    Algorithm,
    /// The signature leaves out a component the receiver demands.
    Uncovered {
        /// The component's name.
        component: String,
    },
    /// The signature carries no nonce where the receiver demands one.
    Unnonced,
    /// The signature does not say when it was made.
    Undated,
    /// The signature does not say when it expires.
    Unexpiring,
    /// The signature was made later than now, past the skew.
    Early,
    /// The signature has expired.
    Expired,
    /// The signature lives longer than the receiver allows.
    Lasting,
}

impl CheckError {
    /// The reason's kind, in `snake_case`, as a vector expects it.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Unsigned => "unsigned",
            Self::TooLong { .. } => "too_long",
            Self::Malformed { .. } => "malformed",
            Self::Component => "component",
            Self::Parameter => "parameter",
            Self::NoSignature => "no_signature",
            Self::Algorithm => "algorithm",
            Self::Uncovered { .. } => "uncovered",
            Self::Unnonced => "unnonced",
            Self::Undated => "undated",
            Self::Unexpiring => "unexpiring",
            Self::Early => "early",
            Self::Expired => "expired",
            Self::Lasting => "lasting",
        }
    }
}

impl CheckError {
    fn message(&self) -> lunarlight_said::Message<'_> {
        match self {
            Self::Unsigned => messages::shown_unsigned(),
            Self::TooLong { field, most } => messages::shown_too_long(field, *most),
            Self::Malformed { field } => messages::shown_malformed(field),
            Self::Component => messages::shown_component(),
            Self::Parameter => messages::shown_parameter(),
            Self::NoSignature => messages::shown_no_signature(),
            Self::Algorithm => messages::shown_algorithm(),
            Self::Uncovered { component } => messages::refused_uncovered(component),
            Self::Unnonced => messages::shown_unnonced(),
            Self::Undated => messages::shown_undated(),
            Self::Unexpiring => messages::shown_unexpiring(),
            Self::Early => messages::refused_early(),
            Self::Expired => messages::refused_expired(),
            Self::Lasting => messages::shown_lasting(),
        }
    }
}

lunarlight_said::says!(CheckError);

impl std::error::Error for CheckError {}

#[cfg(test)]
mod tests;
