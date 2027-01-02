//! Layer 3, edges: the policy an outbound request or connection must pass
//! before any client makes it.
//!
//! A URL that a user or a remote service supplied can point at the inside of
//! the network: a metadata endpoint, a loopback admin port, a private address
//! spelled as a decimal number. The policy resolves a name once, refuses the
//! request if any address is internal, and writes the addresses it checked
//! onto the request, so the client connects to what was checked and to
//! nothing else.
//!
//! It also carries the timeouts, the body ceiling, the certificate pins, the
//! redirect rule, where there is one, the list of the only hosts a request
//! may lead to, and the host's own addresses, which nothing may lead back
//! to.
//!
//! A request whose name leads inside is refused before anything is sent:
//!
//! ```
//! use std::net::IpAddr;
//!
//! use lunarlight_egress::{Egress, Policy};
//! use lunarlight_http::{Http, Method, Request, UnansweredKind};
//! use lunarlight_testkit::{FakeResolver, ScriptedHttp, answered};
//!
//! // The client the policy wraps, and a resolver that answers as DNS would.
//! let client = ScriptedHttp::default();
//! let inside: IpAddr = "10.0.0.5".parse()?;
//! let resolver = FakeResolver::default().with("hooks.example", [inside]);
//! let egress = Egress::new(&client, resolver, Policy::STANDARD);
//!
//! let request = Request::new(Method::Get, "https://hooks.example/ping".into());
//! let refused = answered(egress.send(request))?.unwrap_err();
//! assert_eq!(refused.unanswered(), UnansweredKind::Refused);
//! assert!(client.sent().is_empty(), "nothing reached the client");
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! What is here:
//!
//! - [`Egress`], which wraps any [`Http`](lunarlight_http::Http) and is one
//!   itself: every request it sends has passed the policy. It is a
//!   `lunarlight_socket` `Dialer` and `WebSockets` in the same way, where
//!   what it wraps is one: a dial and a WebSocket's handshake pass the same
//!   checks, and every connection it hands out writes no secret before it
//!   is secured. A dial and a handshake are held to the policy's
//!   `connect` once, the lookup of the name and the opening together, on
//!   the resolver's [`Timer`]; a request's lookup is held to it too, timed
//!   on the resolver's [`Clock`], and the request carries what is left as
//!   its own `connect`, or the caller's where that is shorter; one held
//!   to no address carries the caller's, at most the policy's, or none.
//!   [`Egress::dialing`] and [`Egress::opening`] are those checks alone, for an
//!   application that judges a place before it keeps it, or that makes the
//!   connection itself.
//! - [`Policy`], what a request may do, with [`Timeout`], how long a
//!   connection, a request or a pause in its answer is waited for, which
//!   is more than no time, `lunarlight_clock`'s, which every adapter holds
//!   its timers to; a waiting call, a long poll or a stream, has no total
//!   ([`Policy::without_total`]) and is still held to the others, and a
//!   deadline ([`Policy::deadline`]) holds a request with every redirect it
//!   follows and the bodies read,
//!   [`Proxy`], with [`ProxyCredentials`], whether a proxy reached in the
//!   clear may be told who asks, which it is not by default, and
//!   [`Policy::proxy_at`], a proxy's URL read as that says, a [`ProxyAt`]
//!   or a [`NotAProxy`] with the [`ProxyFault`] that says why, with
//!   [`environment_proxy`] for what an environment variable names, which
//!   may leave its scheme out, [`Roots`],
//!   [`Pin`], with [`Pin::list`], the pins a list writes one on each
//!   line, so the certificate in use and the next both pass while one is
//!   rotated, or a [`NotAPinList`] with the [`PinListFault`] and the line
//!   that say why,
//!   [`Identity`], the certificate a client shows,
//!   [`Hosts`], the only hosts it may lead to, [`SpecialUse`], whether a
//!   special-use name such as `printer.local` is refused unasked, as it is
//!   by default, and [`OneLabel`], the hosts of one label, such as `db`, it may
//!   lead to wherever they are, each other one being refused unasked.
//! - A body read as it arrives: where the client it wraps is a
//!   `lunarlight_http` `StreamedHttp`, so is [`Egress`], and a [`Keeping`]
//!   and a [`Following`] with it. Each hop is checked as any other, the body
//!   is read to [`Policy::streamed_most`] bytes, a limit of its own, and the
//!   policy's times run on to its end.
//! - [`Policy::IDLE_PASSED`], [`Policy::TOTAL_PASSED`] and
//!   [`Policy::DEADLINE_PASSED`], why a request was given up on, the same
//!   whichever adapter sent it.
//! - [`Egress::keeping`], a client that keeps cookies, a [`Keeping`], in
//!   `lunarlight_http`'s `Jar`: every request, each redirect followed among
//!   them, carries the cookies of its own URL and no other, and the cookies of
//!   every answer are kept as RFC 6265bis lets them be.
//! - [`Origins`], the other origins one request may be redirected to, sent
//!   through [`Egress::following`] as a [`Following`].
//! - A request that carries a secret bound to hosts, as `lunarlight_secret`
//!   binds one, is held to them. [`Egress`] sends it to no other host, and
//!   over `https` alone unless the binding takes plain `http`.
//!   A redirect that leads off those hosts is refused, and not followed
//!   without the secret; what a request began with holds every request
//!   it is led to. The rule is `lunarlight_http`'s
//!   `Request::misdirected_to`, which every client asks before it sends,
//!   and the refusal is the `Misdirected` an `HttpError` keeps.
//!   A dial and a WebSocket's handshake are held to them as well, before
//!   a name is looked up, and [`Egress::dialing`] and [`Egress::opening`]
//!   refuse one as [`InwardError::Misdirected`](outward::InwardError::Misdirected).
//! - [`NotAHost`] and [`NotAnOrigin`], an entry of either list that is
//!   refused, with the [`EntryFault`] that says what is wrong with it. A
//!   host on either list is one every client reaches: an A-label that
//!   writes no name UTS #46 takes, such as `xn--a`, is refused, as
//!   browsers, Node and the Rust clients refuse it.
//! - [`HostedError`] and [`NoResolver`], or [`Timed`] where it has a timer to keep a
//!   deadline by, for a host that looks names up itself,
//!   and so keeps less of a policy, with what every adapter for such a host
//!   says alike: [`held_to_addresses`], the request or the connection it
//!   cannot make, [`counted`], a limit in the unit the host counts in, and
//!   [`timer_millis`], a timeout as a JavaScript timer takes it.
//! - [`Failed`], how far a request an adapter sent got and why no further,
//!   made an `HttpError` where the adapter answers, and [`unopened`], the
//!   error of a connection that did not open in time.
//! - [`as_judged`], a client's reading of the URL it was handed, where it
//!   leads where the policy judged it to: every adapter hands its client the
//!   URL as it was judged, hands [`as_judged`] what the client made of it,
//!   and sends nothing a reader of its own took elsewhere.
//! - [`Tunnels`], what a proxy reads a request for a tunnel with, HTTP's
//!   `CONNECT`: the bytes received read as a [`Tunnel`], a host and a port that
//!   [`Egress::tunnelling`] judges as it judges a dial, and answered with
//!   [`OPENED`] or a [`TunnelError`]'s answer, which says why. A refusal for what
//!   the host stands for, inside, this host's own, nothing or not looked up, is
//!   answered alike, so a client maps no internal name; its `kind` tells the
//!   proxy's log which it was. It is told whom it [`Admits`]: anyone, or
//!   whoever sends one of the [`Login`]s it holds, each a user and a password a
//!   client can send, or [`LoginError`]. [`Tunnels::without_host`] takes a
//!   request without a `Host`, and [`TunnelError::answer_saying`] answers one
//!   refused in the caller's words. It reads and writes no socket: the proxy
//!   connects to the addresses the tunnel is held to, and copies each side to
//!   the other.
//! - [`outward`], the check on its own, for an application that judges an
//!   address before it stores it, and `outward::internal_ranges`, the ranges
//!   it refuses as a list to read.
//! - [`Resolver`], the port a name is looked up through, with
//!   [`DynResolver`] for the caller that needs it as a trait object.
//!
//! With the `problem` feature, which is off by default, an
//! [`InwardError`](outward::InwardError), a tunnel's [`TunnelError`], a [`ResolverError`],
//! a [`NotAHost`], a [`NotAnOrigin`], a [`NotAProxy`], a [`NotAPinList`],
//! and a [`LoginError`] each explain themselves as a
//! `lunarlight_problem::Problem`, and `lunarlight-clock`'s `NoTimeout`, below
//! it, is explained with that crate's own `clock` feature.
//!
//! This crate decides, and neither sends nor connects. A runtime adapter
//! does: `lunarlight-egress-reqwest`, `-fetch` and `-spin` send, and
//! `lunarlight-egress-tokio` connects, so this crate still builds for
//! wasm32.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod destination;
mod egress;
// Written by the generator, and laid out as it lays a file out.
#[cfg(feature = "problem")]
#[rustfmt::skip]
mod explained;
mod failed;
mod hosted;
mod hosts;
mod identity;
mod list;
mod login;
// Written by the generator, and laid out as it lays a file out.
#[rustfmt::skip]
mod messages;
mod misread;
mod one_label;
mod origins;
pub mod outward;
mod pin;
mod pins;
mod policy;
#[cfg(feature = "problem")]
mod problem;
mod proxy;
mod redirect;
mod resolver;
#[cfg(test)]
mod tables;
mod tunnel;

pub use egress::{Egress, Following, Keeping};
pub use failed::{Failed, unopened};
pub use hosted::{HostedError, NoResolver, Timed, counted, held_to_addresses, timer_millis};
pub use hosts::{Hosts, NotAHost};
pub use identity::Identity;
pub use list::EntryFault;
pub use login::{Admits, Login, LoginError};
pub use misread::as_judged;
pub use one_label::OneLabel;
pub use origins::{NotAnOrigin, Origins};
pub use pin::Pin;
pub use pins::{NotAPinList, PinListFault};
pub use policy::{Outward, Policy, Proxy, ProxyCredentials, Roots, SpecialUse};
pub use proxy::{NotAProxy, ProxyAt, ProxyFault, environment_proxy};
pub use resolver::{DynResolver, Resolver, ResolverError};
pub use tunnel::{OPENED, Tunnel, TunnelError, Tunnels};

// What this crate's own signatures name of the crates below it, handed on
// so that a caller names it without a dependency of its own.
pub use lunarlight_clock::{Clock, Timeout, Timer};
pub use lunarlight_ip::Range;

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application says
/// why an address may not be reached, or a policy, a list, a proxy or a
/// tunnel was refused, in its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
