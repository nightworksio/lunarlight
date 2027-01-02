//! The ports JavaScript hands in, which the application is built with. This
//! file compiles only for wasm32-unknown-unknown, and is proved by
//! `lunarlight-moth-fetch`'s tests/node.mjs, which hands each port in, and
//! its tests/workerd.mjs, which hands in how the runtime serves.

use std::fmt;

use js_sys::{Function, Promise};
use lunarlight_egress::{Egress, NoResolver, Policy, Timed};
use lunarlight_egress_fetch::{FetchHttp, FetchTimer, client_through};
use lunarlight_egress_workers::Workers;
use lunarlight_secret::Secret;
use lunarlight_store_js::member;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::TransformStream;

use crate::unbound::{PortError, UnboundPort};
use crate::written::{Piping, transform};

/// The ports the JavaScript in front of the application hands in: an
/// object whose members are each a function or a value of the runtime's,
/// none of them found by a name of the runtime's own, and none imported.
///
/// - `fetch(request)`: the egress of HTTP, as Fetch's `fetch`.
/// - `connect({ hostname, port }, options)`: a TCP connection opened, as
///   the socket port's opener is on a Worker; Deno, Node and Bun hand in one
///   of the same shape over their own sockets.
/// - `secret(name)`: a secret's text or `undefined`, or a promise of either,
///   as a store of secrets that is asked over the network answers.
/// - `vars`: an object of the variables, each a text.
/// - `sql(kind)` and `kv(kind)`: the binding of a database or of a
///   key-value store of that kind, which the adapter of that kind is made
///   with: a D1 database for `lunarlight-store-d1`, a `Deno.Kv` for
///   `lunarlight-store-deno-kv`.
/// - `ai` and `streams`: what the application reaches a model and a stream
///   of its own through, which it makes its own port of.
///
/// Two more say how the runtime serves the application, for an edge that
/// does more than Fetch asks of it:
///
/// - `packs`: `true` where the runtime packs what it sends by the client's
///   `Accept-Encoding`, and rewrites that header before the application
///   reads it, so that the application packs nothing, as
///   [`runs`](crate::runs) says.
/// - `pipe(length)`: a pipe of `{ writable, readable }` that sends a body of
///   `length` bytes with that `Content-Length`, where the runtime sends a
///   stream of no length of its own in chunks. `length` is a number, or a
///   bigint past 2³² − 1. Without it, or for an answer that announces no
///   length, the pipe is Fetch's own `TransformStream`.
///
/// A member it lacks is [`UnboundPort`], named, where the application asks for
/// it.
#[derive(Clone)]
pub struct Ports {
    ports: JsValue,
}

/// No port is shown: a secret is one.
impl fmt::Debug for Ports {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Ports").finish_non_exhaustive()
    }
}

impl Ports {
    /// The ports JavaScript handed in.
    #[must_use]
    pub const fn new(ports: JsValue) -> Self {
        Self { ports }
    }

    /// Whether the runtime packs what it sends, as `packs` says: no where it
    /// says nothing.
    #[must_use]
    pub fn packs(&self) -> bool {
        member(&self.ports, "packs").as_bool() == Some(true)
    }

    /// The member `name`, as the runtime holds it, for what this crate makes
    /// no port of.
    ///
    /// # Errors
    ///
    /// [`UnboundPort`] where it was handed no member of the name.
    pub fn port(&self, name: &str) -> Result<JsValue, UnboundPort> {
        present(member(&self.ports, name), || name.to_owned())
    }

    /// The function `name`.
    fn function(&self, name: &str) -> Result<Function, UnboundPort> {
        self.port(name)?
            .dyn_into::<Function>()
            .map_err(|_| UnboundPort::named(name.to_owned()))
    }

    /// What the function `name` answers of `asked`: none where it is not
    /// handed in, or answers nothing, or throws.
    fn asked(&self, name: &str, asked: &str) -> Result<JsValue, UnboundPort> {
        let unbound = || format!("{name}({asked})");
        let function = self
            .function(name)
            .map_err(|_| UnboundPort::named(unbound()))?;
        let answer = function
            .call1(&self.ports, &JsValue::from(asked))
            .map_err(|_| UnboundPort::named(unbound()))?;
        present(answer, unbound)
    }

    /// An egress client that sends through the `fetch` handed in, as far as
    /// `policy` allows and `fetch` can keep it: `lunarlight-egress-fetch`'s.
    /// A policy's deadline over a request is kept, on the runtime's
    /// `setTimeout`.
    ///
    /// # Errors
    ///
    /// [`PortError::Unbound`] where no `fetch` was handed in, and
    /// [`PortError::Unkept`] where the policy asks what `fetch` cannot keep.
    pub fn http(&self, policy: Policy) -> Result<Egress<FetchHttp, Timed<FetchTimer>>, PortError> {
        self.http_named("fetch", policy)
    }

