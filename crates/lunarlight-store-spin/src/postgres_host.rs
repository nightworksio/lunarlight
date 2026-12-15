//! The calls to the host's Postgres. This file compiles only for a component.

use std::fmt;
use std::time::Duration;

use lunarlight_clock::{NoTimeout, Timeout};
use lunarlight_secret::Secret;
use lunarlight_store::Value;
use lunarlight_store::postgres::{MOST_TIMEOUT, Reported};

use crate::address;
use crate::server::{Field, Held, Returned, Server, Unserved};

/// The host's Postgres interface, as `wit/` describes it.
mod host {
    wit_bindgen::generate!({ world: "server", path: "wit", generate_all });
}

use host::spin::postgres::postgres::{
    Connection, ConnectionBuilder, DbDataType, DbError, DbValue, Error, ParameterValue, QueryError,
    RowSet,
};

/// A Postgres server that the host reaches for the component.
pub struct SpinPostgres {
    address: Secret<String>,
    roots: Option<String>,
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

impl Server for SpinPostgres {
    type Connection = Connection;

    fn open(&self) -> Result<Connection, Unserved> {
        let address = self.address.expose();
        let opened = match &self.roots {
            None => Connection::open(address),
            Some(roots) => {
                let builder = ConnectionBuilder::new(address);
                builder.set_ca_root(roots).and_then(|()| builder.build())
            }
        };
        opened.map_err(unserved)
    }

    fn query(
        &self,
        connection: &Connection,
        sql: &str,
        params: &[Value],
    ) -> Result<Returned, Unserved> {
        let params: Vec<ParameterValue> = params.iter().map(bound).collect();
        let RowSet { columns, rows } = connection.query(sql, &params).map_err(unserved)?;
        let columns = columns.into_iter().map(|column| Field {
            name: column.name,
            kind: kind(column.data_type),
        });
        let rows = rows
            .into_iter()
            .map(|row| row.into_iter().map(held).collect());
        Ok(Returned {
            columns: columns.collect(),
            rows: rows.collect(),
        })
    }

    fn execute(
        &self,
        connection: &Connection,
        sql: &str,
        params: &[Value],
    ) -> Result<u64, Unserved> {
        let params: Vec<ParameterValue> = params.iter().map(bound).collect();
        connection.execute(sql, &params).map_err(unserved)
    }
}

/// `value` as the host binds it. An integer is an `int8`, which a statement
/// casts to where Postgres would read it as another.
fn bound(value: &Value) -> ParameterValue {
    match value {
        Value::Null => ParameterValue::DbNull,
        Value::Integer(integer) => ParameterValue::Int64(*integer),
        Value::Text(text) => ParameterValue::Str(text.clone()),
        Value::Bytes(bytes) => ParameterValue::Binary(bytes.clone()),
    }
}

/// The name Postgres gives the type the host answered as `data_type`. Of
/// the host's text, `text`, `varchar` and `bpchar` alike, it is `text`, and
/// of its instant, with a zone or without, `timestamp`.
fn kind(data_type: DbDataType) -> String {
    let named = match data_type {
        DbDataType::Other(named) => return named,
        DbDataType::Boolean => "bool",
        DbDataType::Int8 => "char",
        DbDataType::Int16 => "int2",
        DbDataType::Int32 => "int4",
        DbDataType::Int64 => "int8",
        DbDataType::Floating32 => "float4",
        DbDataType::Floating64 => "float8",
        DbDataType::Str => "text",
        DbDataType::Binary => "bytea",
        DbDataType::Date => "date",
        DbDataType::Time => "time",
        DbDataType::Datetime | DbDataType::Timestamp => "timestamp",
        DbDataType::Uuid => "uuid",
        DbDataType::Jsonb => "jsonb",
        DbDataType::Decimal => "numeric",
        DbDataType::RangeInt32 => "int4range",
        DbDataType::RangeInt64 => "int8range",
        DbDataType::RangeDecimal => "numrange",
        DbDataType::ArrayInt32 => "_int4",
        DbDataType::ArrayInt64 => "_int8",
        DbDataType::ArrayDecimal => "_numeric",
        DbDataType::ArrayStr => "_text",
        DbDataType::Interval => "interval",
    };
    named.to_owned()
}

/// `value` as the host answered it.
fn held(value: DbValue) -> Held {
    match value {
        DbValue::DbNull => Held::Null,
        DbValue::Int16(integer) => Held::Integer(integer.into()),
        DbValue::Int32(integer) => Held::Integer(integer.into()),
        DbValue::Int64(integer) => Held::Integer(integer),
        DbValue::Str(text) => Held::Text(text),
        DbValue::Binary(bytes) => Held::Bytes(bytes),
        DbValue::Unsupported(raw) => Held::Raw(raw),
        _ => Held::Other,
    }
}

/// Why the host did not do what it was asked, as this crate's.
fn unserved(error: Error) -> Unserved {
    match error {
        Error::ConnectionFailed(words) => Unserved::Unconnected(words),
        Error::BadParameter(words) | Error::ValueConversionFailed(words) => {
            Unserved::Unconverted(words)
        }
        Error::QueryFailed(QueryError::Text(words)) => Unserved::Unrun(words),
        Error::QueryFailed(QueryError::DbError(error)) => Unserved::Server(Box::new(server(error))),
        Error::Other(words) => Unserved::Other(words),
    }
}

/// What the server said, in the fields every backend over Postgres reads.
/// The host hands over the hint and the constraint among the rest, each by
/// its name.
fn server(error: DbError) -> Reported {
    let extra = |name: &str| {
        let mut extras = error.extras.iter();
        let found = extras.find(|(key, _)| key == name);
        found.map(|(_, value)| value.clone())
    };
    Reported {
        hint: extra("hint"),
        constraint: extra("constraint"),
        severity: error.severity,
        sqlstate: error.code,
        message: error.message,
        detail: error.detail,
    }
}

/// The address names the server and the login, so nothing of it is shown.
impl fmt::Debug for SpinPostgres {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SpinPostgres").finish_non_exhaustive()
    }
}
