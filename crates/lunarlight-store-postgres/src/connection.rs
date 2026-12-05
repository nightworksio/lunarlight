//! One connection to a server, and how long the server is waited for.
//!
//! Nothing below the adapter waits for a server for a bounded time. The
//! driver's own connect timeout stops at the socket, so a server that takes a
//! connection and never answers the login is waited for forever, and the
//! statement timeout is the server's to keep, so a server that is gone, or a
//! network that lost what it said, leaves a statement waiting until the
//! operating system gives up on the socket, which takes hours. A caller that
//! waits that long is a caller that hangs, so every wait here has a limit.

use std::future::Future;
use std::time::Duration;

use lunarlight_store::StoreError;
use tokio::task::JoinHandle;
use tokio_postgres::{Client, Config, Error};

use crate::error::unconnected;
use crate::tls::Tls;

/// A client, with the task that reads its connection.
pub(crate) struct Connection {
    pub(crate) client: Client,
    reading: JoinHandle<Result<(), Error>>,
}

impl Connection {
    /// A connection to the server `config` names, made within `limit` with the
    /// login included.
    pub(crate) async fn made(
        config: &Config,
        tls: &Tls,
        limit: Duration,
    ) -> Result<Self, StoreError> {
        let connecting = within(limit, config.connect(tls.clone())).await?;
        let (client, connection) = connecting.map_err(|error| unconnected(&error))?;
        // It ends with the connection, and whoever uses the client next is told why.
        let reading = tokio::spawn(connection);
        Ok(Self { client, reading })
    }

    /// Whether the server answers within `limit`, or the connection is given
    /// up on.
    ///
    /// Asked of the server, because the client only knows that a connection
    /// closed once its task has read so. A connection whose server does not
    /// answer is given up on as well: a statement it never answered is still
    /// ahead of the question, and would be ahead of the next one too.
    pub(crate) async fn answers(&self, limit: Duration) -> bool {
        if let Ok(Ok(())) = within(limit, self.client.check_connection()).await {
            return true;
        }
        // The task would otherwise keep reading a socket nobody is answered on
        // until the operating system notices that it is dead. The client left
        // behind tells whoever asks it that its connection closed.
        self.reading.abort();
        false
    }
}

/// What `future` comes to, or that the server did not answer within `limit`.
pub(crate) async fn within<T>(
    limit: Duration,
    future: impl Future<Output = T>,
) -> Result<T, StoreError> {
    tokio::time::timeout(limit, future).await.map_err(|_| {
        StoreError::unavailable(format_args!(
            "the database did not answer within {} ms",
            limit.as_millis()
        ))
    })
}