    /// The same, through the `fetch` handed in as the port `name`: for an
    /// application that is handed two, one for its own servers and one that
    /// checks where a name leads, for the places anybody else may name.
    ///
    /// # Errors
    ///
    /// As [`http`](Self::http), [`PortError::Unbound`] naming `name`.
    pub fn http_named(
        &self,
        name: &str,
        policy: Policy,
    ) -> Result<Egress<FetchHttp, Timed<FetchTimer>>, PortError> {
        let fetch = self.function(name)?;
        Ok(client_through(policy, fetch)?)
    }

    /// An egress client that opens connections through the `connect` handed
    /// in, as far as `policy` allows and the opener can keep it:
    /// `lunarlight-egress-workers`', whose opener it is.
    ///
    /// # Errors
    ///
    /// [`PortError::Unbound`] where no `connect` was handed in, and
    /// [`PortError::Unkept`] where the policy asks what the opener cannot
    /// keep.
    pub fn sockets(&self, policy: Policy) -> Result<Egress<Workers, NoResolver>, PortError> {
        self.sockets_named("connect", policy)
    }

    /// The same, through the `connect` handed in as the port `name`, as
    /// [`http_named`](Self::http_named) does with a `fetch`.
    ///
    /// # Errors
    ///
    /// As [`sockets`](Self::sockets), [`PortError::Unbound`] naming `name`.
    pub fn sockets_named(
        &self,
        name: &str,
        policy: Policy,
    ) -> Result<Egress<Workers, NoResolver>, PortError> {
        let connect = self.function(name)?;
        Ok(lunarlight_egress_workers::client(policy, connect)?)
    }

    /// The secret `name`, kept where it cannot be printed.
    ///
    /// It waits, as JavaScript's `await` does, for what `secret` answers: a
    /// runtime that holds its secrets answers a text at once, and one that
    /// asks a store for them a promise. So an application is written once for
    /// both, and a build that reads a secret is an `async fn`.
    ///
    /// # Errors
    ///
    /// [`UnboundPort`] where `secret` answers no text of the name, or a promise
    /// that is refused, whose reason is not read: it is the store's, and may
    /// quote what it was asked with.
    pub async fn secret(&self, name: &str) -> Result<Secret<String>, UnboundPort> {
        let unbound = || UnboundPort::named(format!("secret({name})"));
        let answer = Promise::resolve(&self.asked("secret", name)?);
        let value = JsFuture::from(answer).await.map_err(|_| unbound())?;
        let value = value.as_string().ok_or_else(unbound)?;
        Ok(Secret::named(name, value))
    }

    /// The variable `name`, a text.
    ///
    /// # Errors
    ///
    /// [`UnboundPort`] where `vars` holds no text of the name.
    pub fn var(&self, name: &str) -> Result<String, UnboundPort> {
        let unbound = || format!("vars.{name}");
        let vars = self
            .port("vars")
            .map_err(|_| UnboundPort::named(unbound()))?;
        present(member(&vars, name), unbound)?
            .as_string()
            .ok_or_else(|| UnboundPort::named(unbound()))
    }

    /// The SQL database of `kind`, as the runtime holds it, for the adapter
    /// of that kind.
    ///
    /// # Errors
    ///
    /// [`UnboundPort`] where `sql` answers none of the kind.
    pub fn sql(&self, kind: &str) -> Result<JsValue, UnboundPort> {
        self.asked("sql", kind)
    }

    /// The key-value store of `kind`, as the runtime holds it, for the
    /// adapter of that kind.
    ///
    /// # Errors
    ///
    /// [`UnboundPort`] where `kv` answers none of the kind.
    pub fn kv(&self, kind: &str) -> Result<JsValue, UnboundPort> {
        self.asked("kv", kind)
    }

    /// What the application reaches a model through.
    ///
    /// # Errors
    ///
    /// [`UnboundPort`] where no `ai` was handed in.
    pub fn ai(&self) -> Result<JsValue, UnboundPort> {
        self.port("ai")
    }

    /// What the application reaches a stream of its own through.
    ///
    /// # Errors
    ///
    /// [`UnboundPort`] where no `streams` was handed in.
    pub fn streams(&self) -> Result<JsValue, UnboundPort> {
        self.port("streams")
    }
}

/// The pipe the `pipe` handed in makes, of an answer that announces its
/// length, and Fetch's own otherwise.
impl Piping for Ports {
    fn pipe(&self, length: Option<u64>) -> Result<TransformStream, JsValue> {
        match (length, self.function("pipe")) {
            (Some(length), Ok(pipe)) => {
                let length = u32::try_from(length).map_or_else(|_| length.into(), JsValue::from);
                Ok(pipe.call1(&self.ports, &length)?.unchecked_into())
            }
            _ => transform(length),
        }
    }
}

/// `value`, where it is one: `undefined` and `null` are [`UnboundPort`], named
/// by `named`.
fn present(value: JsValue, named: impl FnOnce() -> String) -> Result<JsValue, UnboundPort> {
    if value.is_undefined() || value.is_null() {
        return Err(UnboundPort::named(named()));
    }
    Ok(value)
}
