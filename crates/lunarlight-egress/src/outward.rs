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

use std::fmt;
use std::net::{IpAddr, Ipv4Addr};

use lunarlight_http::{Request, UnansweredKind};

use crate::destination::Destination;
use crate::resolver::{Resolver, Unresolved};

mod classes;
mod literal;

pub use classes::internal;
pub use literal::literal;

/// Why a host is not one to reach.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Inward {
    /// The URL is not an http or https one that names a host.
    Nameless,
    /// The URL names a user. Readers of a URL disagree about where a user
    /// ends and the host begins, and some clients refuse one outright. A
    /// credential belongs in a header.
    Addressed,
    /// The resolver could not say what the name stands for.
    Unresolved(Unresolved),
    /// The name stands for no address, or for none the request is held to.
    Nowhere,
    /// The host stands for this address, which is not out on the internet.
    Internal(IpAddr),
    /// The host, as a resolver would be asked for it, is not one the policy
    /// lists.
    Unlisted(String),
}

impl Inward {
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
            | Self::Unlisted(_) => UnansweredKind::Refused,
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
            Self::Unlisted(_) => "unlisted",
        }
    }
}

/// The reason, and never the internal address: whoever chose the URL may be
/// shown the message, and would learn the network's layout from it one name
/// at a time. Nor the host that is not listed: the URL the message is shown
/// beside names it wherever it may be shown, and a caller who held all of a
/// URL as a secret held its host as one too.
impl fmt::Display for Inward {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Nameless => f.write_str("it is not an http or https address with a host"),
            Self::Addressed => f.write_str("it names a user, and a credential goes in a header"),
            Self::Unresolved(why) => why.fmt(f),
            Self::Nowhere => f.write_str("its host stands for no address that may be reached"),
            Self::Internal(_) => {
                f.write_str("its host stands for an address that is not on the internet")
            }
            Self::Unlisted(_) => f.write_str("its host is not one the policy lists"),
        }
    }
}

impl std::error::Error for Inward {}

/// Every address `host` stands for, each out on the internet.
///
/// An address written as the host is judged as it is written, and the
/// resolver is not asked.
///
/// # Errors
///
/// Where the name stands for nothing, the resolver could not answer, or any
/// address it stands for is internal, even beside one that is not.
pub async fn addresses(resolver: &impl Resolver, host: &str) -> Result<Vec<IpAddr>, Inward> {
    let found = match literal(host) {
        Some(address) => vec![address],
        None => resolver.addresses(host).await.map_err(Inward::Unresolved)?,
    };
    outside(found)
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
/// Where the URL names no host that may be reached, as [`Inward`] says.
pub async fn checked(resolver: &impl Resolver, request: Request) -> Result<Request, Inward> {
    let destination = Destination::of(&request.url)?;
    let host = destination.host();
    let found = match request.addresses {
        None => addresses(resolver, host).await?,
        // A client handed an address as the host connects to that address,
        // whatever else it was told, so it has to be one of them.
        Some(held) if literal(host).is_none_or(|written| held.contains(&written)) => outside(held)?,
        Some(_) => return Err(Inward::Nowhere),
    };
    Ok(Request {
        url: destination.spelled(request.url),
        addresses: Some(found),
        ..request
    })
}

/// `request`, where the host is not written as an internal address, and with
/// its URL spelled so that any client reads the same host in it.
///
/// What a name stands for is not asked, so one that leads inward passes. The
/// names that stand for this machine on every machine, `localhost` and those
/// beneath it, are its address in another spelling, and are judged as that.
pub(crate) fn written(request: Request) -> Result<Request, Inward> {
    let destination = Destination::of(&request.url)?;
    let host = destination.host();
    let name = host.strip_suffix('.').unwrap_or(host);
    let here = name.rsplit('.').next() == Some("localhost");
    let address = literal(host).or(here.then_some(IpAddr::V4(Ipv4Addr::LOCALHOST)));
    if let Some(address) = address {
        outside(vec![address])?;
    }
    Ok(Request {
        url: destination.spelled(request.url),
        ..request
    })
}

/// `addresses`, where there are any and none is internal.
fn outside(addresses: Vec<IpAddr>) -> Result<Vec<IpAddr>, Inward> {
    if addresses.is_empty() {
        return Err(Inward::Nowhere);
    }
    match addresses.iter().find(|address| internal(**address)) {
        Some(address) => Err(Inward::Internal(*address)),
        None => Ok(addresses),
    }
}

#[cfg(test)]
mod tests;
