//! What an access token says, once what checked it took it: who it is of,
//! what it may do, and until when.

use std::fmt;
use std::time::Duration;

use jiff::Timestamp;
use lunarlight_clock::{whole_second, whole_seconds};
use lunarlight_json::{Node, Value};
use lunarlight_secret::REDACTED;

use crate::answer::{member, strings, text};
use crate::error::{Error, Reason};
use crate::refused::AccessTokenError;
use crate::token_form::TokenForm;

/// An access token that was checked, and what it says.
///
/// [`AccessTokens`](crate::AccessTokens) answers one for a JWT (RFC 9068),
/// and [`Introspector`](crate::Introspector) one for a token its issuer was
/// asked about (RFC 7662), so an API reads either the same way. A JWT always
/// says who issued it, whom it is about, the client it was given to, its id
/// and its times; an introspected one says what its issuer answered. Where
/// the issuer's [`TokenForm`] has a claim in another place than RFC 9068
/// does, it is read there.
///
/// It does not hold the token. What it says is often personal, so its
/// `Debug` shows who issued it, for whom, the client and the scopes, and
/// neither whom it is about nor any other claim.
#[derive(Clone, PartialEq, Eq)]
pub struct AccessToken {
    issuer: Option<String>,
    audiences: Vec<String>,
    subject: Option<String>,
    client: Option<String>,
    id: Option<String>,
    issued: Option<Timestamp>,
    begins: Option<Timestamp>,
    expires: Option<Timestamp>,
    scopes: Vec<String>,
    roles: Vec<String>,
    groups: Vec<String>,
    entitlements: Vec<String>,
    texts: Vec<(String, String)>,
}

impl AccessToken {
    /// What `root`, a token's claims or an introspection's answer, says,
    /// each thing where `form` has it. The two name what they share alike
    /// (RFC 7662, section 2.2).
    ///
    /// # Errors
    ///
    /// [`Reason::Malformed`] where a member read here is not of its type.
    pub(crate) fn read(root: &Node<'_>, form: &TokenForm) -> Result<Self, Error> {
        let owned = |name: &str| -> Result<Option<String>, Error> {
            Ok(text(root, name)?.map(str::to_owned))
        };
        let texts = root
            .children()
            .filter_map(|claim| Some((claim.name().to_owned(), claim.as_str()?.to_owned())))
            .collect();
        Ok(Self {
            issuer: owned("iss")?,
            audiences: audiences(root)?,
            subject: owned("sub")?,
            client: owned(form.client())?,
            id: form.id().map(owned).transpose()?.flatten(),
            issued: instant(root, "iat")?,
            begins: instant(root, "nbf")?,
            expires: instant(root, "exp")?,
            scopes: scopes(root, form)?,
            roles: roles(root, form.roles())?,
            groups: rights(root, "groups")?,
            entitlements: rights(root, "entitlements")?,
            texts,
        })
    }

    /// Whether it says all a JWT access token has to: its issuer, its
    /// subject, its client and its id, none of them empty, and when it was
    /// issued and expires (RFC 9068, section 2.2); and its id only where
    /// `form` has one.
    pub(crate) fn is_whole(&self, form: &TokenForm) -> bool {
        let said = |one: &Option<String>| one.as_deref().is_some_and(|said| !said.is_empty());
        [&self.issuer, &self.subject, &self.client]
            .into_iter()
            .all(said)
            && (form.id().is_none() || said(&self.id))
            && self.issued.is_some()
            && self.expires.is_some()
    }

    /// Whether it is meant for one of `ours`.
    pub(crate) fn is_for(&self, ours: &[String]) -> bool {
        self.audiences
            .iter()
            .any(|audience| ours.contains(audience))
    }

