//! The operating system's resolver.

use std::future::Future;
use std::io;
use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

use lunarlight_egress::{Resolver, Unresolved};

/// The resolver this machine is configured with, asked as anything else on it
/// would ask.
#[derive(Debug, Clone, Copy)]
pub struct SystemResolver {
    within: Duration,
}

impl SystemResolver {
    /// The resolver, given `within` to answer. A system's own patience with a
    /// nameserver that is gone is far longer than a request's.
    #[must_use]
    pub const fn within(within: Duration) -> Self {
        Self { within }
    }
}

impl Resolver for SystemResolver {
    async fn addresses(&self, host: &str) -> Result<Vec<IpAddr>, Unresolved> {
        let found = in_time(self.within, tokio::net::lookup_host((host, 0))).await;
        found
            .map(|found| found.map(|address: SocketAddr| address.ip()).collect())
            .map_err(|why| Unresolved(why.to_string()))
    }
}

/// What `lookup` answers, or that it took longer than `within`.
async fn in_time<T>(
    within: Duration,
    lookup: impl Future<Output = io::Result<T>>,
) -> io::Result<T> {
    tokio::time::timeout(within, lookup).await?
}

#[cfg(test)]
mod tests {
    use std::net::Ipv4Addr;

    use super::*;

    const RESOLVER: SystemResolver = SystemResolver::within(Duration::from_secs(10));

    #[tokio::test]
    async fn an_address_written_as_one_stands_for_itself() {
        assert_eq!(
            RESOLVER.addresses("192.0.2.7").await,
            Ok(vec![IpAddr::V4(Ipv4Addr::new(192, 0, 2, 7))])
        );
    }

    /// A name no resolver can be asked for, so that no nameserver is.
    #[tokio::test]
    async fn a_name_that_cannot_be_looked_up_says_why() {
        let Unresolved(why) = RESOLVER.addresses("api\0.example").await.unwrap_err();
        assert_ne!(why, "");
    }

    #[tokio::test]
    async fn a_resolver_that_does_not_answer_is_not_waited_for() {
        let never = std::future::pending::<io::Result<()>>();
        let late = in_time(Duration::from_millis(1), never).await.unwrap_err();
        assert_eq!(late.kind(), io::ErrorKind::TimedOut);
    }
}
