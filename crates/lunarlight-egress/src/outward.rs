//! Whether a host stands for somewhere out on the internet, and nowhere
//! closer.
//!
//! Anything reached on the strength of a name somebody else wrote is held to
//! one rule. A name can stand for this machine, the network it sits on, or a
//! cloud's metadata service, and reaching one of those is reaching something
//! nobody meant to expose by asking. So the host is resolved once, before
//! anything is sent, and refused where any address it stands for is
//! [`internal`].
//!
//! What passed is what the client connects to. [`checked`] puts the addresses
//! on the request, the client connects to them and to nothing else, and a
//! name that stands for somewhere else a moment later is not asked again.
//!
//! An address written as the host is read as the address it is however it is
//! spelled ([`literal`]), because a resolver or a URL parser handed `127.1`
//! or `0x7f000001` reads it as an address too.
//!
//! A special-use name, such as `localhost`, `printer.local`, `api.example`
//! or `db.internal`, is refused before anyone is asked what it stands for,
//! and so is a customary name of a local network, `lan` or `localdomain`
//! (`lunarlight_http::host`): no resolver on the internet answers for one,
//! so wherever one leads is near or nowhere, and a resolver asked for it
//! tells whoever listens which internal names a caller tried.
//!
//! Any other name of one label, such as `db`, is refused unasked as well: no
//! host on the internet has one. A policy names the few it lets a request
//! lead to, [`OneLabel`], and each leads where it leads, this network
//! included.
//!
//! `localhost` and the names beneath it stand for this machine on every
//! machine: they are its address in another spelling, and are judged as that
//! wherever a special-use name is looked up, so no resolver is asked for one
//! and none can say it stands for anywhere else.

use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use lunarlight_http::host::{customary, special_use};
use lunarlight_http::{Request, UnansweredKind};
use lunarlight_said::Message;
use lunarlight_secret::{Misdirected, REDACTED};

use crate::destination::{Destination, has_empty_label};
use crate::messages;
use crate::one_label::{OneLabel, one_label};
use crate::policy::{Policy, SpecialUse};
use crate::resolver::{Resolver, ResolverError};

mod classes;
mod literal;

pub use classes::{ends_at, internal, internal_ranges};
pub use literal::literal;

/// Why a host is not one to reach.
#[derive(Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum InwardError {
    /// The URL is not one that names a host by a scheme it may be sent by,
    /// `http` and `https` for a request and `ws` and `wss` for a WebSocket,
    /// or its name has an empty label, as `localhost..` has, which no DNS
    /// name has. A WebSocket's URL is also refused where no adapter opens a
    /// socket to it, as `socket`'s `Handshake::place` reads it.
    Nameless,
    /// The URL names a user. Readers of a URL disagree about where a user
    /// ends and the host begins, and some clients refuse one outright. A
    /// credential belongs in a header.
    Addressed,
    /// The resolver could not say what the name stands for.
    Unresolved(ResolverError),
    /// The name stands for no address, or for none the request is held to.
    Nowhere,
    /// The host stands for this address, which is not out on the internet.
    Internal(IpAddr),
    /// The host is this special-use name, or a name under it, which leads
    /// nowhere on the internet: one of IANA's registry, `internal`, or a
    /// customary name of a local network, `lan` or `localdomain`.
    SpecialUse(&'static str),
    /// The host is a name of one label, such as `db`, which no host on the
    /// internet has, and not one the policy names.
    OneLabel,
    /// The host, as a resolver would be asked for it, is not one the policy
    /// lists.
    Unlisted(String),
    /// A WebSocket that is not secured would carry a secret in its
    /// handshake, which whoever is on the path reads.
    Cleartext,
    /// The host stands for this address, one of this host's own, which the
    /// policy names: what is sent there comes back here.
    Own(IpAddr),
    /// A secret it carries is bound to other hosts, or to `https` where it
    /// would be sent in the clear. It names the secret and the host, and
    /// never the value.
    Misdirected(Misdirected),
}

