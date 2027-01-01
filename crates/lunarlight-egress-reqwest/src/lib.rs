//! Layer 3, edges, runtime adapter: the egress policy carried out with
//! reqwest, for native hosts.
//!
//! This is where a runtime is allowed: reqwest brings tokio and hyper, which
//! is why the adapter is a crate of its own and `lunarlight-egress` is not
//! built on it. TLS is rustls, never OpenSSL, so a static musl build keeps
//! working.
//!
//! [`client`] is all most applications take: an [`Http`](lunarlight_http::Http)
//! that checks every request against a [`Policy`] before it is sent. The two
//! halves it is made of are here as well, for an application that looks names
//! up its own way: [`ReqwestHttp`], which sends, and [`SystemResolver`].
//!
//! Both clients are a `StreamedHttp` too: a body is read as it arrives under the
//! same policy, and a whole body is a streamed one read to its end. A proxy
//! the environment names without a scheme is an `http` one.
//!
//! Which certificates it accepts and shows, which proxy it reaches a host
//! through, why it cannot be built, and how it looks names up, are
//! `lunarlight-native`'s, which every native adapter shares.
//!
//! reqwest reaches a proxy over TLS with the TLS it speaks to the host, so a
//! request a proxy over TLS carries goes through `native`'s tunnel instead,
//! over the proxy's own TLS, which trusts the policy's roots and neither
//! holds the proxy to the host's pins nor shows it the host's identity. The
//! host's TLS runs inside, and hyper sends the request reqwest built.
//!
//! A proxy reached in the clear is reqwest's to reach, and is told who asks
//! only where the policy sends proxy credentials in the clear: `native`
//! refuses one whose URL carries a user otherwise.
//!
//! Under the standard policy each request is held to the addresses its
//! host was checked to stand for, and is sent with a client whose resolver
//! answers those alone, so no pool holds a connection elsewhere. The last
//! sixteen such clients are kept, each by its set of addresses and the
//! time its connection may take, so a crawl or a sender of many requests
//! to one host keeps its connections rather than opening one each time.
//!
//! # Filling the port
//!
//! A function that calls another service takes the port, and the
//! application hands it the client:
//!
//! ```
//! use lunarlight_egress::Policy;
//! use lunarlight_http::{Http, HttpError, Method, Request, UnansweredKind};
//! use lunarlight_secret::SecretText;
//!
//! /// The status a service's health page answers with.
//! async fn health(http: &impl Http, url: &str) -> Result<u16, HttpError> {
//!     let asked = Request::new(Method::Get, SecretText::plain(url));
//!     Ok(http.send(asked).await?.status)
//! }
//! # #[tokio::main(flavor = "current_thread")]
//! # async fn main() -> Result<(), Box<dyn std::error::Error>> {
//!
//! let client = lunarlight_egress_reqwest::client(Policy::STANDARD)?;
//! // An address inside the network, such as a cloud's metadata service, is
//! // refused before anything is sent, so this asks no network.
//! let inward = health(&client, "http://169.254.169.254/latest/meta-data/").await;
//! assert_eq!(inward.map_err(|refused| refused.unanswered()), Err(UnansweredKind::Refused));
//! # Ok(())
//! # }
//! ```

#![forbid(unsafe_code)]
// An overflow panics in a debug build and wraps in a release one, so each
// sum is checked or saturating, and says why it cannot pass its bound.
#![deny(clippy::arithmetic_side_effects)]

mod error;
mod http;
mod tls;
mod tunnel;

#[cfg(test)]
mod testing;

use lunarlight_egress::{Egress, Policy};

pub use http::ReqwestHttp;
pub use tls::pin;

// What this crate's own signatures name of the crates below it, handed on
// so that a caller names it without a dependency of its own.
pub use lunarlight_native::{BuildError, SystemResolver};

/// A client that sends what `policy` allows and nothing else, looking names
/// up as this machine does.
///
/// # Errors
///
/// When the policy contradicts itself, or its roots or its proxy cannot be
/// read, as [`BuildError`] says.
pub fn client(policy: Policy) -> Result<Egress<ReqwestHttp, SystemResolver>, BuildError> {
    let http = ReqwestHttp::new(policy.clone())?;
    let resolver = SystemResolver::within(policy.connect.get());
    Ok(Egress::new(http, resolver, policy))
}

#[cfg(test)]
mod tests {
    use lunarlight_egress::Outward;
    use lunarlight_http::{Http as _, UnansweredKind};

    use super::*;
    use crate::testing::{answer, get, serve};

    /// `localhost` is in this machine's own list of hosts, so no nameserver
    /// is asked for it.
    #[tokio::test]
    async fn a_client_reaches_this_machine_only_where_the_policy_allows_it() {
        let (port, server) = serve(vec![answer("200 OK", "", "here")]).await;
        let outward = client(Policy::STANDARD).unwrap();
        for host in ["localhost", "127.0.0.1", "0x7f.1", "2130706433"] {
            let refused = outward.send(get(&format!("http://{host}:{port}/"))).await;
            assert_eq!(
                refused.unwrap_err().unanswered(),
                UnansweredKind::Refused,
                "{host}"
            );
        }
        let allowed = client(Policy::STANDARD.outward(Outward::InternalAllowed)).unwrap();
        let answered = allowed.send(get(&format!("http://127.1:{port}/"))).await;
        assert_eq!(answered.unwrap().body.as_deref(), Some(&b"here"[..]));
        assert_eq!(
            server.await.unwrap().len(),
            1,
            "the refused were never sent"
        );
    }

    #[test]
    fn a_policy_that_cannot_be_kept_builds_no_client() {
        let policy = Policy {
            proxy: lunarlight_egress::Proxy::Environment,
            ..Policy::STANDARD
        };
        assert_eq!(client(policy).err(), Some(BuildError::Proxied));
    }
}
