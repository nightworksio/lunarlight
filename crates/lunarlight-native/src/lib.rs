//! Layer 3, edges, host: what the native adapters share, so it is written
//! once.
//!
//! A native server has to bound what each of its clients holds, and a
//! native adapter that speaks TLS has to decide which certificates it
//! accepts and which it shows, and one that holds a connection to a policy
//! has to look names up as this machine does.
//!
//! Each adapter that wrote these for itself would write them a little
//! differently, and a difference in what a client trusts is a hole in
//! whichever trusts more. So they are here, and every native adapter takes
//! them from here.
//!
//! What is here:
//!
//! - [`clients`], the places each client of a server may hold at a time,
//!   counted by its address, and whether an accept failed as its own
//!   client gave up on it. It needs neither TLS nor a runtime, so it is
//!   behind no feature, and a server that ends no TLS takes it alone.
//! - Behind the `tls` feature, which is on by default, [`client`], the
//!   TLS a client speaks, made from plain inputs: an [`Accepting`] says
//!   which certificate authorities are trusted beside Mozilla's
//!   ([`Roots`]), or which certificates are accepted in their place, each
//!   by its [`pin`] and within its dates, and which [`Identity`] is shown
//!   to a service that asks who connects. It fails with a [`TlsError`].
//! - Behind the `tls` feature too, [`server`], the TLS a server speaks: the
//!   certificate it shows, a [`Shown`] another is put in while it serves,
//!   and the certificate it asks its [`Clients`] for, where it asks. No
//!   client is let in on an authority that signs for the public.
//! - Behind the `policy` feature, which is off by default and turns on
//!   `tls`, what an adapter of the `lunarlight_egress` policy takes from
//!   it: `Accepting::of`, the
//!   TLS a policy asks for, and `Accepting::proxy_of`, the TLS its proxy
//!   is reached over, which trusts the policy's roots and neither checks
//!   the host's pins nor shows the host's identity; `Proxies`, the proxies
//!   the policy or the environment names and the hosts `NO_PROXY` reaches
//!   directly, read one way for every adapter, and `Proxied::tunnel`, a
//!   `Link` through one of them as `CONNECT` asks for it, over the
//!   proxy's own TLS where it is reached over TLS; `secure`, TLS with a
//!   host over a link; `unconnected`, why a connection was not made, a
//!   certificate refused told from a time that ran out; `Head`, the head of an HTTP/1.1 answer, read
//!   without taking a byte past it; `BuildError`, why an
//!   adapter cannot be built for a policy, in the same words whichever it
//!   is; and `SystemResolver`, the resolver this machine is configured
//!   with, as the policy's `Resolver`. An adapter that connects where no
//!   policy holds it leaves the feature off, and so brings in no part of
//!   the policy.
//! - Behind the `problem` feature, which is off by default, a `TlsError` and a
//!   `BuildError` explain themselves as a `lunarlight_problem::Problem`.
//!
//! TLS is rustls over aws-lc, never OpenSSL, so a static musl build keeps
//! working, and the Mozilla roots are built in, so no certificate of the
//! machine's is read. Apart from a tunnel, which it opens where an adapter
//! asks for one, this crate opens nothing: an adapter hands it what its
//! own configuration says, and connects.

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

pub mod clients;
#[cfg(feature = "policy")]
mod error;
#[cfg(feature = "policy")]
mod head;
#[cfg(feature = "policy")]
mod link;
// Written by the generator, and laid out as it lays a file out.
#[cfg(feature = "tls")]
#[rustfmt::skip]
mod messages;
#[cfg(all(feature = "problem", feature = "tls"))]
mod problem;
#[cfg(feature = "policy")]
mod proxy;
#[cfg(feature = "policy")]
mod resolver;
#[cfg(feature = "tls")]
mod server;
#[cfg(feature = "tls")]
#[cfg(test)]
mod testing;
#[cfg(feature = "tls")]
mod tls;

#[cfg(feature = "policy")]
pub use error::BuildError;
#[cfg(feature = "policy")]
pub use head::Head;
#[cfg(feature = "policy")]
pub use link::{Link, secure, unconnected};
#[cfg(feature = "policy")]
pub use proxy::{Carrying, Proxied, Proxies};
#[cfg(feature = "policy")]
pub use resolver::SystemResolver;
#[cfg(feature = "tls")]
pub use server::{Clients, Shown, server};
#[cfg(feature = "tls")]
pub use tls::{Accepting, Identity, PIN, Roots, TlsError, client, pin};

/// The files of this crate's catalog, each its name and its text, for
/// `lunarlight_catalog::Catalog::read`. By it an application puts why TLS, or a
/// client a policy asks for, could not be made into its reader's language.
pub const MESSAGES: [(&str, &str); 3] = [
    ("catalog.toml", include_str!("../messages/catalog.toml")),
    ("en.toml", include_str!("../messages/en.toml")),
    ("nl.toml", include_str!("../messages/nl.toml")),
];