impl InwardError {
    /// How far a request got that was stopped for this.
    ///
    /// A lookup that failed may be a blip and may be tried again. The rest
    /// are refusals, which stand however often they are asked.
    #[must_use]
    pub const fn unanswered(&self) -> UnansweredKind {
        match self {
            Self::Unresolved(_) => UnansweredKind::Unconnected,
            Self::Nameless
            | Self::Addressed
            | Self::Nowhere
            | Self::Internal(_)
            | Self::SpecialUse(_)
            | Self::OneLabel
            | Self::Unlisted(_)
            | Self::Cleartext
            | Self::Own(_)
            | Self::Misdirected(_) => UnansweredKind::Refused,
        }
    }

    /// The reason's name, in `snake_case`: the same in every language,
    /// whatever the message is worded as.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        match self {
            Self::Nameless => "nameless",
            Self::Addressed => "addressed",
            Self::Unresolved(_) => "unresolved",
            Self::Nowhere => "nowhere",
            Self::Internal(_) => "internal",
            Self::SpecialUse(_) => "special_use",
            Self::OneLabel => "one_label",
            Self::Unlisted(_) => "unlisted",
            Self::Cleartext => "cleartext",
            Self::Own(_) => "own",
            Self::Misdirected(_) => "misdirected",
        }
    }
}

/// The kind, and never the internal address, the host's own or the host
/// that is not listed: `{error:?}` is how most applications log an error,
/// and the message withholds these for the reason given on it. A match on
/// the variant reads them for the application's own log.
impl fmt::Debug for InwardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Nameless => f.write_str("Nameless"),
            Self::Addressed => f.write_str("Addressed"),
            Self::Unresolved(why) => f.debug_tuple("Unresolved").field(why).finish(),
            Self::Nowhere => f.write_str("Nowhere"),
            Self::Internal(_) => f
                .debug_tuple("Internal")
                .field(&format_args!("{REDACTED}"))
                .finish(),
            Self::SpecialUse(name) => f.debug_tuple("SpecialUse").field(name).finish(),
            Self::OneLabel => f.write_str("OneLabel"),
            Self::Unlisted(_) => f
                .debug_tuple("Unlisted")
                .field(&format_args!("{REDACTED}"))
                .finish(),
            Self::Cleartext => f.write_str("Cleartext"),
            Self::Own(_) => f
                .debug_tuple("Own")
                .field(&format_args!("{REDACTED}"))
                .finish(),
            Self::Misdirected(refused) => f.debug_tuple("Misdirected").field(refused).finish(),
        }
    }
}

impl InwardError {
    /// The reason, and never the internal address or the host's own: whoever
    /// chose the URL may be shown the message, and would learn the network's
    /// layout from it one name at a time. Nor the special-use name a host is
    /// under, nor the host that is not listed: the URL the message is shown
    /// beside names it wherever it may be shown, and a caller who held all of a
    /// URL as a secret held its host as one too. A misdirected secret's refusal
    /// names both, in the words of `lunarlight_secret`, since where the secret
    /// would have gone is what its owner has to mend.
    pub(crate) fn message(&self) -> Message<'_> {
        match self {
            Self::Nameless => messages::inward_nameless(),
            Self::Addressed => messages::inward_addressed(),
            Self::Unresolved(why) => messages::inward_unresolved(why.reason()),
            Self::Nowhere => messages::inward_nowhere(),
            Self::Internal(_) => messages::inward_internal(),
            Self::SpecialUse(_) => messages::inward_special_use(),
            Self::OneLabel => messages::inward_one_label(),
            Self::Unlisted(_) => messages::inward_unlisted(),
            Self::Cleartext => messages::inward_cleartext(),
            Self::Own(_) => messages::inward_own(),
            Self::Misdirected(refused) => messages::inward_misdirected(refused),
        }
    }
}

lunarlight_said::says!(InwardError);

impl std::error::Error for InwardError {}

