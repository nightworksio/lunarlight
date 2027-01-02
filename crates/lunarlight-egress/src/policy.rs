//! What a request may do, and how it reaches what it may reach.

use std::fmt;
use std::net::IpAddr;

use lunarlight_clock::Timeout;
use lunarlight_http::ShownHeaders;
use lunarlight_secret::SecretText;

use crate::hosts::Hosts;
use crate::identity::Identity;
use crate::one_label::OneLabel;
use crate::outward::{Names, ends_at};
use crate::pin::Pin;

/// What every request an application sends is held to.
///
/// One value for all of it, so that what an application may reach is read in
/// one place. Its fields are public: a policy is usually written as
/// `Policy { connect, ..Policy::STANDARD }`. [`Egress`](crate::Egress) holds a
/// request to what is decided before it is sent, and the adapter that sends
/// it keeps the rest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Policy {
    /// How long a connection may take to open, its TLS handshake included.
    pub connect: Timeout,
    /// How long a request may go with nothing coming back once it is sent:
    /// until the head of its answer, its own body sent meanwhile, and
    /// between two parts of the answer's body.
    ///
    /// It holds whether there is a [`total`](Self::total) or not, so a
    /// service that goes quiet is given up on, and a request with no total
    /// is still held to a timer: it may take as long as its answer keeps
    /// coming, and no longer than this between two parts of it. It is a
    /// [`Timeout`], so it is never missing and never none.
    pub idle: Timeout,
    /// How long a request may take, from sending it to the end of its
    /// answer, or no limit on the whole where there is none. A redirect
    /// that is followed is a request of its own, which a
    /// [`deadline`](Self::deadline) holds with the rest.
    ///
    /// None is for a request whose answer takes as long as the service
    /// holds it, a long poll or a stream of events, which
    /// [`without_total`](Self::without_total) sets. Such a request is still
    /// held to [`connect`](Self::connect) and [`idle`](Self::idle), which no
    /// policy is without, so it never waits for ever on a service that has
    /// stopped answering; an answer that keeps coming is read until it ends
    /// or reaches the body's ceiling.
    pub total: Option<Timeout>,
    /// How long everything one request comes to may take, or no limit where
    /// there is none, as is the standard: every lookup, every redirect it
    /// follows and every body read, to the end of the last answer.
    ///
    /// Without one, a request that follows redirects may take its
    /// [`total`](Self::total) for each, and a lookup beside it. The client
    /// is given up on where the time passes, on the timer of the resolver
    /// the policy looks names up through, and the request fails as timed
    /// out, saying [`DEADLINE_PASSED`](Self::DEADLINE_PASSED). An adapter
    /// that has no timer to give a request up by refuses a policy with one,
    /// as [`HostedError::Deadline`](crate::HostedError::Deadline).
    ///
    /// It is a request's: a dial and a WebSocket's handshake are held to
    /// [`connect`](Self::connect).
    pub deadline: Option<Timeout>,
    /// The most bytes of a response's body that are read, and never more than
    /// [`MOST_BODY_BYTES`](Self::MOST_BODY_BYTES). A request may ask for less;
    /// one that asks for no ceiling of its own reads this many, more than
    /// [`Request::MOST`](lunarlight_http::Request::MOST) or less.
    pub body_most: usize,
    /// The most bytes of a response's body that are read where it is
    /// [streamed](lunarlight_http::StreamedHttp), handed over as it arrives
    /// and held by nobody: as many as a whole body's by default, and as many
    /// as the policy says, with no ceiling above it. A film is longer than
    /// any body a process should hold, so this is a limit of its own.
    pub streamed_most: usize,
    /// The proxy requests and connections go through.
    pub proxy: Proxy,
    /// Where the user and the password in a proxy's URL, which HTTP Basic
    /// writes, may be sent: to a proxy reached over TLS alone, the standard,
    /// or to one reached in the clear as well. [`ProxyCredentials`] says
    /// what each costs. The field is named for the scheme rather than for
    /// what it guards, as it holds a choice and no credential.
    pub proxy_basic: ProxyCredentials,
    /// The certificate authorities trusted beside the public ones.
    pub roots: Option<Roots>,
    /// Where a request may lead.
    pub outward: Outward,
    /// The certificates accepted, in place of any an authority signed.
    ///
    /// A client with pins reaches HTTPS alone, trusts no root, takes no proxy
    /// from the environment and follows no redirect. A pinned certificate is
    /// still held to its dates, and not to the name it is for. An empty list
    /// accepts no certificate at all: a list that came out empty is a
    /// mistake, and reading it as no pins would trust every authority there
    /// is.
    pub pins: Option<Vec<Pin>>,
    /// The most redirects followed for one request. With none, a redirect is
    /// the answer. A request sent through
    /// [`Egress::following`](crate::Egress::following) follows as its
    /// [`Origins`](crate::Origins) say instead.
    pub redirects: u8,
    /// The only hosts a request may lead to, or any host where there is no
    /// list.
    ///
    /// Checked on the first request and on every redirect it follows, before
    /// any name is looked up, so a host that is not listed is not even asked
    /// about. It narrows [`outward`](Self::outward) and never widens it: a
    /// listed host that leads inward is still refused where that is.
    /// [`Hosts`] says how a host is matched.
    pub hosts: Option<Hosts>,
    /// Whether a special-use name is refused or looked up, where internal
    /// addresses are not allowed. [`SpecialUse`] says which names are.
    pub special_use: SpecialUse,
    /// The hosts of one label, such as `db` or `localhost`, a request may
    /// lead to where internal addresses are not allowed; every other name of
    /// one label is refused unasked. [`OneLabel`] says what naming one lets
    /// through.
    pub one_label: OneLabel,
    /// The certificate shown to a service that asks who connects, on every
    /// TLS connection, a request's and a stream's alike.
    pub identity: Option<Identity>,
    /// This host's own addresses, which no request or connection may lead
    /// to, whatever [`outward`](Self::outward) allows.
    ///
    /// A host's public address is out on the internet, so no class of
    /// address catches it, yet a request to it comes back to the host it was
    /// sent from, through its front door: a URL somebody else wrote turns the
    /// host on itself, past whatever trusts only callers from outside, and a
    /// proxy asked for a tunnel to itself loops. The caller names them, from
    /// its configuration or what its platform says, since nothing here looks
    /// them up. An address is matched by where a connection to it ends, as
    /// its class is judged: an IPv6 address that carries an IPv4 one,
    /// mapped, translated, through NAT64 or 6to4 among them, as the IPv4
    /// address it carries, whichever of the two is written here.
    ///
    /// Each address a request or a connection is held to is matched, and the
    /// host where it is written as an address. A name is matched by what it
    /// is looked up as, so where nothing is looked up, where
    /// [names go unchecked](Outward::NamesUnchecked) or
    /// [internal addresses are allowed](Outward::InternalAllowed), a name
    /// that leads here is not caught.
    pub own: Vec<IpAddr>,
    /// The headers of an answer whose values are shown where the answer is
    /// printed, in a log say; every other is redacted. [`ShownHeaders`] says
    /// what none of them shows.
    pub shown: ShownHeaders,
}

