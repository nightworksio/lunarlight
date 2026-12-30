//! Where a native process listens, as its settings say.

use std::net::{Ipv4Addr, SocketAddr};

use lunarlight_secret::Secrets;
use lunarlight_settings::{Fault, Reader};

/// The setting [`listen_address`] reads the whole address to listen on
/// from, such as `[::]:8080`.
pub const LISTEN: &str = "LISTEN";

/// The setting [`listen_address`] reads a port from, as a platform that runs
/// a container tells it the one it routes to.
pub const PORT: &str = "PORT";

/// Where a native process listens unless it is told: this machine alone,
/// so that a process started by hand is reached by nobody else.
pub(crate) const LOCAL: SocketAddr =
    SocketAddr::new(std::net::IpAddr::V4(Ipv4Addr::LOCALHOST), 8080);

/// Where a process listens, asked of `from`, the reader of its settings:
///
/// - [`LISTEN`]: the whole address to listen on, where it is set.
/// - [`PORT`]: otherwise, a port, listened on at every address of the
///   machine, as a platform that sets it routes to it from outside.
///
/// Without either, it listens on `127.0.0.1:8080`. A [`Server`](crate::Server)
/// is served there so:
///
/// ```no_run
/// use lunarlight_moth::App;
/// use lunarlight_moth_tokio::{Server, listen_address};
/// use lunarlight_secret::EnvSecrets;
/// use lunarlight_settings::Reader;
///
/// #[tokio::main(flavor = "current_thread")]
/// async fn main() -> Result<(), Box<dyn std::error::Error>> {
///     let secrets = EnvSecrets::from_env();
///     let mut from = Reader::new(&secrets);
///     let listen = listen_address(&mut from).await;
///     let listen = from.finish(|| listen)?;
///     let app = App::new(()).get("/hello", || async { "hello" })?;
///     Server::new().serve(app, listen).await?;
///     Ok(())
/// }
/// ```
///
/// # Errors
///
/// The [`Fault`] where `LISTEN` is no socket's address or `PORT` no port,
/// which the reader keeps.
pub async fn listen_address<S: Secrets + ?Sized>(
    from: &mut Reader<'_, S>,
) -> Result<SocketAddr, Fault> {
    if let Some(listen) = from.optional(LISTEN).await? {
        return Ok(listen);
    }
    let port = from.optional::<u16>(PORT).await?;
    Ok(port.map_or(LOCAL, |port| {
        SocketAddr::new(Ipv4Addr::UNSPECIFIED.into(), port)
    }))
}

#[cfg(test)]
mod tests {
    use lunarlight_testkit::answered;

    use super::*;
    use crate::testing::set;

    /// Where a process of an environment of `variables` listens, or why
    /// nowhere.
    fn listening(variables: &[(&str, &str)]) -> Result<String, String> {
        let secrets = set(variables);
        let mut from = Reader::new(&secrets);
        let listen = answered(listen_address(&mut from)).unwrap();
        let listen = from.finish(|| listen);
        listen
            .map(|listen| listen.to_string())
            .map_err(|refused| refused.to_string())
    }

    #[test]
    fn a_process_listens_where_its_environment_says_or_on_this_machine_alone() {
        assert_eq!(listening(&[]).unwrap(), "127.0.0.1:8080");
        assert_eq!(listening(&[(PORT, "3000")]).unwrap(), "0.0.0.0:3000");
        let both = [(PORT, "3000"), (LISTEN, "[::1]:4000")];
        assert_eq!(listening(&both).unwrap(), "[::1]:4000");
    }

    #[test]
    fn a_place_that_cannot_be_read_says_which_setting() {
        assert_eq!(
            listening(&[(PORT, "eighty")]).unwrap_err(),
            "1 setting cannot be used: PORT is not a whole number from 0 to 65535"
        );
        let listen = listening(&[(LISTEN, "localhost"), (PORT, "3000")]).unwrap_err();
        assert_eq!(
            listen,
            "1 setting cannot be used: LISTEN is not an address and a port, such as 127.0.0.1:8080"
        );
    }
}
