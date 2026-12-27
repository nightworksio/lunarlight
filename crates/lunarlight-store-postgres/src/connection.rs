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

use lunarlight_store::StoreError;
use lunarlight_store_postgres_dialect::{IN_RECOVERY, Quoting, standby};
use tokio::task::AbortHandle;
use tokio_postgres::error::{DbError, Severity};
use tokio_postgres::{Client, Config, Error, SimpleQueryMessage};

use crate::Options;
use crate::error::{named, said, unconnected};
use crate::tls::Tls;

/// What a server from Postgres 14 on says of itself as a connection is made:
/// `on` where it is a standby, and `off` where it takes writes.
const IN_HOT_STANDBY: &str = "in_hot_standby";

/// How long any answer of the database is waited for, and what set it.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Answering {
    /// The statement timeout and the connect timeout together: the longest
    /// a statement may run, and a connection's worth of the network.
    Timeouts(Duration),
    /// The bound the caller set, as long as it likes.
    Bound(Duration),
}

impl Answering {
    /// How long `options` waits for any answer.
    pub(crate) fn of(options: &Options) -> Self {
        match options.answer {
            Some(bound) => Self::Bound(bound.get()),
            None => Self::Timeouts(
                options
                    .statement
                    .get()
                    .saturating_add(options.connect.get()),
            ),
        }
    }

    /// How long it is.
    const fn limit(self) -> Duration {
        match self {
            Self::Timeouts(limit) | Self::Bound(limit) => limit,
        }
    }

    /// What set it, in words.
    const fn named(self) -> &'static str {
        match self {
            Self::Timeouts(_) => "the statement and connect timeouts together",
            Self::Bound(_) => "the answer bound it was given",
        }
    }
}

/// A client, and why its connection closed once it has.
pub(crate) struct Connection {
    pub(crate) client: Client,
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
///
/// A database that says nothing at all is given up on. A statement whose
/// answer is not heard within the longest any answer is waited for, the
/// statement timeout and the connect timeout together unless the caller set
/// a bound of its own, has a connection that is gone, or a network that lost
/// what was said, so the connection is closed there, and why is that nothing was said for that long: in its words, and
/// as a [`Silent`](lunarlight_store::Closing::Silent) closing, so a caller
/// words it without reading them.
pub(crate) struct Closing {
    /// The fatal error the database answered something with, the error it
    /// answered the check of the connection with, or why the connection was
    /// given up on: the first of these.
    said: Option<Why>,
    /// What ended the task that read the connection.
    ended: Arc<Mutex<Option<Why>>>,
    /// The task that reads the connection, which is ended where the
    /// connection is given up on: it would otherwise keep reading a socket
    /// nobody is answered on until the operating system notices that it is
    /// dead. The client left behind tells whoever asks it that its
    /// connection closed.
    reading: AbortHandle,
    /// How the server's errors are worded in the reasons told of them.
    pub(crate) quoting: Quoting,
}

/// Why a connection closed: in words that quote nothing, for the reason of
/// an error, and for a caller that words it, all that the server or the
/// driver said of it, or that nothing was said for how long.
#[derive(Clone)]
pub(crate) struct Why {
    named: String,
    closing: lunarlight_store::Closing,
}

impl Why {
    /// The connection closed with `error`, told as `quoting` words it.
    fn of(error: &Error, quoting: Quoting) -> Self {
        Self {
            named: named(error, quoting),
            closing: said(error).into(),
        }
    }

    /// The connection was given up on, for `named`, after nothing was said
    /// for `waited`.
    fn silent(named: String, waited: Duration) -> Self {
        Self {
            named,
            closing: lunarlight_store::Closing::Silent { waited },
        }
    }
}

impl Closing {
    /// `error`, kept as why the connection closes where the database said it
    /// is fatal to the connection.
    pub(crate) fn heard_from(&mut self, error: Error) -> Error {
        let severity = error.as_db_error().and_then(DbError::parsed_severity);
        if matches!(severity, Some(Severity::Fatal | Severity::Panic)) {
            self.first(Why::of(&error, self.quoting));
        }
        error
    }

    /// What `future`, a question to the database, comes to, or that nothing
    /// was heard within `answer`. Then the connection is given up on, and
    /// why it closed is that the database said nothing for that long, unless
    /// something was heard before.
    ///
    /// The error says why it closed as the connection made again after it
    /// does, so a caller that words a silent closing by its variant has it
    /// from the first question that went unanswered, and not only from a
    /// reconnect that failed after it.
    pub(crate) async fn answered<T>(
        &mut self,
        answer: Answering,
        future: impl Future<Output = T>,
    ) -> Result<T, StoreError> {
        let limit = answer.limit();
        let unanswered = match within(limit, future).await {
            Ok(answered) => return Ok(answered),
            Err(unanswered) => unanswered,
        };
        self.reading.abort();
        let named = format!(
            "the database said nothing within {} ms, {}",
            limit.as_millis(),
            answer.named()
        );
        let closing = self.first(Why::silent(named, limit)).closing.clone();
        Err(unanswered.with_closing(closing))
    }

    /// Keeps `why` as why the connection closes, unless something said so
    /// before, and answers which is kept.
    fn first(&mut self, why: Why) -> &Why {
        self.said.get_or_insert(why)
    }