impl Policy {
    /// The most bytes of a response's body read where nothing says otherwise.
    pub const BODY: usize = 32 << 20;
    /// The most bytes of a response's body a policy may let a request read,
    /// whatever it says: four times the default, so a typing mistake in a
    /// configuration cannot have a process hold more than it has.
    pub const MOST_BODY_BYTES: usize = Self::BODY * 4;
    /// Why a request was given up on whose service sent nothing back for
    /// longer than [`idle`](Self::idle): what every adapter says, so that a
    /// timeout reads the same whichever one sent the request.
    pub const IDLE_PASSED: &str =
        "nothing came back in the time the policy gives between two parts";
    /// Why a request was given up on that took longer than its
    /// [`total`](Self::total): what every adapter says, so that a timeout
    /// reads the same whichever one sent the request.
    pub const TOTAL_PASSED: &str = "it was not answered in the time the policy gives";
    /// Why a request was given up on that took longer than the policy's
    /// [`deadline`](Self::deadline), whichever adapter sent it.
    pub const DEADLINE_PASSED: &str =
        "it was not answered, with every redirect it followed, by the policy's deadline";
    /// Why a connection was given up on that did not open within
    /// [`connect`](Self::connect): what every adapter says, so that a
    /// timeout reads the same whichever one opened it.
    pub const CONNECT_PASSED: &str = "it did not open in time";
    /// The policy where nothing says otherwise: the internet alone, directly,
    /// on the word of the public authorities, with no redirect followed.
    pub const STANDARD: Self = Self {
        connect: Timeout::seconds::<10>(),
        idle: Timeout::seconds::<30>(),
        total: Some(Timeout::seconds::<30>()),
        deadline: None,
        body_most: Self::BODY,
        streamed_most: Self::BODY,
        proxy: Proxy::Direct,
        proxy_basic: ProxyCredentials::OverTls,
        roots: None,
        outward: Outward::Only,
        pins: None,
        redirects: 0,
        hosts: None,
        special_use: SpecialUse::Refused,
        one_label: OneLabel::NONE,
        identity: None,
        own: Vec::new(),
        shown: ShownHeaders::STANDARD,
    };

