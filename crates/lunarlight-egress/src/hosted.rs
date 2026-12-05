//! Hosts that make the connection themselves.
//!
//! A Worker and a Spin component have no socket and no resolver. They hand a
//! URL to their host, which looks the name up, decides which certificate to
//! trust and connects. What a policy says of those three can then not be kept
//! here, and a policy that says it is refused: one that was passed over would
//! read as a guarantee.

use std::fmt;
use std::future::{Future, ready};
use std::net::IpAddr;

use crate::policy::{Outward, Policy, Proxy};
use crate::resolver::{Resolver, Unresolved};

/// The resolver of a host that has none to offer.
///
/// An [`Egress`](crate::Egress) of this type checks no name. Under a policy
/// that has names checked it refuses every one, because no name stands for
/// anything here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoResolver;

impl Resolver for NoResolver {
    fn addresses(&self, _: &str) -> impl Future<Output = Result<Vec<IpAddr>, Unresolved>> + Send {
        ready(Ok(Vec::new()))
    }
}

/// What a policy asks that a host which connects by itself cannot keep.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unkept {
    /// That names are checked for where they lead.
    Names,
    /// That only certain certificates are accepted.
    Pins,
    /// That further certificate authorities are trusted.
    Roots,
    /// That requests go through a proxy.
    Proxy,
}

impl Unkept {
    /// The first thing `policy` asks that such a host cannot keep.
    pub(crate) fn of(policy: &Policy) -> Option<Self> {
        if policy.outward == Outward::Only {
            Some(Self::Names)
        } else if policy.pins.is_some() {
            Some(Self::Pins)
        } else if policy.roots.is_some() {
            Some(Self::Roots)
        } else if policy.proxy == Proxy::Direct {
            None
        } else {
            Some(Self::Proxy)
        }
    }
}

impl fmt::Display for Unkept {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Names => {
                "this host looks names up itself, so a policy has to leave them unchecked or allow internal addresses"
            }
            Self::Pins => "this host chooses the certificates it accepts, so none can be pinned",
            Self::Roots => "this host chooses the authorities it trusts, so none can be added",
            Self::Proxy => "this host connects by itself, so it goes through no proxy",
        })
    }
}

impl std::error::Error for Unkept {}

#[cfg(test)]
mod tests {
    use lunarlight_http::{Http as _, Method, Request, Response, Unanswered};
    use lunarlight_secret::SecretText;

    use super::*;
    use crate::egress::Egress;
    use crate::pin::Pin;
    use crate::policy::Roots;
    use crate::testing::{Scripted, now};

    fn refused(policy: Policy) -> Option<Unkept> {
        Egress::hosted(Scripted::new([]), policy).err()
    }

    #[test]
    fn a_policy_is_refused_for_what_the_host_decides() {
        let unchecked = Policy::STANDARD.names_unchecked();
        assert_eq!(refused(Policy::STANDARD), Some(Unkept::Names));
        assert_eq!(refused(unchecked.clone()), None);
        assert_eq!(refused(Policy::STANDARD.internal_allowed()), None);
        let pinned = Policy {
            pins: Some(vec![Pin::new([0; 32])]),
            ..unchecked.clone()
        };
        assert_eq!(refused(pinned), Some(Unkept::Pins));
        let rooted = Policy {
            roots: Some(Roots {
                origin: "ca.pem".to_owned(),
                pem: String::new(),
            }),
            ..unchecked.clone()
        };
        assert_eq!(refused(rooted), Some(Unkept::Roots));
        let at = Proxy::At(SecretText::plain("http://proxy.example:3128"));
        for proxy in [Proxy::Environment, at] {
            let proxied = Policy {
                proxy,
                ..unchecked.clone()
            };
            assert_eq!(refused(proxied), Some(Unkept::Proxy));
        }
    }

    #[test]
    fn each_refusal_reads_as_a_sentence() {
        for (unkept, said) in [
            (
                Unkept::Names,
                "this host looks names up itself, so a policy has to leave them unchecked or allow internal addresses",
            ),
            (
                Unkept::Pins,
                "this host chooses the certificates it accepts, so none can be pinned",
            ),
            (
                Unkept::Roots,
                "this host chooses the authorities it trusts, so none can be added",
            ),
            (
                Unkept::Proxy,
                "this host connects by itself, so it goes through no proxy",
            ),
        ] {
            assert_eq!(unkept.to_string(), said);
        }
    }

    fn get(url: &str) -> Request {
        Request::new(Method::Get, SecretText::plain(url))
    }

    #[test]
    fn a_name_is_sent_to_unheld_and_an_internal_address_is_not() {
        let ok = Response::new(200, lunarlight_http::Headers::new(), "");
        let client = Scripted::new([ok]);
        let egress = Egress::hosted(&client, Policy::STANDARD.names_unchecked()).unwrap();
        now(egress.send(get("https://api.example/x"))).unwrap();
        for url in ["http://127.1/", "http://localhost:8080/"] {
            let refused = now(egress.send(get(url))).unwrap_err();
            assert_eq!(refused.unanswered(), Unanswered::Refused, "{url}");
        }
        assert_eq!(client.sent(), [get("https://api.example/x")]);
    }

    #[test]
    fn where_names_are_checked_and_there_is_no_resolver_every_name_is_refused() {
        let egress = Egress::new(Scripted::new([]), NoResolver, Policy::STANDARD);
        let refused = now(egress.send(get("https://api.example/"))).unwrap_err();
        assert_eq!(refused.unanswered(), Unanswered::Refused);
    }
}
