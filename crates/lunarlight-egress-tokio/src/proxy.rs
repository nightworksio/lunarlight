//! A tunnel through a proxy, as HTTP's `CONNECT` asks for one.

use std::io;

use lunarlight_egress::Proxy;
use lunarlight_http::Authorization;
use lunarlight_secret::{Secret, SecretText};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpStream;
use zeroize::Zeroizing;

use crate::error::BuildError;

/// The most bytes of a proxy's answer to `CONNECT` that are read: its
/// status line and headers, and nothing of what comes after.
const MOST_ANSWER: usize = 8 << 10;

/// A proxy that tunnels: where it is, what it is told of who asks, and the
/// hosts that are reached without it.
#[derive(Clone)]
pub(crate) struct Via {
    host: String,
    port: u16,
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
    if parsed.scheme() != "http" {
        return Err(unusable("a tunnel is asked of an http proxy alone"));
    }
    // An http URL always names a host: the reader refuses one without.
    let host = parsed.host_str().unwrap_or_default();
    let host = host
        .trim_start_matches('[')
        .trim_end_matches(']')
        .to_owned();
    let authorization = match parsed.username() {
        "" => None,
        user => {
            let user = percent_decoded(user);
            let password = Secret::new(percent_decoded(parsed.password().unwrap_or_default()));
            let header = Authorization::basic_header(&user, &password);
            Some(header.ok_or_else(|| unusable("its user cannot be sent"))?)
        }
    };
    Ok(Via {
        host,
        port: parsed.port().unwrap_or(80),
        authorization,
        bypassed: Vec::new(),
    })
}

/// `text` with its percent-escapes read, as a URL writes a user and a
/// password.
fn percent_decoded(text: &str) -> String {
    let bytes: Vec<u8> =
        url::form_urlencoded::parse(format!("x={}", text.replace('+', "%2B")).as_bytes())
            .next()
            .map(|(_, value)| value.into_owned().into_bytes())
            .unwrap_or_default();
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
    /// proxy.
    pub(crate) async fn tunnel(&self, target: &str) -> io::Result<TcpStream> {
        let mut stream = TcpStream::connect((self.host.as_str(), self.port)).await?;
        let mut asked = format!("CONNECT {target} HTTP/1.1\r\nHost: {target}\r\n");
        if let Some(authorization) = &self.authorization {
            asked.push_str("Proxy-Authorization: ");
            asked.push_str(&authorization.expose());
            asked.push_str("\r\n");
        }
        asked.push_str("\r\n");
        let asked = Zeroizing::new(asked);
        stream.write_all(asked.as_bytes()).await?;
        answered(&mut stream).await?;
        Ok(stream)
    }
}

/// Reads the proxy's answer to `CONNECT` a byte at a time, so that nothing
/// the tunnelled host sends after it is taken, and fails unless it is a
/// `2xx`.
async fn answered(stream: &mut TcpStream) -> io::Result<()> {
    let mut answer = Vec::new();
    while !answer.ends_with(b"\r\n\r\n") {
        if answer.len() >= MOST_ANSWER {
            return Err(io::Error::other("the proxy's answer is too long"));
        }
        answer.push(stream.read_u8().await?);
    }
    let status = answer
        .split(|byte| *byte == b' ')
        .nth(1)
        .unwrap_or_default();
    if status.first() == Some(&b'2') && status.len() == 3 {
        Ok(())
    } else {
        let status = String::from_utf8_lossy(status).into_owned();
        Err(io::Error::other(format!(
            "the proxy answered the tunnel with {status}"
        )))
    }
}

/// Where it is, and nothing of who asks.
impl std::fmt::Debug for Via {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Via")
            .field("host", &self.host)
            .field("port", &self.port)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