    /// The policy with no limit on how long a request takes as a whole,
    /// for a waiting call: a long poll, or a stream of events, whose answer
    /// takes as long as the service holds it.
    ///
    /// It keeps [`connect`](Self::connect) and [`idle`](Self::idle), which
    /// every policy has: a connection still opens within the one, and
    /// nothing may go longer than the other without coming back, so set
    /// the idle past the longest the service stays quiet, its longest hold
    /// or the time between two of its heartbeats. A waiting call is a
    /// policy of its own, as a request any other way is better given up on
    /// as a whole.
    ///
    /// ```
    /// use lunarlight_egress::{Policy, Timeout};
    ///
    /// let waiting = Policy::STANDARD
    ///     .idle(Timeout::seconds::<90>())
    ///     .without_total();
    /// assert_eq!(waiting.total, None);
    /// assert_eq!(waiting.connect, Policy::STANDARD.connect);
    /// ```
    #[must_use]
    pub fn without_total(self) -> Self {
        Self {
            total: None,
            ..self
        }
    }

    /// The policy with a request let go `idle` with nothing coming back,
    /// as [`idle`](Self::idle) says.
    #[must_use]
    pub fn idle(self, idle: Timeout) -> Self {
        Self { idle, ..self }
    }

    /// The policy with everything one request comes to, its redirects and
    /// its body among it, done within `deadline`, as
    /// [`deadline`](Self::deadline) says.
    ///
    /// ```
    /// use lunarlight_egress::{Policy, Timeout};
    ///
    /// let policy = Policy { redirects: 3, ..Policy::STANDARD }
    ///     .deadline(Timeout::seconds::<20>());
    /// assert_eq!(policy.deadline, Some(Timeout::seconds::<20>()));
    /// ```
    #[must_use]
    pub fn deadline(self, deadline: Timeout) -> Self {
        Self {
            deadline: Some(deadline),
            ..self
        }
    }

    /// The longest a request waits for any one part of its answer: the
    /// [`idle`](Self::idle), or the [`total`](Self::total) where it is
    /// shorter, as no part may take longer than the whole. It is for an
    /// adapter whose host waits for each part on a timer of its own.
    #[must_use]
    pub fn longest_wait(&self) -> Timeout {
        self.total.map_or(self.idle, |total| {
            std::cmp::min_by_key(total, self.idle, |timeout| timeout.get())
        })
    }

    /// The policy with a request let lead where `outward` says.
    ///
    /// Where a request may lead is one setting, so it is said once:
    /// [`Outward::Only`], the standard, refuses a host that stands for any
    /// internal address, and is for a URL anybody else may choose;
    /// [`Outward::NamesUnchecked`] judges only what the URL itself says, and
    /// is for a host that looks names up itself and cannot be told where to
    /// connect; and [`Outward::InternalAllowed`] refuses nothing for where it
    /// leads, and is for a stack that calls its own services. Each variant
    /// says what it keeps and what it does not. An application that sends
    /// both a URL somebody else chose and a request to its own services has
    /// two policies, since no one setting is right for both.
    #[must_use]
    pub fn outward(self, outward: Outward) -> Self {
        Self { outward, ..self }
    }

    /// The policy with a special-use name looked up as any other name is,
    /// and judged by the addresses it stands for.
    ///
    /// For a name such as `example.com`, which a resolver on the internet
    /// does answer for. A name that leads inward is still refused by where
    /// it leads, where the policy refuses that, and `localhost` and the
    /// names beneath it are judged as this machine's address, which they
    /// are on every machine, and never asked about.
    ///
    /// Where [names go unchecked](Outward::NamesUnchecked) nothing is looked
    /// up, so such a name is refused there whatever this says, and
    /// [`Egress::hosted`](crate::Egress::hosted) refuses a policy that says
    /// it.
    #[must_use]
    pub fn special_use_looked_up(self) -> Self {
        Self {
            special_use: SpecialUse::LookedUp,
            ..self
        }
    }

