//! Hosts that make the connection themselves.
//!
//! A Worker and a Spin component have no socket and no resolver. They hand a
//! URL to their host, which looks the name up, decides which certificate to
//! trust and connects. What a policy says of those three can then not be kept
//! here, and a policy that says it is refused: one that was passed over would
//! read as a guarantee.

use std::fmt;
use std::future::{Future, pending, ready};
use std::net::IpAddr;
use std::time::Duration;

use lunarlight_clock::{Clock, Timeout, Timer, Timestamp};

use crate::policy::{Outward, Policy, Proxy, SpecialUse};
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

    fn looks_up(&self) -> bool {
        false
    }
}

/// A wait that never ends: where no name is looked up, a connection takes no
/// time before it opens, and the host holds its opening to `connect` itself.
impl Timer for NoResolver {
    fn sleep(&self, _: Duration) -> impl Future<Output = ()> + Send {
        pending()
    }
}

/// A clock that stands still, at the earliest instant there is: a lookup
/// that is never made takes no time, so a request keeps the whole of the
/// policy's `connect`.
impl Clock for NoResolver {
    fn now(&self) -> Timestamp {
        Timestamp::MIN
    }
}

/// [`NoResolver`], on a host that has a timer: the resolver of a client that
/// can give a request up, and so keeps a policy's
/// [`deadline`](Policy::deadline).
///
/// A host whose requests block it until they are answered never comes to
/// wait beside one, so it has no timer to give here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Timed<T>(T);

impl<T> Timed<T> {
    /// The resolver, waiting on `timer`.
    #[must_use]
    pub const fn new(timer: T) -> Self {
        Self(timer)
    }
}

impl<T: Sync> Resolver for Timed<T> {
    fn addresses(
        &self,
        host: &str,
    ) -> impl Future<Output = Result<Vec<IpAddr>, Unresolved>> + Send {
        NoResolver.addresses(host)
    }

    fn looks_up(&self) -> bool {
        false
    }
}

impl<T: Timer> Timer for Timed<T> {
    fn sleep(&self, duration: Duration) -> impl Future<Output = ()> + Send {
        self.0.sleep(duration)
    }
}

/// A clock that stands still, as [`NoResolver`]'s does: no name is looked up
/// here either.
impl<T: Sync> Clock for Timed<T> {
    fn now(&self) -> Timestamp {
        NoResolver.now()
    }
}

/// What a policy asks that a host which connects by itself cannot keep.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Unkept {
    /// That names are checked for where they lead.
    Names,
    /// That a special-use name is looked up and judged by where it leads,
    /// where names go unchecked and nothing is looked up.
    SpecialUse,
    /// That only certain certificates are accepted.
    Pins,
    /// That further certificate authorities are trusted.
    Roots,
    /// That a certificate of the client's is shown.
    Identity,
    /// That requests go through a proxy.
    Proxy,
    /// That a request and every redirect it follows are done by a deadline,
    /// on a host that has no timer to give one up by.
    Deadline,
}

impl Unkept {
    /// The reason's name, in `snake_case`: the same in every language,
    /// whatever the message is worded as.
    #[must_use]
    pub const fn kind(self) -> &'static str {
        match self {
            Self::Names => "names",
            Self::SpecialUse => "special_use",
            Self::Pins => "pins",
            Self::Roots => "roots",
            Self::Identity => "identity",
            Self::Proxy => "proxy",
            Self::Deadline => "deadline",
        }
    }

    /// The first thing `policy` asks that such a host cannot keep, whether or
    /// not it has a timer.
    pub(crate) fn of(policy: &Policy) -> Option<Self> {
        if policy.outward == Outward::Only {
            Some(Self::Names)
        } else if policy.outward == Outward::NamesUnchecked
            && policy.special_use == SpecialUse::LookedUp
        {
            Some(Self::SpecialUse)
        } else if policy.pins.is_some() {
            Some(Self::Pins)
        } else if policy.roots.is_some() {
            Some(Self::Roots)
        } else if policy.identity.is_some() {
            Some(Self::Identity)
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
            Self::SpecialUse => {
                "names go unchecked here, so a special-use name cannot be looked up and judged by where it leads"
            }
            Self::Pins => "this host chooses the certificates it accepts, so none can be pinned",
            Self::Roots => "this host chooses the authorities it trusts, so none can be added",
            Self::Identity => {
                "this host makes the connection itself, so it shows no certificate of the client's"
            }
            Self::Proxy => "this host connects by itself, so it goes through no proxy",
            Self::Deadline => {
                "this host gives no way to give a request up, so none can be held to a deadline"
            }
        })
    }
}

