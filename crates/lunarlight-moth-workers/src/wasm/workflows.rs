//! Cloudflare's Workflows, as a Worker's workflows run on them: instances
//! started and asked after through a Workflow binding, and each step of a
//! run recorded as a step of the platform's.
//!
//! This file compiles only for a Worker, and is proved by the example
//! Worker, which tests/workerd.mjs serves in workerd.

use std::cell::RefCell;
use std::fmt;
use std::future::Future;
use std::rc::Rc;
use std::time::Duration;

use js_sys::{Array, Function, Object, Promise, Reflect};
use lunarlight_apart::apart;
use lunarlight_clock::{Clock as _, SystemClock};
use lunarlight_http::{isomorphic, isomorphic_bytes};
use lunarlight_store_js::{member, message};
use lunarlight_workflow::{
    Backoff, InstanceError, InstanceId, Instances, Journal, Started, Status, StopError, Work,
    WorkflowName,
};
use send_wrapper::SendWrapper;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, future_to_promise};

use crate::pure::instance::{platform_id, status};
use crate::pure::passes::{Pass, since_epoch};
use crate::pure::settle::First;

/// The instances of an application's workflows in one Workflow of
/// Cloudflare's, through the Worker's binding to it: `lunarlight-workflow`'s
/// [`Instances`] on this host.
///
/// The Workflow's class is `Flow` of this crate's `worker.js`, which runs
/// every workflow of the application, so one Workflow holds them all: an
/// instance is known there by its workflow's name and its id, and its
/// input names its workflow. It is used on the thread it was made on,
/// which in a Worker is the only one.
pub struct WorkersWorkflows {
    binding: SendWrapper<JsValue>,
}

/// A binding shows nothing.
impl fmt::Debug for WorkersWorkflows {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WorkersWorkflows").finish_non_exhaustive()
    }
}

impl WorkersWorkflows {
    /// The instances of the Workflow bound as `binding`.
    pub(crate) fn new(binding: JsValue) -> Self {
        Self {
            binding: SendWrapper::new(binding),
        }
    }
}

impl Instances for WorkersWorkflows {
    fn create(
        &self,
        workflow: &WorkflowName,
        id: &InstanceId,
        input: Vec<u8>,
    ) -> impl Future<Output = Result<Started, InstanceError>> + Send {
        let binding = self.binding.clone();
        let (workflow, id) = (workflow.clone(), id.clone());
        SendWrapper::new(async move {
            let platform = JsValue::from_str(&platform_id(&workflow, &id));
            // The platform starts an instance of an id it has once, and
            // says so, or not, as it chooses: so it is asked first.
            if called(&binding, "get", std::slice::from_ref(&platform))
                .await
                .is_ok()
            {
                return Ok(Started::Already);
            }
            let params = Object::new();
            set(&params, "workflow", &JsValue::from_str(workflow.as_str()))?;
            set(&params, "id", &JsValue::from_str(id.as_str()))?;
            set(&params, "input", &JsValue::from_str(&isomorphic(&input)))?;
            let options = Object::new();
            set(&options, "id", &platform)?;
            set(&options, "params", &params)?;
            match called(&binding, "create", &[options.into()]).await {
                Ok(_) => Ok(Started::Created),
                // Another request may have started it in between.
                Err(thrown) => match called(&binding, "get", &[platform]).await {
                    Ok(_) => Ok(Started::Already),
                    Err(_) => Err(InstanceError::unreached(message(&thrown))),
                },
            }
        })
    }

    fn status(
        &self,
        workflow: &WorkflowName,
        id: &InstanceId,
    ) -> impl Future<Output = Result<Option<Status>, InstanceError>> + Send {
        let binding = self.binding.clone();
        let platform = platform_id(workflow, id);
        SendWrapper::new(async move {
            let handle = match called(&binding, "get", &[JsValue::from_str(&platform)]).await {
                Ok(handle) => handle,
                Err(thrown) => {
                    let said = message(&thrown);
                    if said.contains("not_found") {
                        return Ok(None);
                    }
                    return Err(InstanceError::unreached(said));
                }
            };
            let answer = called(&handle, "status", &[])
                .await
                .map_err(|thrown| InstanceError::unreached(message(&thrown)))?;
            let word = member(&answer, "status").as_string().unwrap_or_default();
            let error = member(&member(&answer, "error"), "message").as_string();
            status(&word, error).map(Some).ok_or_else(|| {
                InstanceError::unreached(format!(
                    "the platform says the instance is `{word}`, which this host does not know"
                ))
            })
        })
    }
}