    /// The policy with a request let lead to the hosts of one label `hosts`
    /// names, wherever they are, this network and this machine included.
    ///
    /// Where a policy lets requests out on the internet alone, a name of one
    /// label is refused before anyone is asked what it stands for. A named
    /// one is looked up, and `localhost` is this machine's address without
    /// being asked about; what it stands for is what the request is held
    /// to, and is not judged for being internal. The policy's
    /// [`hosts`](Self::hosts) and [`own`](Self::own) hold for it as for any
    /// other. Where names go unchecked it passes as it is written, and where
    /// internal addresses are allowed every name does.
    ///
    /// ```
    /// use lunarlight_egress::{OneLabel, Policy};
    ///
    /// let policy = Policy::STANDARD.one_label(OneLabel::new(["db"])?);
    /// assert!(policy.one_label.iter().eq(["db"]));
    /// # Ok::<(), lunarlight_egress::NotAHost>(())
    /// ```
    #[must_use]
    pub fn one_label(self, hosts: OneLabel) -> Self {
        Self {
            one_label: hosts,
            ..self
        }
    }

    /// How it takes the names no resolver on the internet answers for.
    pub(crate) const fn names(&self) -> Names<'_> {
        Names {
            special_use: self.special_use,
            one_label: &self.one_label,
        }
    }

    /// The policy with the user and the password in a proxy's URL sent to
    /// a proxy at an `http` URL too, in the clear.
    ///
    /// **Whoever reads the network between this host and the proxy reads
    /// them**, as HTTP Basic writes them, which hides nothing, and may reach
    /// the proxy as this host does from then on. It is for a proxy that is
    /// reached over no TLS at all and asks who connects, on a network whose
    /// owner trusts it with the credential. Without it, an adapter refuses
    /// such a proxy when it is built, whether the policy or the environment
    /// names it. A proxy at an `https` URL is told them over its TLS either
    /// way.
    #[must_use]
    pub fn proxy_credentials_in_the_clear(self) -> Self {
        Self {
            proxy_basic: ProxyCredentials::InTheClear,
            ..self
        }
    }

    /// The policy with requests let through to `hosts` alone.
    #[must_use]
    pub fn only(self, hosts: Hosts) -> Self {
        Self {
            hosts: Some(hosts),
            ..self
        }
    }

    /// The policy with a request or a connection to any of `addresses`,
    /// this host's own, refused. [`own`](Self::own) says how they are
    /// matched.
    #[must_use]
    pub fn own(self, addresses: impl IntoIterator<Item = IpAddr>) -> Self {
        Self {
            own: addresses.into_iter().collect(),
            ..self
        }
    }

    /// The policy with the headers of an answer that are shown where it is
    /// printed being those of `shown`, as [`shown`](Self::shown) says.
    ///
    /// ```
    /// use lunarlight_egress::Policy;
    /// use lunarlight_http::ShownHeaders;
    ///
    /// let shown = ShownHeaders::STANDARD.with("X-Request-Id")?;
    /// let policy = Policy::STANDARD.showing(shown);
    /// assert!(policy.shown.shows("x-request-id"));
    /// # Ok::<(), lunarlight_http::ShownHeadersError>(())
    /// ```
    #[must_use]
    pub fn showing(self, shown: ShownHeaders) -> Self {
        Self { shown, ..self }
    }

    /// Whether `address` is one of this host's own: whether a connection to
    /// it ends where one to an own address does. Judged as it is written, a
    /// NAT64 or 6to4 address that carries the host's own IPv4 one would
    /// reach the host through its translator or its relay.
    pub(crate) fn is_own(&self, address: IpAddr) -> bool {
        let address = ends_at(address);
        self.own.iter().any(|own| ends_at(*own) == address)
    }

    /// The most bytes of a response's body this policy lets a request read.
    #[must_use]
    pub fn reads(&self) -> usize {
        self.body_most.min(Self::MOST_BODY_BYTES)
    }

    /// The policy with at most `bytes` read of a body that is streamed, as
    /// [`streamed_most`](Self::streamed_most) says.
    #[must_use]
    pub fn streaming(self, bytes: usize) -> Self {
        Self {
            streamed_most: bytes,
            ..self
        }
    }

    /// The most redirects this policy follows, which is none where
    /// certificates are pinned.
    #[must_use]
    pub const fn follows(&self) -> u8 {
        self.follows_at_most(self.redirects)
    }

    /// The most redirects a request that may follow `most` of them follows
    /// under this policy, which is none where certificates are pinned.
    #[must_use]
    pub(crate) const fn follows_at_most(&self, most: u8) -> u8 {
        match self.pins {
            Some(_) => 0,
            None => most,
        }
    }

    /// The proxy this policy's requests go through, which is never one the
    /// environment names where certificates are pinned.
    #[must_use]
    pub const fn through(&self) -> &Proxy {
        match (&self.proxy, &self.pins) {
            (Proxy::Environment, Some(_)) => &Proxy::Direct,
            (proxy, _) => proxy,
        }
    }
}

impl Default for Policy {
    fn default() -> Self {
        Self::STANDARD
    }
}

