//! A Postgres server the host reaches: its address, held to TLS and
//! given its timeouts, and the roots it trusts. This file compiles for the
//! tests as well as for a component; the calls to the host are in
//! `postgres_host.rs`, which compiles only for a component.

use std::fmt;
use std::time::Duration;

use lunarlight_clock::{NoTimeout, Timeout};
use lunarlight_secret::Secret;
use lunarlight_store_postgres_dialect::MOST_TIMEOUT;

use crate::address;

/// A Postgres server that the host reaches for the component.
pub struct SpinPostgres {
    pub(crate) address: Secret<String>,
    pub(crate) roots: Option<String>,
}

impl SpinPostgres {
    /// The server at `address`, as a URL or as `key=value` pairs, which the
    /// component's manifest gives it under `allowed_outbound_hosts`, as
    /// `postgres://host:port`.
    ///
    /// The connection is TLS, to a server whose certificate the host checks,
    /// unless the address says `sslmode=disable`. Postgres's own default,
    /// `prefer`, speaks plain text to anyone who answers that they know no
    /// TLS, so here it is `require`.
    ///
    /// Nothing is asked of the host until a transaction opens a connection,
    /// so an address that the component is not given, or that cannot be
    /// read, is refused then.
    #[must_use]
    pub fn new(address: &Secret<String>) -> Self {
        let secured = address::secured(address.expose());
        let address = Secret::named_if(address.name(), secured);
        Self {
            address,
            roots: None,
        }
    }

    /// The same, with a connection made within `connect` and each statement
    /// cancelled by the server at `statement`, written into the address as
    /// a caller would write them: `connect_timeout`, which the host reads in
    /// whole seconds, so `connect` is rounded up to one, and
    /// `options=-c statement_timeout=…` in whole milliseconds, rounded up,
    /// as a timeout of no milliseconds is read as none.
    ///
    /// What the address sets itself wins, as it is the operator's: its own
    /// `connect_timeout` is kept, and a `statement_timeout` among its own
    /// `options` is set after this one. Its other options are kept.
    ///
    /// # Errors
    ///
    /// [`NoTimeout`] where either is no time, or longer than
    /// [`MOST_TIMEOUT`], the most Postgres holds, which it names.
    pub fn within(self, connect: Duration, statement: Duration) -> Result<Self, NoTimeout> {
        let connect = Timeout::within(connect, MOST_TIMEOUT)?;
        let statement = Timeout::within(statement, MOST_TIMEOUT)?;
        let seconds = connect.ceil_millis().div_ceil(1000);
        let address = address::within(self.address.expose(), seconds, statement.ceil_millis());
        Ok(Self {
            address: Secret::named_if(self.address.name(), address),
            ..self
        })
    }

    /// The same, trusting the certificate authority `roots`, in PEM, beside
    /// the host's own: for a server whose certificate its own company
    /// signed.
    #[must_use]
    pub fn trusting(self, roots: impl Into<String>) -> Self {
        Self {
            roots: Some(roots.into()),
            ..self
        }
    }
}

/// The address names the server and the login, so nothing of it is shown.
impl fmt::Debug for SpinPostgres {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SpinPostgres").finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests;