    /// That it holds at `now`, with `leeway` either side for a clock that
    /// is off: each time it states is asked, in whole seconds.
    ///
    /// # Errors
    ///
    /// [`AccessTokenError::Expired`] from its expiry on, and [`AccessTokenError::NotYet`]
    /// before it begins or was issued.
    pub(crate) fn timely(&self, now: Timestamp, leeway: Duration) -> Result<(), AccessTokenError> {
        let now = whole_second(now);
        let leeway = whole_seconds(leeway);
        if self
            .expires
            .is_some_and(|ends| now >= whole_second(ends).saturating_add(leeway))
        {
            return Err(AccessTokenError::Expired);
        }
        let latest = now.saturating_add(leeway);
        if [self.begins, self.issued]
            .into_iter()
            .flatten()
            .any(|from| whole_second(from) > latest)
        {
            return Err(AccessTokenError::NotYet);
        }
        Ok(())
    }

    /// Who issued it, its `iss`, where it says.
    #[must_use]
    pub fn issuer(&self) -> Option<&str> {
        self.issuer.as_deref()
    }

    /// Whom it is for, its `aud`: every audience it names, this API's own
    /// among them where one was asked for.
    #[must_use]
    pub fn audiences(&self) -> &[String] {
        &self.audiences
    }

    /// Whom it is about, its `sub`: a person, unique within its issuer, or
    /// the client itself where no person took part (RFC 9068, section 2.2).
    #[must_use]
    pub fn subject(&self) -> Option<&str> {
        self.subject.as_deref()
    }

    /// The client it was given to, its `client_id`, or what stands for it in
    /// the issuer's [`TokenForm`].
    #[must_use]
    pub fn client_id(&self) -> Option<&str> {
        self.client.as_deref()
    }

    /// Its own id, its `jti`, for a record of what was done with it, or what
    /// stands for it in the issuer's [`TokenForm`], and none where a token
    /// of that form has none.
    #[must_use]
    pub fn id(&self) -> Option<&str> {
        self.id.as_deref()
    }

    /// When it was issued, its `iat`.
    #[must_use]
    pub const fn issued(&self) -> Option<Timestamp> {
        self.issued
    }

    /// When it expires, its `exp`, without the leeway it was checked with.
    #[must_use]
    pub const fn expires(&self) -> Option<Timestamp> {
        self.expires
    }

    /// The scopes it was granted, its `scope` cut at each space, or what
    /// stands for it in the issuer's [`TokenForm`].
    #[must_use]
    pub fn scopes(&self) -> &[String] {
        &self.scopes
    }

    /// The roles of whom it is about, its `roles` (RFC 9068, section
    /// 2.2.3.1): each a text, or the `value` of an item written as RFC 7643
    /// writes one.
    #[must_use]
    pub fn roles(&self) -> &[String] {
        &self.roles
    }

    /// The groups whom it is about is in, its `groups`, read as
    /// [`roles`](Self::roles) are.
    #[must_use]
    pub fn groups(&self) -> &[String] {
        &self.groups
    }

    /// What whom it is about is entitled to, its `entitlements`, read as
    /// [`roles`](Self::roles) are.
    #[must_use]
    pub fn entitlements(&self) -> &[String] {
        &self.entitlements
    }

    /// Its claim `name` where that is a text, such as `acr` or one the
    /// issuer defines, and none where it is anything else.
    #[must_use]
    pub fn claim(&self, name: &str) -> Option<&str> {
        self.texts
            .iter()
            .find(|(named, _)| named == name)
            .map(|(_, said)| said.as_str())
    }

    /// That it was granted every one of `scopes`: what a route asks of the
    /// token it is called with.
    ///
    /// # Errors
    ///
    /// [`AccessTokenError::Scope`] where it lacks one.
    pub fn granted(&self, scopes: &[&str]) -> Result<(), AccessTokenError> {
        let has = |scope: &&str| self.scopes.iter().any(|granted| granted == scope);
        if scopes.iter().all(has) {
            Ok(())
        } else {
            Err(AccessTokenError::Scope)
        }
    }
}

/// Shows whose it is and what it may do, and nothing of a person.
impl fmt::Debug for AccessToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AccessToken")
            .field("issuer", &self.issuer)
            .field("audiences", &self.audiences)
            .field("client_id", &self.client)
            .field("scopes", &self.scopes)
            .field("expires", &self.expires)
            .field("subject", &format_args!("{REDACTED}"))
            .finish_non_exhaustive()
    }
}