/// Where a request may lead, which [`Policy::outward`] sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outward {
    /// Out on the internet only: a host that stands for any internal address
    /// is refused.
    ///
    /// Each name is looked up once, every address it stands for is judged,
    /// and the request is held to the addresses that were, so a name that
    /// answers differently the second time it is asked leads nowhere new.
    /// It is the standard, and the one for a URL anybody else may choose.
    Only,
    /// Out on the internet as far as the URL itself says: an internal address
    /// written as the host is refused, and so is a special-use name,
    /// `localhost` among them, whatever [`SpecialUse`] says.
    ///
    /// **A name that leads inward is not caught.** Nobody asks what it stands
    /// for, so `https://anything.example/` reaches an internal address if its
    /// owner points it at one. What a request may then reach is for the
    /// host's own network to decide.
    ///
    /// It is for a host that looks names up itself and gives an application
    /// no way to look a name up and connect to what was found, as a Worker
    /// and a Spin component are. An adapter that can do better refuses it.
    NamesUnchecked,
    /// Anywhere, the network this process is on included: nothing is
    /// refused for where it leads but by [`Policy::hosts`] and
    /// [`Policy::own`], as each says, and no name is looked up.
    ///
    /// It is for a stack that calls its own services, loopback and the
    /// private network among them. A URL anybody else may choose must not be
    /// sent under it.
    InternalAllowed,
}

impl Outward {
    /// Every place a policy may let a request lead.
    pub const ALL: [Self; 3] = [Self::Only, Self::NamesUnchecked, Self::InternalAllowed];

    /// Its name, in `snake_case`, as a vector and every language write it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Only => "only",
            Self::NamesUnchecked => "names_unchecked",
            Self::InternalAllowed => "internal_allowed",
        }
    }
}

// `Outward::named`, the place a policy written as text names, and
// `Outward::nearest`, the one a misspelt name most likely meant.
lunarlight_named::named!(Outward);

/// Whether a request may lead to a special-use name, where internal
/// addresses are not allowed.
///
/// A special-use name is one of IANA's registry of special-use domain
/// names, such as `localhost`, `printer.local` or `api.example`, or
/// `internal`, or a customary name of a local network, `lan` or
/// `localdomain`, or a name under any of them, as `lunarlight_http::host`
/// answers it. No resolver on the internet answers for one, so it leads
/// somewhere near or nowhere, and asking a resolver for it tells whoever
/// listens which internal names were tried. Where a policy allows internal
/// addresses, it allows these names too, and where it leaves names unchecked
/// it refuses them whatever this says, since nothing is looked up there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SpecialUse {
    /// Refused as it is written, before anyone is asked what it stands for.
    #[default]
    Refused,
    /// Looked up as any other name is, and judged by the addresses it
    /// stands for.
    LookedUp,
}

impl SpecialUse {
    /// Every way a policy may take a special-use name.
    pub const ALL: [Self; 2] = [Self::Refused, Self::LookedUp];

    /// Its name, in `snake_case`, as a vector and every language write it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Refused => "refused",
            Self::LookedUp => "looked_up",
        }
    }
}

// `SpecialUse::named`, the way a policy written as text takes a special-use
// name, and `SpecialUse::nearest`, the one a misspelt name most likely meant.
lunarlight_named::named!(SpecialUse);

/// The proxy requests and connections go through.
///
/// A proxy asked for a name resolves it itself, so the addresses a request
/// was checked for are not the ones it ends up at. An adapter that asks its
/// proxy for names therefore takes a policy that names one only where it
/// allows internal addresses, and leaves keeping requests out of them to the
/// proxy. A connection goes through it as a tunnel, which HTTP's `CONNECT`
/// asks the proxy for, so what is said over it is the proxy's to carry and
/// not to read; an adapter that asks for the tunnel to the address it
/// checked keeps the policy through the proxy, and takes one whatever it
/// says of internal addresses.
///
/// A user and a password in a proxy's URL are a secret, which no policy
/// sends in the clear unasked: an adapter sends them to a proxy reached over
/// TLS, and refuses at build a proxy at an `http` URL that carries a user,
/// whether the policy or the environment names it, unless the policy sends
/// them in the clear, as [`ProxyCredentials`] says. An adapter that cannot
/// give a proxy at all refuses every one.
#[derive(Clone, PartialEq, Eq)]
pub enum Proxy {
    /// None, whatever the environment says.
    Direct,
    /// The one the environment names, as `HTTPS_PROXY` and `NO_PROXY` do.
    Environment,
    /// The one at this http or https URL.
    At(SecretText),
}

