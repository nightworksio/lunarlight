//! A port on loopback that takes connections and never answers one: what a
//! client's time to open a connection is tested against, past TCP.
//!
//! The listener is bound and never accepted from. The system completes
//! each TCP handshake into its backlog all the same, so a client connects,
//! sends its TLS hello, and hears nothing back: its opening runs out of
//! time where a host that is not there would have refused it at once.

use std::io;
use std::net::{Ipv4Addr, TcpListener};

/// A port on loopback that connections reach and nothing answers, for as
/// long as it is held.
///
/// ```
/// let silent = lunarlight_testkit::SilentHost::bound().unwrap();
/// let url = format!("https://127.0.0.1:{}/", silent.port());
/// assert!(url.starts_with("https://127.0.0.1:"));
/// ```
#[derive(Debug)]
pub struct SilentHost {
    // Held, so the port stays bound; never accepted from.
    _listener: TcpListener,
    port: u16,
}

impl SilentHost {
    /// A port of its own on loopback.
    ///
    /// # Errors
    ///
    /// Where the system binds no port on loopback.
    pub fn bound() -> io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        let port = listener.local_addr()?.port();
        Ok(Self {
            _listener: listener,
            port,
        })
    }

    /// The port it is bound to.
    #[must_use]
    pub const fn port(&self) -> u16 {
        self.port
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_is_a_port_of_its_own_held_while_it_is() {
        let one = SilentHost::bound().unwrap();
        let other = SilentHost::bound().unwrap();
        assert_ne!(one.port(), 0);
        assert_ne!(one.port(), other.port());
        assert!(format!("{one:?}").contains("SilentHost"));
    }
}
