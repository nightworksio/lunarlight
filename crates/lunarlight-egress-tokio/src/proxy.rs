//! A tunnel through a proxy, as HTTP's `CONNECT` asks for one, reached in
//! the clear or over TLS.

use std::io;

use lunarlight_egress::Proxy;
use lunarlight_http::{Authorization, percent};
use lunarlight_secret::{Secret, SecretText};
use tokio::io::AsyncWriteExt as _;
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;
use zeroize::Zeroizing;

use crate::error::BuildError;
use crate::head;
use crate::link::Link;
use crate::native::secure;

/// A proxy that tunnels: where it is, whether it is reached over TLS, what
/// it is told of who asks, and the hosts that are reached without it.
///
/// Who asks is a secret, so it is sent over TLS alone: a proxy whose URL
/// carries a user is one reached over TLS, whose certificate is checked as
/// any host's is, and the user is sent once it is. An `http` proxy is told
/// nothing of who asks. No policy allows a secret in the clear, so one
/// whose URL carries a user is refused rather than told it there.
#[derive(Clone)]
pub(crate) struct Via {
    host: String,
    port: u16,
    secured: bool,
    authorization: Option<SecretText>,
    bypassed: Vec<String>,
}

/// The proxy that `proxy` names, where it names one. `environment` answers
/// a variable's value, so the environment is read where the client is
/// built and nowhere else.
pub(crate) fn via(
    proxy: &Proxy,
    environment: impl Fn(&str) -> Option<String>,
) -> Result<Option<Via>, BuildError> {
    let (url, bypassed) = match proxy {
        Proxy::Direct => return Ok(None),
        Proxy::At(url) => (url.clone(), Vec::new()),
        Proxy::Environment => {
            let named = ["HTTPS_PROXY", "https_proxy", "ALL_PROXY", "all_proxy"]
                .into_iter()
                .find_map(|name| environment(name).filter(|value| !value.is_empty()));
            let Some(url) = named else {
                return Ok(None);
            };
            let bypassed = ["NO_PROXY", "no_proxy"]
                .into_iter()
                .find_map(&environment)
                .map(|list| hosts(&list))
                .unwrap_or_default();
            (SecretText::secret(Secret::new(url)), bypassed)
        }
    };
    read(&url).map(|via| Some(Via { bypassed, ..via }))
}

/// The hosts a `NO_PROXY` list names, each without a leading dot, in lower
/// case.
fn hosts(list: &str) -> Vec<String> {
    list.split(',')
        .map(|entry| entry.trim().trim_start_matches('.').to_ascii_lowercase())
        .filter(|entry| !entry.is_empty())
        .collect()
}

/// The proxy at `url`, which may hold a user and a password.
fn read(url: &SecretText) -> Result<Via, BuildError> {
    let unusable = |reason: &str| BuildError::Proxy {
        reason: reason.to_owned(),
    };
    let parsed = url::Url::parse(&url.expose()).map_err(|_| unusable("its URL cannot be read"))?;
    let secured = match parsed.scheme() {
        "http" => false,
        "https" => true,
        _ => {
            return Err(unusable(
                "a tunnel is asked of an http or https proxy alone",
            ));
        }
    };
    // An http or https URL always names a host: the reader refuses one
    // without.
    let host = parsed.host_str().unwrap_or_default();
    let host = host
        .trim_start_matches('[')
        .trim_end_matches(']')
        .to_owned();
    let authorization = match parsed.username() {
        "" => None,
        _ if !secured => {
            return Err(unusable(
                "its user would be sent in the clear, so it is reached over https or told no user",
            ));
        }
        user => {
            let user = percent_decoded(user);
            let password = Secret::new(percent_decoded(parsed.password().unwrap_or_default()));
            let header = Authorization::basic_header(&user, &password);
            Some(header.ok_or_else(|| unusable("its user cannot be sent"))?)
        }
    };
    Ok(Via {
        host,
        port: parsed.port().unwrap_or(if secured { 443 } else { 80 }),
        secured,
        authorization,
        bypassed: Vec::new(),
    })
}

/// `text` with its percent-escapes read, as a URL writes a user and a
/// password. What it was read into is wiped.
fn percent_decoded(text: &str) -> String {
    let bytes = Zeroizing::new(percent::decode(text));
    String::from_utf8_lossy(&bytes).into_owned()
}

impl Via {
    /// Whether `host` is reached without the proxy, as `NO_PROXY` says:
    /// a host it names, or one beneath it, or every host for `*`.
    pub(crate) fn bypasses(&self, host: &str) -> bool {
        let host = host.to_ascii_lowercase();
        self.bypassed.iter().any(|entry| {
            entry == "*"
                || host == *entry
                || host
                    .strip_suffix(entry.as_str())
                    .is_some_and(|before| before.ends_with('.'))
        })
    }

    /// A connection to `target`, a host and a port, tunnelled through the
    /// proxy: over TLS with it, checked by `tls` for its name, where it is
    /// reached over TLS, and in the clear otherwise. Who asks is sent only
    /// once the proxy is secured.
    pub(crate) async fn tunnel(&self, tls: &TlsConnector, target: &str) -> io::Result<Link> {
        let socket = TcpStream::connect((self.host.as_str(), self.port)).await?;
        let mut link = if self.secured {
            let secured = secure(tls, &self.host, socket).await.map_err(|why| {
                io::Error::other(format!("TLS with the proxy could not be agreed: {why}"))
            })?;
            Link::Proxied(Box::new(secured))
        } else {
            Link::Socket(socket)
        };
        let mut asked = Zeroizing::new(format!("CONNECT {target} HTTP/1.1\r\nHost: {target}\r\n"));
        if let Some(authorization) = self.authorization.as_ref().filter(|_| self.secured) {
            asked.push_str("Proxy-Authorization: ");
            asked.push_str(&authorization.expose());
            asked.push_str("\r\n");
        }
        asked.push_str("\r\n");
        link.write_all(asked.as_bytes()).await?;
        link.flush().await?;
        // Read a byte at a time, so that nothing the tunnelled host sends
        // after the answer is taken.
        let answer = head::read(&mut link).await?;
        if answer.status / 100 == 2 {
            Ok(link)
        } else {
            Err(io::Error::other(format!(
                "the proxy answered the tunnel with {}",
                answer.status
            )))
        }
    }
}

/// Where it is and how it is reached, and nothing of who asks.
impl std::fmt::Debug for Via {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Via")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("secured", &self.secured)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