    /// Why the connection closed, now that it is given up on: what the
    /// database said, else what ended the task that read it, else
    /// `checked`, what the check of the connection was answered with.
    ///
    /// It is kept as what the database said, so every attempt after this
    /// one says the same: the check of a connection given up on is answered
    /// only that it closed.
    fn given_up(&mut self, checked: Why) -> Why {
        let ended = self.ended.lock().unwrap_or_else(PoisonError::into_inner);
        let why = self.said.as_ref().or(ended.as_ref()).cloned();
        drop(ended);
        let why = why.unwrap_or(checked);
        self.said = Some(why.clone());
        why
    }
}

impl Connection {
    /// A connection to the server `config` names, made within `limit` with the
    /// login included, whose server's errors are told as `quoting` words them.
    /// A standby is refused.
    pub(crate) async fn made(
        config: &Config,
        tls: &Tls,
        limit: Duration,
        quoting: Quoting,
    ) -> Result<Self, StoreError> {
        within(limit, Self::opened(config, tls, quoting)).await?
    }

    /// The connection [`made`](Self::made) answers, however long it takes.
    async fn opened(config: &Config, tls: &Tls, quoting: Quoting) -> Result<Self, StoreError> {
        let connecting = config.connect(tls.clone()).await;
        let (client, connection) = connecting.map_err(|error| unconnected(error, quoting))?;
        let told = connection
            .parameter(IN_HOT_STANDBY)
            .map(|said| said == "off");
        let ended = Arc::new(Mutex::new(None));
        let said = Arc::clone(&ended);
        // It ends with the connection, and keeps why. The connection is dropped
        // after, so a statement it was answering is told that it closed only
        // once why is kept.
        let reading = tokio::spawn(async move {
            let mut connection = pin!(connection);
            let failed = connection.as_mut().await.err();
            let why = failed.map(|error| Why::of(&error, quoting));
            *said.lock().unwrap_or_else(PoisonError::into_inner) = why;
        });
        let closing = Closing {
            said: None,
            ended,
            reading: reading.abort_handle(),
            quoting,
        };
        let writes = match told {
            Some(writes) => writes,
            None => takes_writes(&client)
                .await
                .map_err(|error| unconnected(error, quoting))?,
        };
        if writes {
            Ok(Self { client, closing })
        } else {
            Err(standby())
        }
    }

    /// A connection made again, within `limit`, in place of one that
    /// closed, for `why`.
    ///
    /// Where it cannot be made, the error says why the one before closed as
    /// well as why this one could not be made: the first is what an operator
    /// looks into, and what the server or the driver said of it is kept in
    /// the error's [`closed`](StoreError::closed). Where nothing was said,
    /// the error's [`closing`](StoreError::closing) is silent, with how long
    /// was waited. The one before is kept by the caller, and so is why it
    /// closed, so every attempt until one succeeds says the same.
    pub(crate) async fn again(
        why: Why,
        config: &Config,
        tls: &Tls,
        limit: Duration,
        quoting: Quoting,
    ) -> Result<Self, StoreError> {
        Self::made(config, tls, limit, quoting)
            .await
            .map_err(|error| {
                let said = format!(
                    "the connection ended ({}) and could not be made again: {}",
                    why.named,
                    error.reason()
                );
                error.with_reason(said).with_closing(why.closing)
            })
    }

    /// Nothing where the server answers within `limit`; where it does not,
    /// the connection is given up on, and this is why it closed.
    ///
    /// Asked of the server, because the client only knows that a connection
    /// closed once its task has read so. A connection whose server does not
    /// answer the check is given up on as well, as one that did not answer a
    /// statement was. So is one whose server answers the check with an
    /// error, fatal or not, and that error is why.
    pub(crate) async fn gone(&mut self, limit: Duration) -> Option<Why> {
        let checked = match within(limit, self.client.check_connection()).await {
            Ok(Ok(())) => return None,
            Ok(Err(error)) => {
                let checked = Why::of(&error, self.closing.quoting);
                // The driver's own error says only that the connection
                // closed, and what ended its task says more, where that
                // was heard: the server's is said as the server said it.
                if error.as_db_error().is_some() {
                    self.closing.first(checked.clone());
                }
                checked
            }
            Err(silent) => Why::silent(silent.reason().to_owned(), limit),
        };
        self.closing.reading.abort();
        Some(self.closing.given_up(checked))
    }
}

/// Whether the server `client` is connected to says that it is no standby.
async fn takes_writes(client: &Client) -> Result<bool, Error> {
    let answered = client.simple_query(IN_RECOVERY).await?;
    Ok(answered.iter().any(|said| {
        matches!(said, SimpleQueryMessage::Row(row) if matches!(row.try_get(0), Ok(Some("0"))))
    }))
}

/// What `future` comes to, or that the server did not answer within `limit`.
async fn within<T>(limit: Duration, future: impl Future<Output = T>) -> Result<T, StoreError> {
    tokio::time::timeout(limit, future).await.map_err(|_| {
        StoreError::unavailable(format_args!(
            "the database did not answer within {} ms",
            limit.as_millis()
        ))
    })
}
