//! The one address the command connects to: a browser's own WebSocket, on
//! this machine.

use std::fmt;

/// A browser's WebSocket on this machine, `ws://` at a loopback host with
/// a port.
///
/// Whoever holds a browser's address drives the browser, so it is shown by
/// its host and its port alone, and [`as_str`](Self::as_str) hands over the
/// whole of it.
#[derive(Clone, PartialEq, Eq)]
pub struct Endpoint {
    url: String,
    host: String,
    port: u16,
}

impl Endpoint {
    /// `text` as an endpoint, or nothing where it is anything but `ws://`
    /// at `127.0.0.1`, `[::1]` or `localhost` with a port, written in
    /// visible ASCII with no user in it.
    #[must_use]
    pub fn read(text: &str) -> Option<Self> {
        let rest = text.strip_prefix("ws://")?;
        let authority = rest
            .split_once('/')
            .map_or(rest, |(authority, _)| authority);
        let (host, port) = authority.rsplit_once(':')?;
        let port = port
            .bytes()
            .all(|digit| digit.is_ascii_digit())
            .then(|| port.parse::<u16>().ok())
            .flatten()
            .filter(|port| *port != 0)?;
        let local = matches!(host, "127.0.0.1" | "[::1]" | "localhost");
        let visible = text.bytes().all(|byte| byte.is_ascii_graphic());
        (local && visible).then(|| Self {
            url: text.to_owned(),
            host: host.to_owned(),
            port,
        })
    }

    /// The whole address, which drives the browser.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.url
    }

    /// The host it is at, as a policy lists it.
    #[must_use]
    pub fn host(&self) -> &str {
        &self.host
    }
}

impl fmt::Debug for Endpoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Endpoint(ws://{}:{})", self.host, self.port)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_endpoint_is_a_websocket_at_this_machine_with_a_port() {
        for text in [
            "ws://127.0.0.1:9222/devtools/browser/guid-1",
            "ws://[::1]:9222/session",
            "ws://localhost:1",
            "ws://127.0.0.1:65535/",
        ] {
            let endpoint = Endpoint::read(text).unwrap();
            assert_eq!(endpoint.as_str(), text);
        }
        assert_eq!(Endpoint::read("ws://[::1]:9/s").unwrap().host(), "[::1]");
        for text in [
            "",
            "wss://127.0.0.1:9222/",
            "http://127.0.0.1:9222/",
            "ws://127.0.0.1/",
            "ws://127.0.0.1:/",
            "ws://127.0.0.1:0/",
            "ws://127.0.0.1:65536/",
            "ws://127.0.0.1:+9222/",
            "ws://127.0.0.1:92 22/",
            "ws://10.0.0.7:9222/",
            "ws://browser.example:9222/",
            "ws://user@127.0.0.1:9222/",
            "ws://127.0.0.1:9222@browser.example:9222/",
            "ws://127.0.0.1:9222/a b",
            "ws://127.0.0.1:9222/\u{e9}",
            "ws://127.0.0.1:9222/\n",
        ] {
            assert_eq!(Endpoint::read(text), None, "{text:?}");
        }
    }

    #[test]
    fn an_endpoint_is_shown_without_what_drives_the_browser() {
        let endpoint = Endpoint::read("ws://127.0.0.1:9222/devtools/browser/guid-1").unwrap();
        assert_eq!(format!("{endpoint:?}"), "Endpoint(ws://127.0.0.1:9222)");
    }
}