/// The proxy's URL without its credentials: a user and a password are written
/// into one, and may be given as plain text.
impl fmt::Debug for Proxy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Direct => f.write_str("Direct"),
            Self::Environment => f.write_str("Environment"),
            Self::At(url) => f
                .debug_tuple("At")
                .field(&url.without_credentials())
                .finish(),
        }
    }
}

/// Where the user and the password in a proxy's URL may be sent, which
/// [`Policy::proxy_credentials_in_the_clear`] sets.
///
/// They are a secret, and HTTP Basic, which they are written as, hides
/// nothing of them, so a proxy reached in the clear shows them to whoever
/// reads the network on the way to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ProxyCredentials {
    /// To a proxy reached over TLS alone: a proxy at an `http` URL that
    /// carries a user is refused when an adapter is built, whether the
    /// policy or the environment names it.
    #[default]
    OverTls,
    /// To a proxy at an `http` URL as well, in the clear: for a proxy that
    /// is reached over no TLS and asks who connects. Whoever reads the
    /// network on the way to the proxy reads them.
    InTheClear,
}

/// Certificate authorities trusted beside the public ones.
#[derive(Clone, PartialEq, Eq)]
pub struct Roots {
    /// Where they were read from, as an error names it.
    pub origin: String,
    /// Their certificates, in PEM.
    pub pem: String,
}

/// Where they were read from, and the length of their PEM: kilobytes of
/// base64 say nothing in a log line that prints a policy, as
/// [`Identity`](crate::Identity)'s chain says nothing either.
impl fmt::Debug for Roots {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Roots")
            .field("origin", &self.origin)
            .field(
                "pem",
                &format_args!(
                    "{} {}",
                    self.pem.len(),
                    if self.pem.len() == 1 { "byte" } else { "bytes" }
                ),
            )
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn roots_print_where_they_were_read_from_and_how_long_their_pem_is() {
        let roots = |pem: &str| Roots {
            origin: "ca.pem".to_owned(),
            pem: pem.to_owned(),
        };
        assert_eq!(
            format!("{:?}", roots("-----BEGIN CERTIFICATE-----")),
            r#"Roots { origin: "ca.pem", pem: 27 bytes }"#
        );
        assert_eq!(
            format!("{:?}", roots("x")),
            r#"Roots { origin: "ca.pem", pem: 1 byte }"#
        );
    }

    #[test]
    fn the_standard_policy_is_the_internet_directly_and_bounded() {
        assert_eq!(
            Policy::default(),
            Policy {
                connect: Timeout::new(Duration::from_secs(10)).unwrap(),
                idle: Timeout::new(Duration::from_secs(30)).unwrap(),
                total: Some(Timeout::new(Duration::from_secs(30)).unwrap()),
                deadline: None,
                body_most: 33_554_432,
                streamed_most: 33_554_432,
                proxy: Proxy::Direct,
                proxy_basic: ProxyCredentials::OverTls,
                roots: None,
                outward: Outward::Only,
                pins: None,
                redirects: 0,
                hosts: None,
                special_use: SpecialUse::Refused,
                one_label: OneLabel::NONE,
                identity: None,
                own: Vec::new(),
                shown: ShownHeaders::STANDARD,
            }
        );
    }

    #[test]
    fn a_policy_without_a_total_keeps_its_connect_and_its_idle() {
        let minute = Timeout::seconds::<60>();
        let policy = Policy {
            redirects: 3,
            ..Policy::STANDARD
        };
        let waiting = policy.clone().idle(minute).without_total();
        assert_eq!(
            waiting,
            Policy {
                idle: minute,
                total: None,
                ..policy
            }
        );
        assert_eq!(waiting.connect, Policy::STANDARD.connect);
    }

    #[test]
    fn a_deadline_changes_nothing_else() {
        let policy = Policy {
            redirects: 3,
            ..Policy::STANDARD
        };
        let deadline = Timeout::seconds::<20>();
        assert_eq!(
            policy.clone().deadline(deadline),
            Policy {
                deadline: Some(deadline),
                ..policy
            }
        );
    }

    #[test]
    fn the_longest_wait_is_the_idle_or_a_shorter_total() {
        let seconds = |seconds| Timeout::new(Duration::from_secs(seconds)).unwrap();
        let waits = |idle, total: Option<u64>| {
            Policy {
                idle: seconds(idle),
                total: total.map(seconds),
                ..Policy::STANDARD
            }
            .longest_wait()
        };
        assert_eq!(waits(30, Some(30)), seconds(30));
        assert_eq!(waits(30, Some(10)), seconds(10));
        assert_eq!(waits(30, Some(31)), seconds(30));
        assert_eq!(waits(30, None), seconds(30));
        assert_eq!(Policy::STANDARD.longest_wait(), seconds(30));
    }

