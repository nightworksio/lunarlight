//! What an application does in its Durable Objects beside the connections
//! they hold: the calls a Worker makes to one, and the work of its alarm.

use std::fmt;
use std::future::Future;
use std::marker::PhantomData;
use std::pin::Pin;

use js_sys::{Array, Function, Promise, Reflect};
use lunarlight_queue::{Message, WorkError};
use lunarlight_store_js::message;
use lunarlight_withheld::Quoted;
use send_wrapper::SendWrapper;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use worker::worker_sys::DurableObjectNamespace;

use crate::pure::alarm::Woken;
use crate::pure::called::{CallError, asked, read, refused, replied, taken};
use crate::wasm::connections::Object;

/// The method of the object's class a call is made to.
const METHOD: &str = "called";

/// What an object does with a call or an alarm, which answers with `T` or why
/// it was not done.
pub type Working<'a, T = ()> = Pin<Box<dyn Future<Output = Result<T, WorkError>> + 'a>>;

/// The calls a Worker makes to an object of its class `Held`: what one says,
/// what it is answered, and what the object does for it.
///
/// Both ends name the one type that implements it, so neither is written to
/// say what the other does not read. [`Env::calls`](crate::Env::calls) is the
/// Worker's end, and [`Worker::calls`](crate::Worker::calls) the object's.
///
/// A class has one, so an application whose objects are asked several things
/// makes its `Call` an enum of them.
///
/// # Two versions at once
///
/// While Cloudflare rolls a Worker out, a Worker of one version calls an object
/// of another, either being the older. So each side reads what the other writes,
/// and is deployed before the other writes something new:
///
/// - **A call.** An object reads what the version before it wrote. What a call
///   newly asks is read by every object first, in one deployment, and asked by
///   the next: an older object answers it [`CallError::Refused`], and does
///   nothing.
/// - **A reply.** A Worker reads what the version before it answered, and
///   passes over a member it does not know. A reply it cannot read is
///   [`CallError::Unread`] once the work was done, so what is new in one that is
///   answered to a call of before is read by every Worker first.
/// - **A failure.** Its kinds are this crate's: one an older Worker does not
///   know is [`CallError::Unknown`], and no reply. A failure's reason is for a
///   person to read, and no caller goes by its words.
/// - Nothing is taken away, renamed or given another meaning while a version
///   that writes or reads it may run.
///
/// A call and a reply are each JSON of 1 MiB at most and 128 deep. A longer
/// call is refused before it is done; a longer reply is
/// [`CallError::Unread`], after it was.
pub trait Calls: 'static {
    /// What is asked.
    type Call: Message + 'static;
    /// What it is answered.
    type Reply: Message + 'static;

    /// Does what `call` asks in `object`.
    ///
    /// An object takes another call while this one waits for something that is
    /// not its storage. The failure it answers is the caller's to read, as
    /// [`CallError::Failed`]: nothing here tries it again.
    fn called<'a>(&'a self, object: &'a Object, call: Self::Call) -> Working<'a, Self::Reply>;
}

/// The work of an object's alarm, which [`Object::wake_at`] sets.
pub trait Alarm: 'static {
    /// Does the work of the alarm that fired.
    ///
    /// It is done at least once, and so is work that can be done twice: an
    /// object that stopped half way has its alarm fired again. The object has
    /// no alarm once this one fired, so work that comes round sets the next,
    /// and work that serves several instants keeps them in the object's
    /// database and sets the first of those left.
    ///
    /// # Errors
    ///
    /// A [`WorkError`] says what comes next:
    ///
    /// - one that may pass, `WorkError::again`, has the platform fire the alarm
    ///   again, after two seconds and then twice as long each time, six times
    ///   at most, as [`Woken::is_last`] tells. Cloudflare's documentation
    ///   does not say which stands where the work set an alarm before it failed so, so it sets the
    ///   next one last;
    /// - one that names its wait, `WorkError::after`, has the alarm set again for
    ///   then, its retries counted from none, unless the work set one;
    /// - `WorkError::never` ends it.
    ///
    /// Each is a line on the console.
    fn woken<'a>(&'a self, object: &'a Object, woken: Woken) -> Working<'a>;
}

/// The calls of an application, their types forgotten.
pub(crate) trait Answers {
    /// What `asked` is answered, as it crosses back.
    fn answer<'a>(
        &'a self,
        object: &'a Object,
        asked: &'a str,
    ) -> Pin<Box<dyn Future<Output = String> + 'a>>;
}

impl<K: Calls> Answers for K {
    fn answer<'a>(
        &'a self,
        object: &'a Object,
        asked: &'a str,
    ) -> Pin<Box<dyn Future<Output = String> + 'a>> {
        Box::pin(async move {
            match taken(asked) {
                Ok(call) => replied(self.called(object, call).await),
                Err(why) => refused(why.as_str()),
            }
        })
    }
}

/// The objects of one namespace of the Worker's class `Held`, called as `K`
/// says: what a handler asks an object through.
pub struct Objects<K> {
    namespace: SendWrapper<DurableObjectNamespace>,
    calls: PhantomData<fn() -> K>,
}

/// Whatever the calls are, one more holder of the binding.
impl<K> Clone for Objects<K> {
    fn clone(&self) -> Self {
        Self {
            namespace: self.namespace.clone(),
            calls: PhantomData,
        }
    }
}

impl<K> fmt::Debug for Objects<K> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Objects").finish_non_exhaustive()
    }
}

impl<K: Calls> Objects<K> {
    /// The objects of `namespace`, used on the thread it was made on, which in
    /// a Worker is the only one.
    pub(crate) fn new(namespace: JsValue) -> Self {
        Self {
            namespace: SendWrapper::new(namespace.unchecked_into()),
            calls: PhantomData,
        }
    }

    /// Asks the object named `object` to do `call`, and answers its reply. An
    /// object nobody asked anything before is made as it is asked.
    ///
    /// It is asked once. A call that was not answered may have been done.
    ///
    /// # Errors
    ///
    /// [`CallError`] says which side it stopped on, and why.
    pub fn call(
        &self,
        object: &str,
        call: &K::Call,
    ) -> impl Future<Output = Result<K::Reply, CallError>> + Send + use<K> {
        let (namespace, object, call) = (self.namespace.clone(), object.to_owned(), asked(call));
        SendWrapper::new(async move {
            let thrown = |thrown: JsValue| CallError::Unreached(Quoted::new(message(&thrown)));
            // A stub made in one request cannot be used in another, so each
            // call makes its own.
            let stub: JsValue = namespace.get_by_name(&object).map_err(thrown)?.into();
            let method = Reflect::get(&stub, &METHOD.into()).map_err(thrown)?;
            let method: Function = method.dyn_into().map_err(thrown)?;
            let answering = Reflect::apply(&method, &stub, &Array::of1(&call.into()));
            let answering = Promise::resolve(&answering.map_err(thrown)?);
            let answer = JsFuture::from(answering).await.map_err(thrown)?;
            read(&answer.as_string().unwrap_or_default())
        })
    }
}