impl std::error::Error for Unkept {}

/// Why a host that looks names up itself cannot make what is held to
/// `addresses`, or nothing where it is held to none: the `addresses` of a
/// request, of a dial or of a WebSocket's handshake.
///
/// Each is held to addresses so that the name that was checked is the name
/// that is reached: the client connects to those addresses and looks
/// nothing up again. A host that makes the connection itself looks the name
/// up once more, and one that went on anyway would pass over the check it
/// was held for. So every adapter for such a host refuses it, in these
/// words.
#[must_use]
pub fn held_to_addresses(addresses: Option<&[IpAddr]>) -> Option<&'static str> {
    addresses
        .is_some()
        .then_some("it is held to addresses, and this host looks names up itself")
}

/// A limit of `units`, in the type a host counts time in, or `longest` where
/// the host counts no further.
///
/// A host takes a limit as a number of its own unit and width: a JavaScript
/// timer in milliseconds that fit an `i32`, `wasi:clocks` in nanoseconds
/// that fit a `u64`. A limit past what the host counts is the longest it
/// does count, since a limit that wrapped around would go off at once.
#[must_use]
pub fn counted<T: TryFrom<u128>>(units: u128, longest: T) -> T {
    T::try_from(units).unwrap_or(longest)
}

/// `timeout` in the milliseconds a JavaScript timer takes, as `fetch`'s
/// signal and a Worker's wait are each set: rounded up, as one shorter than
/// a millisecond would otherwise be a timer of none, which goes off at
/// once, and the longest timer there is, 2³¹ − 1 milliseconds or about 24
/// days, where it is longer, as one past that goes off at once too.
#[must_use]
pub fn timer_millis(timeout: Timeout) -> i32 {
    counted(timeout.ceil_millis(), i32::MAX)
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use lunarlight_secret::{Secret, SecretText};

    use super::*;
    use crate::egress::Egress;
    use crate::identity::Identity;
    use crate::pin::Pin;
    use crate::policy::Roots;

    fn refused(policy: Policy) -> Option<Unkept> {
        Egress::hosted((), policy).err()
    }

    #[test]
    fn its_clock_stands_still_at_the_earliest_instant() {
        assert_eq!([NoResolver.now(), NoResolver.now()], [Timestamp::MIN; 2]);
    }

    /// A timer that is over at once.
    struct Over;

    impl Timer for Over {
        fn sleep(&self, _: Duration) -> impl Future<Output = ()> + Send {
            ready(())
        }
    }

    #[test]
    fn a_host_with_a_timer_waits_on_it_and_looks_nothing_up() {
        let timed = Timed::new(Over);
        let slept = lunarlight_port::poll_once(timed.sleep(Duration::MAX));
        assert_eq!(slept, std::task::Poll::Ready(()));
        assert_eq!(timed.now(), NoResolver.now());
        let found = lunarlight_port::poll_once(timed.addresses("api.example"));
        assert_eq!(found, std::task::Poll::Ready(Ok(Vec::new())));
        assert!(!timed.looks_up());
        // Chosen as it runs, it says the same.
        let chosen: Box<dyn crate::DynResolver> = Box::new(NoResolver);
        assert!(!chosen.looks_up());
    }

    #[test]
    fn a_client_of_a_host_that_looks_nothing_up_can_check_no_name() {
        let policy = Policy::STANDARD.outward(Outward::NamesUnchecked);
        assert!(!Egress::hosted((), policy).unwrap().can_check_names());
    }

    /// A deadline is kept by a host that has a timer, and refused by one that
    /// has none, after whatever neither can keep.
    #[test]
    fn a_deadline_is_refused_where_there_is_no_timer() {
        let held = Policy::STANDARD
            .outward(Outward::NamesUnchecked)
            .deadline(Timeout::seconds::<5>());
        assert_eq!(refused(held.clone()), Some(Unkept::Deadline));
        let kept = Egress::hosted_on((), Over, held.clone());
        assert!(kept.is_ok(), "a host with a timer refused a deadline");
        let named = held.outward(Outward::Only);
        assert_eq!(refused(named.clone()), Some(Unkept::Names));
        assert_eq!(
            Egress::hosted_on((), Over, named).err(),
            Some(Unkept::Names)
        );
    }

    #[test]
    fn a_policy_is_refused_for_what_the_host_decides() {
        let unchecked = Policy::STANDARD.outward(Outward::NamesUnchecked);
        assert_eq!(refused(Policy::STANDARD), Some(Unkept::Names));
        assert_eq!(refused(unchecked.clone()), None);
        assert_eq!(
            refused(Policy::STANDARD.outward(Outward::InternalAllowed)),
            None
        );
        assert_eq!(
            refused(unchecked.clone().special_use_looked_up()),
            Some(Unkept::SpecialUse)
        );
        let looked_up = Policy::STANDARD.special_use_looked_up();
        assert_eq!(refused(looked_up.outward(Outward::InternalAllowed)), None);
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
        let shown = Policy {
            identity: Some(Identity::new("", Secret::new("key"))),
            ..unchecked.clone()
        };
        assert_eq!(refused(shown), Some(Unkept::Identity));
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
    fn what_is_held_to_addresses_is_what_such_a_host_cannot_make() {
        use std::net::Ipv4Addr;

        assert_eq!(held_to_addresses(None), None);
        for addresses in [Vec::new(), vec![IpAddr::V4(Ipv4Addr::LOCALHOST)]] {
            assert_eq!(
                held_to_addresses(Some(&addresses)),
                Some("it is held to addresses, and this host looks names up itself")
            );
        }
    }

    #[test]
    fn a_limit_is_counted_as_the_host_counts_and_no_further() {
        assert_eq!(counted(30_000, i32::MAX), 30_000);
        assert_eq!(counted(2_147_483_647, i32::MAX), i32::MAX);
        assert_eq!(counted(2_147_483_648, 7_i32), 7);
        assert_eq!(counted(u128::from(u64::MAX), 0_u64), u64::MAX);
        assert_eq!(counted(u128::MAX, u64::MAX), u64::MAX);
        assert_eq!(counted(0, 9_u8), 0);
    }

    #[test]
    fn a_timer_is_whole_milliseconds_rounded_up_and_no_longer_than_one_goes() {
        let timer = |timeout| timer_millis(Timeout::new(timeout).unwrap());
        assert_eq!(timer(Duration::from_micros(500)), 1);
        assert_eq!(timer(Duration::from_nanos(1)), 1);
        assert_eq!(timer(Duration::from_micros(1_001)), 2);
        assert_eq!(timer(Duration::from_secs(30)), 30_000);
        assert_eq!(timer(Duration::from_millis(2_147_483_647)), i32::MAX);
        assert_eq!(timer(Duration::from_millis(2_147_483_648)), i32::MAX);
        assert_eq!(timer(Duration::MAX), i32::MAX);
    }

    #[test]
    fn each_refusal_reads_as_a_sentence_and_names_its_kind() {
        for (unkept, kind, said) in [
            (
                Unkept::Names,
                "names",
                "this host looks names up itself, so a policy has to leave them unchecked or allow internal addresses",
            ),
            (
                Unkept::SpecialUse,
                "special_use",
                "names go unchecked here, so a special-use name cannot be looked up and judged by where it leads",
            ),
            (
                Unkept::Pins,
                "pins",
                "this host chooses the certificates it accepts, so none can be pinned",
            ),
            (
                Unkept::Roots,
                "roots",
                "this host chooses the authorities it trusts, so none can be added",
            ),
            (
                Unkept::Identity,
                "identity",
                "this host makes the connection itself, so it shows no certificate of the client's",
            ),
            (
                Unkept::Proxy,
                "proxy",
                "this host connects by itself, so it goes through no proxy",
            ),
            (
                Unkept::Deadline,
                "deadline",
                "this host gives no way to give a request up, so none can be held to a deadline",
            ),
        ] {
            assert_eq!(unkept.to_string(), said);
            assert_eq!(unkept.kind(), kind);
        }
    }
}
