//! An object's database, from a Worker, through a stub of the object.

use std::fmt;
use std::future::Future;

use js_sys::{Array, Function, Promise, Reflect};
use lunarlight_store::{Answer, Current, Dialect, Sql, Statement, StoreError};
use lunarlight_store_js::{failed, message};
use lunarlight_store_sqlite_dialect::checked;
use send_wrapper::SendWrapper;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

use crate::crossing::{asked, replied};

#[wasm_bindgen]
extern "C" {
    #[derive(Clone)]
    type Namespace;

    type Id;

    #[wasm_bindgen(method, catch, js_name = idFromName)]
    fn id_from_name(this: &Namespace, name: &str) -> Result<Id, JsValue>;

    #[wasm_bindgen(method, catch)]
    fn get(this: &Namespace, id: &Id) -> Result<JsValue, JsValue>;
}

/// The method of the object's class that a [`ReachedSql`] calls, unless it is
/// told another by [`ReachedSql::calling`].
pub const METHOD: &str = "transaction";

/// The SQLite database of a Cloudflare Durable Object, from a Worker.
///
/// Each transaction makes a stub of the object and calls a method of its
/// class with the statements, and the object runs them in its storage with
/// [`DurableObjectSql::answer`](crate::DurableObjectSql::answer), all or none, one
/// transaction at a time. A stub is made in each transaction, because a stub
/// made in one request of a Worker cannot be used in another. So one
/// `ReachedSql`, which holds the binding alone, serves every request.
///
/// The object's class calls `answer` from the method:
///
/// ```js
/// export class Kept extends DurableObject {
///   transaction(asked) {
///     return answer(this.ctx.storage, asked);
///   }
/// }
/// ```
///
/// where `answer` is the module's own export that calls
/// `DurableObjectSql::new(storage).answer(&asked)`.
///
/// What differs from the database in the object is the call between them: a
/// call that is not answered, or is answered with what is no answer, is a
/// store that could not be reached, and the object may have kept the
/// transaction all the same. An object whose code is of a version that told
/// no names of columns answers rows with none, so a caller that reads them by
/// name finds none while a rollout lasts.
pub struct ReachedSql {
    namespace: SendWrapper<Namespace>,
    name: String,
    method: String,
}

impl ReachedSql {
    /// The object named `name` of `namespace`, the binding the Worker's `env`
    /// holds to its class.
    ///
    /// It is used on the thread it was made on, which in a Worker is the only
    /// one.
    #[must_use]
    pub fn new(namespace: JsValue, name: impl Into<String>) -> Self {
        Self {
            namespace: SendWrapper::new(namespace.unchecked_into()),
            name: name.into(),
            method: METHOD.to_owned(),
        }
    }

    /// The same, calling the method named `method` of the object's class in
    /// place of [`METHOD`].
    #[must_use]
    pub fn calling(self, method: impl Into<String>) -> Self {
        Self {
            method: method.into(),
            ..self
        }
    }
}

/// An object's name may name a user of the application, so it is not
/// shown.
impl fmt::Debug for ReachedSql {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ReachedSql").finish_non_exhaustive()
    }
}

/// The object runs each transaction itself, in the storage that is its own.
impl Current for ReachedSql {}

impl Sql for ReachedSql {
    fn dialect(&self) -> Dialect {
        Dialect::Sqlite
    }

    /// The object's own storage's.
    fn most_bytes(&self) -> usize {
        crate::MOST_ROW
    }

    fn transaction(
        &self,
        statements: Vec<Statement>,
    ) -> impl Future<Output = Result<Vec<Answer>, StoreError>> + Send {
        let namespace = self.namespace.clone();
        let (name, method) = (self.name.clone(), self.method.clone());
        SendWrapper::new(async move {
            // What the object would refuse is refused before it is called.
            checked(&statements)?;
            let asked = asked(&statements)?;
            let thrown = |thrown: JsValue| failed(&message(&thrown), &statements);
            let id = namespace.id_from_name(&name).map_err(thrown)?;
            let stub = namespace.get(&id).map_err(thrown)?;
            let called = Reflect::get(&stub, &method.as_str().into()).map_err(thrown)?;
            let called: Function = called.dyn_into().map_err(|_| {
                StoreError::refused(format_args!(
                    "the object's class has no method `{method}` to call"
                ))
            })?;
            // A stub answers every name it is asked for with a call to the
            // object, `call` as well, so the method is applied to the stub
            // by `Reflect`, and not through a name of its own.
            let answered = Reflect::apply(&called, &stub, &Array::of1(&asked)).map_err(thrown)?;
            let reply = JsFuture::from(Promise::resolve(&answered)).await;
            replied(&reply.map_err(thrown)?, &statements)
        })
    }
}