    #[test]
    fn naming_its_own_addresses_changes_nothing_else() {
        let policy = Policy {
            redirects: 3,
            ..Policy::STANDARD
        };
        let own = [IpAddr::from([192, 88, 99, 10]), "2000::7".parse().unwrap()];
        assert_eq!(
            policy.clone().own(own),
            Policy {
                own: own.to_vec(),
                ..policy
            }
        );
    }

    #[test]
    fn an_own_address_is_matched_as_it_is_and_mapped_into_ipv6() {
        let policy = Policy::STANDARD.own([IpAddr::from([192, 88, 99, 10])]);
        let mapped: IpAddr = "::ffff:192.88.99.10".parse().unwrap();
        assert!(policy.is_own(IpAddr::from([192, 88, 99, 10])));
        assert!(policy.is_own(mapped));
        assert!(!policy.is_own(IpAddr::from([192, 88, 99, 11])));
        let mapped_own = Policy::STANDARD.own([mapped]);
        assert!(mapped_own.is_own(IpAddr::from([192, 88, 99, 10])));
        assert!(!Policy::STANDARD.is_own(IpAddr::from([192, 88, 99, 10])));
    }

    #[test]
    fn an_own_address_is_matched_in_every_form_that_carries_it() {
        let policy = Policy::STANDARD.own([IpAddr::from([192, 88, 99, 10])]);
        for carried in [
            "64:ff9b::c058:630a",
            "2002:c058:630a::1",
            "::ffff:0:c058:630a",
            // Teredo's client, the last 32 bits inverted.
            "2001:0:4136:e378:8000:63bf:3fa7:9cf5",
        ] {
            assert!(policy.is_own(carried.parse().unwrap()), "{carried}");
        }
        assert!(!policy.is_own("64:ff9b::c058:630b".parse().unwrap()));
        // Written in a carrying form, an own address is matched alike.
        let nat64 = Policy::STANDARD.own(["64:ff9b::c058:630a".parse().unwrap()]);
        assert!(nat64.is_own(IpAddr::from([192, 88, 99, 10])));
        assert!(nat64.is_own("2002:c058:630a::7".parse().unwrap()));
        let six: IpAddr = "2000::7".parse().unwrap();
        assert!(Policy::STANDARD.own([six]).is_own(six));
        assert!(
            !Policy::STANDARD
                .own([six])
                .is_own("2000::8".parse().unwrap())
        );
    }

    #[test]
    fn looking_special_use_names_up_changes_nothing_else() {
        let policy = Policy {
            redirects: 3,
            ..Policy::STANDARD
        };
        assert_eq!(
            policy.clone().special_use_looked_up(),
            Policy {
                special_use: SpecialUse::LookedUp,
                ..policy
            }
        );
        assert_eq!(SpecialUse::default(), SpecialUse::Refused);
    }

    #[test]
    fn naming_hosts_of_one_label_changes_nothing_else() {
        let policy = Policy {
            redirects: 3,
            ..Policy::STANDARD
        };
        let one_label = OneLabel::new(["db"]).unwrap();
        assert_eq!(
            policy.clone().one_label(one_label.clone()),
            Policy {
                one_label,
                ..policy
            }
        );
    }

    #[test]
    fn sending_proxy_credentials_in_the_clear_changes_nothing_else() {
        let policy = Policy {
            redirects: 3,
            ..Policy::STANDARD
        };
        assert_eq!(
            policy.clone().proxy_credentials_in_the_clear(),
            Policy {
                proxy_basic: ProxyCredentials::InTheClear,
                ..policy
            }
        );
        assert_eq!(ProxyCredentials::default(), ProxyCredentials::OverTls);
    }

    #[test]
    fn setting_where_a_request_leads_changes_nothing_else() {
        let policy = Policy {
            redirects: 3,
            ..Policy::STANDARD
        };
        for outward in Outward::ALL {
            assert_eq!(
                policy.clone().outward(outward),
                Policy {
                    outward,
                    ..policy.clone()
                }
            );
        }
    }

    #[test]
    fn where_a_request_leads_is_set_once_and_the_last_setting_holds() {
        let unchecked = Policy::STANDARD.outward(Outward::NamesUnchecked);
        let internal = unchecked.outward(Outward::InternalAllowed);
        assert_eq!(internal.outward, Outward::InternalAllowed);
        assert_eq!(internal.outward(Outward::Only), Policy::STANDARD);
    }