/// How a policy takes the names no resolver on the internet answers for.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Names<'a> {
    /// Whether a special-use name is refused or looked up.
    pub(crate) special_use: SpecialUse,
    /// The hosts of one label it lets a request lead to, wherever they are.
    pub(crate) one_label: &'a OneLabel,
}

impl Names<'static> {
    /// Each refused, as the standard policy refuses them.
    const REFUSED: Self = Self {
        special_use: SpecialUse::Refused,
        one_label: &OneLabel::NONE,
    };
}

/// Every address `host` stands for, each out on the internet.
///
/// An address written as the host is judged as it is written, and the
/// resolver is not asked.
///
/// # Errors
///
/// Where the name has an empty label, is a special-use one or has one label
/// alone, it stands for nothing, the resolver could not answer, or any
/// address it stands for is internal, even beside one that is not.
pub async fn addresses(resolver: &impl Resolver, host: &str) -> Result<Vec<IpAddr>, InwardError> {
    looked_up(resolver, host, Names::REFUSED).await
}

/// Every address `host` stands for, each out on the internet but where
/// `names` lets the host lead anywhere, with every other name refused or
/// looked up as they say.
async fn looked_up(
    resolver: &impl Resolver,
    host: &str,
    names: Names<'_>,
) -> Result<Vec<IpAddr>, InwardError> {
    if let Some(address) = literal(host) {
        return outside(vec![address]);
    }
    let let_in = names.one_label.names(host);
    if let_in && here(host) {
        return Ok(vec![Ipv4Addr::LOCALHOST.into(), Ipv6Addr::LOCALHOST.into()]);
    }
    if !let_in {
        named(host, names.special_use)?;
    }
    let found = resolver
        .addresses(host)
        .await
        .map_err(InwardError::Unresolved)?;
    if let_in { some(found) } else { outside(found) }
}

/// `request`, held to the addresses its host was just checked against, and
/// with its URL spelled so that any client reads the same host in it.
///
/// Asked once per request, so every request checks the name anew and connects
/// only to what that check passed. A request that is already held to
/// addresses is not looked up again: they are judged as they are.
///
/// # Errors
///
/// Where the URL names no host that may be reached, or a secret the request
/// carries is bound to another, as [`InwardError`] says.
pub async fn checked(resolver: &impl Resolver, request: Request) -> Result<Request, InwardError> {
    held_to_its_secrets(&request)?;
    checking(resolver, request, Names::REFUSED).await
}

/// Refuses `request` where it carries a secret bound to other hosts than its
/// URL's, or bound to `https` and sent in the clear, before anything is looked
/// up, so a name a secret may not go to is not even asked for.
///
/// It is asked of the URL as the policy spells it, by
/// `Request::misdirected_to`, the rule every client asks before it sends, so
/// the two cannot answer differently.
pub(crate) fn held_to_its_secrets(request: &Request) -> Result<(), InwardError> {
    let spelled = Destination::of(&request.url)?.spelled(request.url.clone());
    match request.misdirected_to(&spelled) {
        Some(refusal) => Err(InwardError::Misdirected(refusal)),
        None => Ok(()),
    }
}

/// `request`, checked as [`checked`] checks it, with the names nobody on the
/// internet answers for taken as `names` say.
pub(crate) async fn checking(
    resolver: &impl Resolver,
    request: Request,
    names: Names<'_>,
) -> Result<Request, InwardError> {
    let destination = Destination::of(&request.url)?;
    let found = held_to(resolver, destination.host(), request.addresses, names).await?;
    Ok(Request {
        url: destination.spelled(request.url),
        addresses: Some(found),
        ..request
    })
}