/// What writes a line of the workflow's own to the Worker's log.
type Say = Rc<dyn Fn(&str)>;

/// The steps of one run, recorded as the platform's: each try of a step a
/// `step.do` of its own, its value carried as text, and each wait a
/// `step.sleep`.
///
/// The platform tries no step again itself: the tries and the waits
/// between them are `lunarlight-workflow`'s, decided and recorded as
/// steps of their own, so that a workflow tries as often, and waits as
/// long, on every host.
///
/// A `step.do` or a `step.sleep` that throws stops the run as unreached,
/// and the first error thrown is kept, for the run to throw again as the
/// platform threw it: the platform's own errors are its to deal with.
///
/// The instance's start is the instant the platform made it at, which
/// every run of it is handed alike and an instance made again under its
/// id is not, so that a try's key is the same on every run of one start
/// and another for the next.
pub(crate) struct Platform {
    step: SendWrapper<JsValue>,
    start: String,
    thrown: SendWrapper<Rc<RefCell<First<JsValue>>>>,
    say: SendWrapper<Say>,
}

impl Platform {
    /// The steps of the run that was handed `step`, of the instance's
    /// start `start`, `say` writing what it tells an operator.
    pub(crate) fn new(step: JsValue, start: String, say: Say) -> Self {
        Self {
            step: SendWrapper::new(step),
            start,
            thrown: SendWrapper::new(Rc::new(RefCell::new(First::new()))),
            say: SendWrapper::new(say),
        }
    }

    /// The first error a step of the platform's threw, kept as the run
    /// goes on.
    pub(crate) fn thrown(&self) -> Rc<RefCell<First<JsValue>>> {
        Rc::clone(&self.thrown)
    }
}

/// Asks `target`, the platform's steps, for the sleep `name` of `wait`: in
/// whole milliseconds, as the platform counts it, and no shorter than asked.
async fn slept(target: &JsValue, name: &str, wait: Duration) -> Result<(), JsValue> {
    let millis = (wait.as_secs_f64() * 1000.0).ceil();
    let asked = [JsValue::from_str(name), JsValue::from_f64(millis)];
    called(target, "sleep", &asked).await.map(drop)
}

/// `thrown`, kept in `first` where it is the first, as the stop of a run
/// that cannot go on.
fn stopped(first: &RefCell<First<JsValue>>, thrown: JsValue) -> StopError {
    let said = message(&thrown);
    first.borrow_mut().keep(Err(thrown));
    StopError::unreached(said)
}

impl Journal for Platform {
    fn start(&self) -> &str {
        &self.start
    }

    fn record(
        &self,
        step: &str,
        work: Work,
    ) -> impl Future<Output = Result<Vec<u8>, StopError>> + Send {
        let (target, thrown) = (self.step.clone(), self.thrown.clone());
        let name = JsValue::from_str(step);
        SendWrapper::new(async move {
            let callback = Closure::once_into_js(move || {
                future_to_promise(apart(async move {
                    Ok(JsValue::from_str(&isomorphic(&work.done().await)))
                }))
            });
            let recorded = called(&target, "do", &[name, untried(), callback])
                .await
                .map_err(|error| stopped(&thrown, error))?;
            recorded
                .as_string()
                .and_then(|recorded| isomorphic_bytes(&recorded).ok())
                .ok_or_else(|| StopError::unreadable("a step's record is no text this host wrote"))
        })
    }

