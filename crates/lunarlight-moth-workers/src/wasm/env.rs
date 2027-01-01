//! The Worker's bindings, by their names in its configuration, and the
//! egress clients a Worker has.

use std::error::Error;
use std::fmt;

use js_sys::Function;
use lunarlight_egress::{Egress, NoResolver, Policy, Timed, Unkept};
use lunarlight_egress_fetch::{FetchHttp, FetchTimer};
use lunarlight_egress_workers::Workers;
use lunarlight_files_r2::{R2Files, R2Objects};
use lunarlight_queue::QueueName;
use lunarlight_secret::Secret;
use lunarlight_store_d1::D1;
use lunarlight_store_durable_object::Reached;
use lunarlight_store_js::member;
use wasm_bindgen::prelude::*;

use crate::wasm::objects::{Calls, Objects};
use crate::wasm::sender::WorkersQueues;
use crate::wasm::workflows::WorkersWorkflows;

#[wasm_bindgen(module = "cloudflare:sockets")]
extern "C" {
    /// The runtime's function that opens a TCP connection.
    #[wasm_bindgen(thread_local_v2, js_name = connect)]
    static CONNECT: Function;
}

/// The Worker's `env`: its bindings, its variables and its secrets, each
/// by the name the Worker's configuration gives it.
///
/// It is handed to the function that builds the application, which makes
/// the application's ports of it.
#[derive(Clone)]
pub struct Env {
    env: JsValue,
}

/// No binding is shown: a secret is one.
impl fmt::Debug for Env {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Env").finish_non_exhaustive()
    }
}

impl Env {
    /// The `env` the runtime handed an event.
    pub(crate) const fn new(env: JsValue) -> Self {
        Self { env }
    }

    /// The binding `name`, as the runtime holds it, for what this crate
    /// does not make a port of.
    ///
    /// # Errors
    ///
    /// [`Unbound`] where the Worker has no binding of the name.
    pub fn binding(&self, name: &str) -> Result<JsValue, Unbound> {
        let binding = member(&self.env, name);
        if binding.is_undefined() || binding.is_null() {
            return Err(Unbound(name.to_owned()));
        }
        Ok(binding)
    }

    /// The D1 database bound as `name`.
    ///
    /// # Errors
    ///
    /// [`Unbound`] where the Worker has no binding of the name.
    pub fn d1(&self, name: &str) -> Result<D1, Unbound> {
        self.binding(name).map(D1::new)
    }

    /// The files kept in the R2 bucket bound as `name`, behind the kit's
    /// files port, each directory a marker.
    ///
    /// # Errors
    ///
    /// [`Unbound`] where the Worker has no binding of the name.
    pub fn r2(&self, name: &str) -> Result<R2Files, Unbound> {
        let bucket = self.binding(name)?;
        Ok(R2Files::new(R2Objects::new(bucket, name)))
    }

    /// The SQLite database of the Durable Object `object` of the namespace
    /// bound as `namespace`, whose class is this crate's `Held`: each
    /// transaction is sent to the object, which runs it in its storage,
    /// all of it or none.
    ///
    /// # Errors
    ///
    /// [`Unbound`] where the Worker has no binding of the name.
    pub fn object_sql(
        &self,
        namespace: &str,
        object: impl Into<String>,
    ) -> Result<Reached, Unbound> {
        self.binding(namespace)
            .map(|namespace| Reached::new(namespace, object))
    }

    /// The Durable Objects of the namespace bound as `namespace`, whose class
    /// is this crate's `Held`, called as `K` says: typed at this end as
    /// [`Worker::calls`](crate::Worker::calls) types the object's.
    ///
    /// # Errors
    ///
    /// [`Unbound`] where the Worker has no binding of the name.
    pub fn calls<K: Calls>(&self, namespace: &str) -> Result<Objects<K>, Unbound> {
        self.binding(namespace).map(Objects::new)
    }

    /// The sender of Workers Queues that sends each queue of `queues` to
    /// the producer binding it is named with.
    ///
    /// # Errors
    ///
    /// [`Unbound`] where the Worker has no binding of a name.
    pub fn queues(&self, queues: &[(QueueName, &str)]) -> Result<WorkersQueues, Unbound> {
        let bound = queues
            .iter()
            .map(|(queue, name)| Ok((queue.clone(), self.binding(name)?)))
            .collect::<Result<Vec<_>, Unbound>>()?;
        Ok(WorkersQueues::new(bound))
    }

    /// The instances of the application's workflows in the Workflow bound
    /// as `name`, whose class is this crate's `Flow`.
    ///
    /// # Errors
    ///
    /// [`Unbound`] where the Worker has no binding of the name.
    pub fn workflows(&self, name: &str) -> Result<WorkersWorkflows, Unbound> {
        self.binding(name).map(WorkersWorkflows::new)
    }

    /// The variable `name`, a text.
    ///
    /// # Errors
    ///
    /// [`Unbound`] where the Worker has no variable of the name that is a
    /// text.
    pub fn var(&self, name: &str) -> Result<String, Unbound> {
        self.binding(name)?
            .as_string()
            .ok_or_else(|| Unbound(name.to_owned()))
    }

    /// The secret `name`, kept where it cannot be printed.
    ///
    /// # Errors
    ///
    /// [`Unbound`] where the Worker has no secret of the name.
    pub fn secret(&self, name: &str) -> Result<Secret<String>, Unbound> {
        let value = self.var(name)?;
        Ok(Secret::named(name, value))
    }
}

/// An egress client that sends through the runtime's `fetch`, as far as
/// `policy` allows and `fetch` can keep it: `lunarlight-egress-fetch`'s. A
/// policy's deadline over a request is kept, on the runtime's `setTimeout`.
///
/// # Errors
///
/// When the policy asks what `fetch` cannot keep, as [`Unkept`] says.
pub fn http(policy: Policy) -> Result<Egress<FetchHttp, Timed<FetchTimer>>, Unkept> {
    lunarlight_egress_fetch::client(policy)
}

/// An egress client that opens connections through `cloudflare:sockets`,
/// as far as `policy` allows and a Worker can keep it:
/// `lunarlight-egress-workers`'.
///
/// # Errors
///
/// When the policy asks what a Worker cannot keep, as [`Unkept`] says.
pub fn sockets(policy: Policy) -> Result<Egress<Workers, NoResolver>, Unkept> {
    let connect = CONNECT.with(Function::clone);
    lunarlight_egress_workers::client(policy, connect)
}

/// A binding, a variable or a secret the Worker does not have.
///
/// It names the binding, which is the Worker's configuration and no value
/// of it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Unbound(String);

impl Unbound {
    /// The name the Worker has no binding of.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.0
    }

    /// The error's kind, in `snake_case`.
    #[must_use]
    pub const fn kind(&self) -> &'static str {
        "unbound"
    }
}

impl fmt::Display for Unbound {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the Worker has no binding `{}`", self.0)
    }
}

impl Error for Unbound {}
