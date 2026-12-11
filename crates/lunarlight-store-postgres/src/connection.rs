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
use std::pin::pin;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use lunarlight_store::{Said, StoreError};
use tokio::task::JoinHandle;
use tokio_postgres::error::{DbError, Severity};
use tokio_postgres::{Client, Config, Error};

use crate::error::{named, said, unconnected};
use crate::tls::Tls;

/// Why a connection closed where nothing said why.
const UNSAID: &str = "the database closed it";

/// A client, with the task that reads its connection, and why the connection
/// closed once it has.
pub(crate) struct Connection {
    pub(crate) client: Client,
    reading: JoinHandle<()>,
    pub(crate) closing: Closing,
}

/// Why a connection closed.
///
/// A database that ends a connection, as an administrator's
/// `pg_terminate_backend`, a restart or a failover does, sends a fatal error
/// and closes it. Which side hears the error is a matter of timing: an idle
/// connection's task reads it and ends with it, while a statement on the wire
/// is answered with it, and the task then sees only the end of the stream. So
/// the error is kept from whichever heard it, and the same reason is told
/// however the closing arrived.
pub(crate) struct Closing {
    /// The fatal error the database answered something with, or the wait for
    /// an answer that ran out: the first of these.
    said: Option<Why>,
    /// What ended the task that read the connection.
    ended: Arc<Mutex<Option<Why>>>,
}

/// Why a connection closed: in words that quote nothing, for the reason of
/// an error, and all that the server or the driver said of it, where either
/// said anything, for a caller that words it.
#[derive(Clone)]
struct Why {
    named: String,
    said: Option<Said>,
}

impl Why {
    /// The connection closed with `error`.
    fn of(error: &Error) -> Self {
        Self {
            named: named(error),
            said: Some(said(error)),
        }
    }
}

impl Closing {
    /// `error`, kept as why the connection closes where the database said it
    /// is fatal to the connection.
    pub(crate) fn heard_from(&mut self, error: Error) -> Error {
        let severity = error.as_db_error().and_then(DbError::parsed_severity);
        if matches!(severity, Some(Severity::Fatal | Severity::Panic)) {
            self.first(Why::of(&error));
        }
        error
    }

    /// Keeps `why` as why the connection closes, unless something said so
    /// before.
    fn first(&mut self, why: Why) {
        if self.said.is_none() {
            self.said = Some(why);
        }
    }

    /// Why the connection closed: what the database said, else what ended
    /// the task that read it, else that the database closed it.
    fn why(&self) -> Why {
        let ended = self.ended.lock().unwrap_or_else(PoisonError::into_inner);
        let why = self.said.as_ref().or(ended.as_ref()).cloned();
        why.unwrap_or_else(|| Why {
            named: UNSAID.to_owned(),
            said: None,
        })
    }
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
        let (client, connection) = connecting.map_err(unconnected)?;
        let ended = Arc::new(Mutex::new(None));
        let said = Arc::clone(&ended);
        // It ends with the connection, and keeps why. The connection is dropped
        // after, so a statement it was answering is told that it closed only
        // once why is kept.
        let reading = tokio::spawn(async move {
            let mut connection = pin!(connection);
            let why = connection.as_mut().await.err().map(|error| Why::of(&error));
            *said.lock().unwrap_or_else(PoisonError::into_inner) = why;
        });
        let closing = Closing { said: None, ended };
        Ok(Self {
            client,
            reading,
            closing,
        })
    }

    /// A connection made again in place of this one, which closed, within
    /// `limit`.
    ///
    /// Where it cannot be made, the error says why this one closed as well as
    /// why it could not be made: the first is what an operator looks into, and
    /// what the server or the driver said of it is kept in the error's
    /// [`closed`](StoreError::closed). This one is kept, and so is why it
    /// closed, so every attempt until one succeeds says the same.
    pub(crate) async fn again(
        &self,
        config: &Config,
        tls: &Tls,
        limit: Duration,
    ) -> Result<Self, StoreError> {
        Self::made(config, tls, limit).await.map_err(|error| {
            let why = self.closing.why();
            let said = format!(
                "the connection ended ({}) and could not be made again: {}",
                why.named,
                error.reason()
            );
            let error = error.with_reason(said);
            match why.said {
                Some(closed) => error.with_closed(closed),
                None => error,
            }
        })
    }

    /// Whether the server answers within `limit`, or the connection is given
    /// up on.
    ///
    /// Asked of the server, because the client only knows that a connection
    /// closed once its task has read so. A connection whose server does not
    /// answer is given up on as well: a statement it never answered is still
    /// ahead of the question, and would be ahead of the next one too.
    pub(crate) async fn answers(&mut self, limit: Duration) -> bool {
        match within(limit, self.client.check_connection()).await {
            Ok(Ok(())) => return true,
            Ok(Err(error)) => drop(self.closing.heard_from(error)),
            Err(silent) => self.closing.first(Why {
                named: silent.reason().to_owned(),
                said: None,
            }),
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