    fn sleep(
        &self,
        step: &str,
        wait: Duration,
    ) -> impl Future<Output = Result<(), StopError>> + Send {
        let (target, thrown) = (self.step.clone(), self.thrown.clone());
        let name = step.to_owned();
        SendWrapper::new(async move {
            slept(&target, &name, wait)
                .await
                .map_err(|error| stopped(&thrown, error))
        })
    }

    /// A `step.do` that writes the line, so that a run after a restart, which
    /// goes through the waits that are over again, writes none of theirs.
    fn note(&self, step: &str, said: &str) -> impl Future<Output = Result<(), StopError>> + Send {
        let (target, thrown, say) = (self.step.clone(), self.thrown.clone(), self.say.clone());
        let (name, said) = (JsValue::from_str(step), said.to_owned());
        SendWrapper::new(async move {
            let callback = Closure::once_into_js(move || {
                (**say)(&said);
                JsValue::TRUE
            });
            called(&target, "do", &[name, untried(), callback])
                .await
                .map(drop)
                .map_err(|error| stopped(&thrown, error))
        })
    }

    /// Each pass is a `step.do`, which writes its line and records the pass, so
    /// that every run finds each wait as long as it was, and then a
    /// `step.sleep`. A run the platform keeps in memory over the sleep goes on
    /// to the next pass, without an end.
    fn unread(
        &self,
        step: &str,
        said: &str,
        waits: Backoff,
    ) -> impl Future<Output = StopError> + Send {
        let (target, thrown, say) = (self.step.clone(), self.thrown.clone(), self.say.clone());
        let (step, said) = (step.to_owned(), said.to_owned());
        SendWrapper::new(async move {
            let mut last = None;
            let mut turn = 0_u32;
            loop {
                turn = turn.saturating_add(1);
                let name = format!("{step}/unread/{turn}");
                let (say, said) = (say.clone(), said.clone());
                let callback = Closure::once_into_js(move || {
                    let now = since_epoch(SystemClock.now().as_millisecond());
                    let pass = Pass::after(last, now, &waits);
                    (**say)(&format!("{said}, after pass {}", pass.number()));
                    JsValue::from_str(&pass.written())
                });
                let asked = [JsValue::from_str(&name), untried(), callback];
                let pass = match called(&target, "do", &asked).await {
                    Ok(kept) => Pass::read(&kept.as_string().unwrap_or_default()),
                    Err(error) => return stopped(&thrown, error),
                };
                let wait = pass.wait();
                if let Err(error) = slept(&target, &format!("{name}/wait"), wait).await {
                    return stopped(&thrown, error);
                }
                last = Some(pass);
            }
        })
    }
}

/// The configuration of a step the platform tries once: `retries` of no
/// more tries, which the platform asks a delay of all the same.
fn untried() -> JsValue {
    let retries = Object::new();
    let config = Object::new();
    let members: [(&Object, &str, JsValue); 4] = [
        (&retries, "limit", JsValue::from(0)),
        (&retries, "delay", JsValue::from(1000)),
        (&retries, "backoff", JsValue::from_str("constant")),
        (&config, "retries", retries.clone().into()),
    ];
    for (object, name, value) in members {
        // An object made here takes each member it is given.
        drop(Reflect::set(object, &JsValue::from_str(name), &value));
    }
    config.into()
}

/// Sets `name` of `object` to `value`.
fn set(object: &Object, name: &str, value: &JsValue) -> Result<(), InstanceError> {
    Reflect::set(object, &JsValue::from_str(name), value)
        .map(drop)
        .map_err(|thrown| InstanceError::unreached(message(&thrown)))
}

/// Calls the method `name` of `target` with `arguments`, and waits for what
/// it answers where that is a promise.
async fn called(target: &JsValue, name: &str, arguments: &[JsValue]) -> Result<JsValue, JsValue> {
    let method: Function = member(target, name).dyn_into().map_err(|_| {
        JsValue::from(js_sys::Error::new(&format!(
            "the binding has no method `{name}`"
        )))
    })?;
    let arguments: Array = arguments.iter().collect();
    let answered = Reflect::apply(&method, target, &arguments)?;
    JsFuture::from(Promise::resolve(&answered)).await
}