    #[test]
    fn each_place_a_request_may_lead_is_named_once() {
        let names = Outward::ALL.map(Outward::name);
        assert_eq!(names, ["only", "names_unchecked", "internal_allowed"]);
        for outward in Outward::ALL {
            assert_eq!(Outward::named(outward.name()), Some(outward));
        }
        assert_eq!(Outward::named("Only"), None);
        assert_eq!(Outward::named(""), None);
    }

    #[test]
    fn each_way_of_taking_a_special_use_name_is_named_once() {
        let names = SpecialUse::ALL.map(SpecialUse::name);
        assert_eq!(names, ["refused", "looked_up"]);
        for special_use in SpecialUse::ALL {
            assert_eq!(SpecialUse::named(special_use.name()), Some(special_use));
        }
        assert_eq!(SpecialUse::named("Refused"), None);
        assert_eq!(SpecialUse::named(""), None);
        assert_eq!(SpecialUse::nearest("looked-up"), Some(SpecialUse::LookedUp));
    }

    #[test]
    fn listing_hosts_changes_nothing_else() {
        let policy = Policy {
            redirects: 3,
            ..Policy::STANDARD
        };
        let hosts = Hosts::new(["api.example"]).unwrap();
        assert_eq!(
            policy.clone().only(hosts.clone()),
            Policy {
                hosts: Some(hosts),
                ..policy
            }
        );
    }

    #[test]
    fn no_policy_reads_more_than_four_times_the_default() {
        let reading = |body_most| Policy {
            body_most,
            ..Policy::STANDARD
        };
        assert_eq!(reading(4).reads(), 4);
        assert_eq!(reading(134_217_728).reads(), 134_217_728);
        assert_eq!(reading(134_217_729).reads(), 134_217_728);
    }

    #[test]
    fn a_streamed_body_has_a_limit_of_its_own_and_no_ceiling() {
        let film = Policy::STANDARD.streaming(usize::MAX);
        assert_eq!(film.streamed_most, usize::MAX);
        assert_eq!(film.reads(), Policy::BODY);
    }

    #[test]
    fn a_pinned_policy_follows_nothing_and_takes_no_proxy_from_the_environment() {
        let unpinned = Policy {
            proxy: Proxy::Environment,
            redirects: 3,
            ..Policy::STANDARD
        };
        assert_eq!(unpinned.follows(), 3);
        assert_eq!(unpinned.follows_at_most(5), 5);
        assert_eq!(unpinned.through(), &Proxy::Environment);

        let pinned = Policy {
            pins: Some(Vec::new()),
            ..unpinned
        };
        assert_eq!(pinned.follows(), 0);
        assert_eq!(pinned.follows_at_most(5), 0);
        assert_eq!(pinned.through(), &Proxy::Direct);

        let named = Proxy::At(SecretText::plain("http://proxy.example:3128"));
        let pinned = Policy {
            proxy: named.clone(),
            ..pinned
        };
        assert_eq!(pinned.through(), &named);
    }

    /// An answer received under the policy shows what it was told to, and
    /// nothing else, and the rest of the policy holds as it did.
    #[test]
    fn an_answer_shows_the_headers_the_policy_names_and_no_other() {
        let received = [("X-Served-By", "edge-3"), ("Content-Type", "text/plain")];
        let shown = |policy: &Policy| {
            lunarlight_http::Headers::received_showing(received, &policy.shown).to_string()
        };
        let strict = Policy::STANDARD.outward(Outward::InternalAllowed);
        assert_eq!(
            shown(&strict),
            "X-Served-By: [REDACTED]\nContent-Type: text/plain"
        );
        let named = ShownHeaders::NONE.with("X-Served-By").unwrap();
        let naming = strict.clone().showing(named);
        assert_eq!(
            shown(&naming),
            "X-Served-By: edge-3\nContent-Type: [REDACTED]"
        );
        assert_eq!(naming.showing(ShownHeaders::STANDARD), strict);
    }

    #[test]
    fn a_proxy_is_shown_without_a_login_given_as_plain_text() {
        let shown = |proxy| {
            let policy = Policy {
                proxy,
                ..Policy::STANDARD
            };
            format!("{policy:?}")
        };
        let login = ["ana:hunter", "2"].concat();
        let at = shown(Proxy::At(
            format!("http://{login}@proxy.example:3128").into(),
        ));
        assert!(
            at.contains(r#"proxy: At("http://[REDACTED]@proxy.example:3128")"#),
            "{at}"
        );
        assert!(shown(Proxy::Direct).contains("proxy: Direct"));
        assert!(shown(Proxy::Environment).contains("proxy: Environment"));
    }
}