/// The addresses a connection to `host` may be made to: those it is `held`
/// to where it is, judged as they are, and otherwise those it is looked up
/// as, with the names nobody on the internet answers for taken as `names`
/// say.
///
/// What a request and a connection alike are checked by, once each.
pub(crate) async fn held_to(
    resolver: &impl Resolver,
    host: &str,
    held: Option<Vec<IpAddr>>,
    names: Names<'_>,
) -> Result<Vec<IpAddr>, InwardError> {
    match (held, literal(host)) {
        (None, _) => looked_up(resolver, host, names).await,
        // A client handed an address as the host connects to that address,
        // whatever else it was told, so it has to be one of them.
        (Some(held), Some(written)) if !held.contains(&written) => Err(InwardError::Nowhere),
        (Some(held), Some(_)) => outside(held),
        (Some(held), None) if names.one_label.names(host) => some(held),
        (Some(held), None) => {
            named(host, names.special_use)?;
            outside(held)
        }
    }
}

/// `request`, where the host is not written as an internal address, and with
/// its URL spelled so that any client reads the same host in it.
///
/// What a name stands for is not asked, so one that leads inward passes,
/// but a special-use name, `localhost` and the names beneath it among them,
/// is refused as it is written. It is refused whatever the policy says of
/// looking one up: nothing is looked up here, so one that passed would be
/// judged by nothing at all. So is a name of one label, but for one `let_in`
/// names.
pub(crate) fn written(request: Request, let_in: &OneLabel) -> Result<Request, InwardError> {
    let destination = Destination::of(&request.url)?;
    as_written(destination.host(), let_in)?;
    Ok(Request {
        url: destination.spelled(request.url),
        ..request
    })
}

/// Nothing where `host`, as it is written, is no internal address, no
/// special-use name and no name of one label but one `let_in` names, which
/// is all that is judged where names go unchecked.
pub(crate) fn as_written(host: &str, let_in: &OneLabel) -> Result<(), InwardError> {
    match literal(host) {
        Some(address) => outside(vec![address]).map(drop),
        None if let_in.names(host) => Ok(()),
        None => named(host, SpecialUse::Refused),
    }
}

/// Nothing where `name` may be asked about: it has no empty label, it is no
/// special-use name and no customary name of a local network, or `special`
/// has such a name looked up, it is not one of the names of this machine,
/// and it has more than one label.
fn named(name: &str, special: SpecialUse) -> Result<(), InwardError> {
    if has_empty_label(name) {
        return Err(InwardError::Nameless);
    }
    if special == SpecialUse::Refused
        && let Some(listed) = special_use(name).or_else(|| customary(name))
    {
        return Err(InwardError::SpecialUse(listed));
    }
    if here(name) {
        return Err(InwardError::Internal(IpAddr::V4(Ipv4Addr::LOCALHOST)));
    }
    if one_label(name) {
        return Err(InwardError::OneLabel);
    }
    Ok(())
}

/// Whether `name` is `localhost` or a name beneath it, read as every other
/// special-use name is.
fn here(name: &str) -> bool {
    special_use(name) == Some("localhost")
}

/// Nothing where none of `addresses`, nor `host` where it is written as an
/// address, is one of the policy's own.
///
/// Judged after the rest of the policy, by what passed it: the addresses a
/// request or a connection is held to, or, where it is held to none, the
/// address its host is written as.
pub(crate) fn elsewhere(
    policy: &Policy,
    host: &str,
    addresses: Option<&[IpAddr]>,
) -> Result<(), InwardError> {
    let written = literal(host);
    let mut every = addresses.into_iter().flatten().chain(written.iter());
    match every.find(|address| policy.is_own(**address)) {
        Some(address) => Err(InwardError::Own(*address)),
        None => Ok(()),
    }
}

/// `addresses`, where there are any.
fn some(addresses: Vec<IpAddr>) -> Result<Vec<IpAddr>, InwardError> {
    if addresses.is_empty() {
        Err(InwardError::Nowhere)
    } else {
        Ok(addresses)
    }
}

/// `addresses`, where there are any and none is internal.
fn outside(addresses: Vec<IpAddr>) -> Result<Vec<IpAddr>, InwardError> {
    let addresses = some(addresses)?;
    match addresses.iter().find(|address| internal(**address)) {
        Some(address) => Err(InwardError::Internal(*address)),
        None => Ok(addresses),
    }
}

#[cfg(test)]
mod tests;
