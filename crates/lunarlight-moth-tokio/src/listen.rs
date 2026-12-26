//! Where a native process listens, as its environment says.

use std::net::{Ipv4Addr, SocketAddr};

use crate::error::ConfigError;

/// The variable [`listen_from_environment`] reads the whole address to
/// listen on from, such as `[::]:8080`.
pub const LISTEN: &str = "LISTEN";

/// The variable [`listen_from_environment`] reads a port from, as a
/// platform that runs a container tells it the one it routes to.
pub const PORT: &str = "PORT";

/// Where a native process listens unless it is told: this machine alone,
/// so that a process started by hand is reached by nobody else.
pub(crate) const LOCAL: SocketAddr =
    SocketAddr::new(std::net::IpAddr::V4(Ipv4Addr::LOCALHOST), 8080);

/// Where a process listens, each variable read through `read`, which
/// answers a variable's value where it is set:
/// `|name| std::env::var(name).ok()`.
///
/// - [`LISTEN`]: the whole address to listen on, where it is set.
/// - [`PORT`]: otherwise, a port, listened on at every address of the
///   machine, as a platform that sets it routes to it from outside.
///
/// Without either, it listens on `127.0.0.1:8080`.
///
/// # Errors
///
/// [`ConfigError::Unreadable`] where `LISTEN` is no socket's address or
/// `PORT` no port.
pub fn listen_from_environment(
    read: impl Fn(&str) -> Option<String>,
) -> Result<SocketAddr, ConfigError> {
    if let Some(listen) = read(LISTEN) {
        return listen.parse().map_err(|_| ConfigError::Unreadable(LISTEN));
    }
    let Some(port) = read(PORT) else {
        return Ok(LOCAL);
    };
    let port: u16 = port.parse().map_err(|_| ConfigError::Unreadable(PORT))?;
    Ok(SocketAddr::new(Ipv4Addr::UNSPECIFIED.into(), port))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Where a process of an environment of `variables` listens.
    fn listening(variables: &[(&str, &str)]) -> Result<String, ConfigError> {
        let read = |name: &str| {
            let set = variables.iter().find(|(set, _)| *set == name);
            set.map(|(_, value)| (*value).to_owned())
        };
        listen_from_environment(read).map(|listen| listen.to_string())
    }

    #[test]
    fn a_process_listens_where_its_environment_says_or_on_this_machine_alone() {
        assert_eq!(listening(&[]).unwrap(), "127.0.0.1:8080");
        assert_eq!(listening(&[(PORT, "3000")]).unwrap(), "0.0.0.0:3000");
        let both = [(PORT, "3000"), (LISTEN, "[::1]:4000")];
        assert_eq!(listening(&both).unwrap(), "[::1]:4000");
    }

    #[test]
    fn a_place_that_cannot_be_read_says_which_variable() {
        let port = listening(&[(PORT, "eighty")]).unwrap_err();
        assert_eq!(port, ConfigError::Unreadable(PORT));
        let listen = listening(&[(LISTEN, "localhost"), (PORT, "3000")]).unwrap_err();
        assert_eq!(listen, ConfigError::Unreadable(LISTEN));
    }
}