/// That `root` binds the token to no key: a token with a `cnf` is good only
/// with the proof of a key (RFC 7800, section 3.1), which a bearer does not
/// give, and nothing here checks one.
///
/// # Errors
///
/// [`AccessTokenError::Bound`] where it has one, whatever it holds.
pub(crate) fn unbound(root: &Node<'_>) -> Result<(), AccessTokenError> {
    match member(root, "cnf") {
        None => Ok(()),
        Some(_) => Err(AccessTokenError::Bound),
    }
}

/// The `aud` of `root`: one text, or a list of them (RFC 7519, section
/// 4.1.3), and none where it has none.
fn audiences(root: &Node<'_>) -> Result<Vec<String>, Error> {
    let Some(node) = member(root, "aud") else {
        return Ok(Vec::new());
    };
    match node.as_str() {
        Some(one) => Ok(vec![one.to_owned()]),
        None => strings(&node),
    }
}

/// The time the member `name` of `root` says, where it has one: a number of
/// seconds since 1970 (RFC 7519, section 2), whose fraction is passed over.
///
/// # Errors
///
/// [`Reason::Malformed`] where it is no such number: a text, one below zero
/// or written with an exponent, or one past the last second a time may be.
pub(crate) fn instant(root: &Node<'_>, name: &str) -> Result<Option<Timestamp>, Error> {
    let Some(node) = member(root, name) else {
        return Ok(None);
    };
    let second = match node.value() {
        Value::Number(written) => {
            let (whole, fraction) = written.split_once('.').unwrap_or((written, ""));
            [whole, fraction]
                .into_iter()
                .all(|digits| digits.bytes().all(|byte| byte.is_ascii_digit()))
                .then_some(whole)
        }
        _ => None,
    };
    second
        .and_then(|digits| digits.parse().ok())
        .and_then(|second| Timestamp::from_second(second).ok())
        .map(Some)
        .ok_or_else(|| Error::new(Reason::Malformed))
}

/// The scopes `root` grants, where `form` has them: one text cut at each
/// space (RFC 6749, section 3.3), or a list with a text for each.
///
/// # Errors
///
/// [`Reason::Malformed`] where they are not written as `form` says.
fn scopes(root: &Node<'_>, form: &TokenForm) -> Result<Vec<String>, Error> {
    let (claim, listed) = form.scopes();
    if listed {
        return member(root, claim).map_or_else(|| Ok(Vec::new()), |list| strings(&list));
    }
    Ok(text(root, claim)?
        .unwrap_or_default()
        .split(' ')
        .filter(|scope| !scope.is_empty())
        .map(str::to_owned)
        .collect())
}

/// The roles in the list `path` leads to from `root`, read as [`rights`]
/// reads one, and none where it leads to nothing.
///
/// # Errors
///
/// As [`rights`] says of the list.
fn roles(root: &Node<'_>, path: &[String]) -> Result<Vec<String>, Error> {
    let Some((last, above)) = path.split_last() else {
        return Ok(Vec::new());
    };
    above
        .iter()
        .try_fold(*root, |at, name| member(&at, name))
        .map_or_else(|| Ok(Vec::new()), |at| rights(&at, last))
}

/// The names the list `name` of `root` holds, and none where it has none.
/// RFC 9068 (section 2.2.3.1) has them written as RFC 7643 writes a user's:
/// each a text, or an object whose `value` is it.
///
/// # Errors
///
/// [`Reason::Malformed`] where it is no list, or an item is neither.
fn rights(root: &Node<'_>, name: &str) -> Result<Vec<String>, Error> {
    let malformed = || Error::new(Reason::Malformed);
    let Some(node) = member(root, name) else {
        return Ok(Vec::new());
    };
    let Value::Array(list) = node.value() else {
        return Err(malformed());
    };
    list.items()
        .map(|item| {
            item.as_str()
                .or_else(|| member(&item, "value").and_then(|value| value.as_str()))
                .map(str::to_owned)
                .ok_or_else(malformed)
        })
        .collect()
}

#[cfg(test)]
mod tests;
