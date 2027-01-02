//! The calls of the Durable Object that holds an application's connections.

use std::rc::Rc;

use http::request::Parts;
use js_sys::Promise;
use lunarlight_apart::apart_in_object;
use lunarlight_http::isomorphic;
use lunarlight_moth::{Events, Hold, Response as Answer, Wake};
use lunarlight_moth_fetch_handler::{Answered, Build, Erased, fetched, instant, respond};
use lunarlight_store_js::{member, message as thrown_message};
use lunarlight_withheld::Quoted;
use send_wrapper::SendWrapper;
use wasm_bindgen::JsValue;
use wasm_bindgen_futures::future_to_promise;
use worker::web_sys::{Headers, Request, Response, ResponseInit, WebSocket};
use worker::worker_sys::ext::ResponseInitExt;
use worker::worker_sys::{DurableObjectState, WebSocketPair};

use super::{Kept, afterwards, answered, head_of, unserved, woken};
use crate::pure::alarm::{Then as After, Woken, decided};
use crate::pure::called::refused;
use crate::pure::incoming::upgrades;
use crate::pure::unserved::Unserved;
use crate::wasm::connections::{Object, Opened, Said};
use crate::wasm::console::{said, thrown};
use crate::wasm::env::Env;
use crate::wasm::host::{Starts, Worker, started};

/// The promise of `work`, a call of a Durable Object, run by that call and by no
/// other object's or event's.
fn called_in_object(work: impl Future<Output = Result<JsValue, JsValue>> + 'static) -> Promise {
    future_to_promise(apart_in_object(work))
}

/// The Durable Object that holds an application's connections: what the
/// class `Held` of [`ENTRY`](crate::ENTRY) hands each of its calls to.
pub struct Held {
    env: Env,
    object: Rc<Object>,
    build: Rc<dyn Starts>,
}

impl Held {
    /// The object of `state`, in the Worker of `env`, serving the
    /// application that `build` makes.
    pub fn new<C, K, M, F>(state: DurableObjectState, env: JsValue, build: F) -> Self
    where
        C: Send + Sync + 'static,
        K: Hold,
        M: 'static,
        F: Build<Env, Worker<C, K>, M>,
    {
        Self {
            env: Env::new(env),
            object: Rc::new(Object::new(state)),
            build: Rc::new(Erased::<F, Worker<C, K>, M>::new(build)),
        }
    }

    /// The parts of the object a call's work holds while it runs.
    fn parts(&self) -> (Env, Rc<Object>, Rc<dyn Starts>) {
        (
            self.env.clone(),
            Rc::clone(&self.object),
            Rc::clone(&self.build),
        )
    }

    /// A request sent on to the object: a connection opened, or the
    /// application's answer.
    pub fn fetch(&self, request: Request) -> Promise {
        let (env, object, build) = self.parts();
        called_in_object(async move {
            held_fetch(&env, &object, &*build, &request)
                .await
                .map(JsValue::from)
        })
    }

    /// A message `socket` sent.
    pub fn message(&self, socket: WebSocket, message: JsValue) -> Promise {
        let (env, object, build) = self.parts();
        called_in_object(async move {
            let host = started(&env, &*build)
                .await
                .ok_or_else(|| thrown(&Unserved::Unstarted))?;
            if let Some(connections) = &host.connections {
                let socket = object.socket(socket);
                connections.said(&object, socket, Said::of(&message)).await;
            }
            Ok(JsValue::UNDEFINED)
        })
    }

    /// `socket`, closed by its client with `code` and `reason`.
    pub fn close(&self, socket: WebSocket, code: u16, reason: String) -> Promise {
        let (env, object, build) = self.parts();
        called_in_object(async move {
            closed(&env, &object, &*build, &socket, code, &reason).await?;
            // A socket the client closed waits for the server's close
            // where the runtime does not answer one itself; one that is
            // closed already, or a code no endpoint sends, is refused,
            // which is nothing to act on.
            let _answered = socket.close_with_code_and_reason(code, &reason);
            Ok(JsValue::UNDEFINED)
        })
    }

    /// `socket`, broken off as `error` says: closed with `1006`, as a
    /// WebSocket reports a close that sent no frame.
    pub fn error(&self, socket: WebSocket, error: JsValue) -> Promise {
        let (env, object, build) = self.parts();
        called_in_object(async move {
            said(
                None,
                format_args!(
                    "a socket broke off: {}",
                    Quoted::new(thrown_message(&error))
                ),
            );
            closed(&env, &object, &*build, &socket, 1006, "").await?;
            Ok(JsValue::UNDEFINED)
        })
    }

    /// The answer to a call a Worker made to the object, as `called` writes
    /// it. An application that did not start did nothing, and says so.
    pub fn called(&self, asked: String) -> Promise {
        let (env, object, build) = self.parts();
        called_in_object(async move {
            let Some(host) = started(&env, &*build).await else {
                return Ok(refused("the application did not start").into());
            };
            let answer = match &host.calls {
                Some(calls) => calls.answer(&object, &asked).await,
                None => refused("the application takes no calls to its objects"),
            };
            afterwards(&host, &Kept::Object);
            Ok(answer.into())
        })
    }

    /// The object's alarm, fired as `info` says.
    ///
    /// Where its work is to be done again the promise is refused, or another
    /// alarm set, as `alarm` decides. An alarm the application has no work for
    /// is refused as well, so that a version that has may take it.
    pub fn alarm(&self, info: JsValue) -> Promise {
        let (env, object, build) = self.parts();
        called_in_object(async move {
            let host = started(&env, &*build)
                .await
                .ok_or_else(|| thrown(&Unserved::Unstarted))?;
            let app = Some(host.app.as_ref());
            let Some(alarm) = &host.alarm else {
                let why = "the application has no work for an object's alarm";
                said(app, why);
                return Err(thrown(&why));
            };
            let due = member(&info, "scheduledTime").as_f64().and_then(instant);
            let retries = member(&info, "retryCount").as_f64();
            // A count is whole, so its decimal writing is one of a `u32`.
            let retries = retries.and_then(|count| count.to_string().parse().ok());
            let woken = Woken::new(due, retries.unwrap_or(0));
            let (then, line) = decided(alarm.woken(&object, woken).await, woken);
            if let Some(line) = line {
                said(app, line);
            }
            afterwards(&host, &Kept::Object);
            match then {
                After::Rest => Ok(JsValue::UNDEFINED),
                After::Throw => Err(thrown(&"the work of an object's alarm failed")),
                After::Again(wait) => {
                    // One the work set itself stands. Where neither is kept,
                    // the platform fires this one again.
                    let kept = object.wakes_at().await.map_err(|unset| thrown(&unset))?;
                    if kept.is_none() {
                        let set = object.wake_after(wait).await;
                        set.map_err(|unset| thrown(&unset))?;
                    }
                    Ok(JsValue::UNDEFINED)
                }
            }
        })
    }

    /// The answer to the transaction a Worker sent the object's database,
    /// as `lunarlight-store-durable-object` writes it.
    ///
    /// # Errors
    ///
    /// An error where the object's storage cannot be reached.
    pub fn transaction(&self, asked: &JsValue) -> Result<JsValue, JsValue> {
        let sql = self
            .object
            .sql()
            .ok_or_else(|| thrown(&"the object's storage cannot be reached"))?;
        Ok(sql.answer(asked))
    }
}

/// `request`, sent on to `object`: the connection it opens, or the
/// application's answer.
async fn held_fetch(env: &Env, object: &Object, build: &dyn Starts, request: &Request) -> Answered {
    let Some(host) = started(env, build).await else {
        return unserved(None, &Unserved::Unstarted);
    };
    let app = host.app.as_ref();
    let mut head = match head_of(request) {
        Ok(head) => head,
        Err(unreceived) => return unserved(Some(app), &Unserved::Head(unreceived)),
    };
    let connections = host.connections.as_ref();
    let opened = connections.map_or(Opened::Answer, |connections| connections.opening(&head));
    // Every connection the object holds, a socket or a stream, opens only
    // where the connections let in who its admissions found, so a room
    // is held alike over both. An object holds one thread, which the
    // check is never sent from.
    let asked = SendWrapper::new(connections);
    let check = move |head: &Parts| asked.map_or(Ok(()), |connections| connections.admits(head));
    head.extensions.insert(Kept::Object.lasting());
    let mut wake = None;
    let seen = |answer: &mut Answer| wake = Wake::taken(answer);
    let answer = match opened {
        Opened::Socket { tags } => {
            // A socket the object holds is opened past the application's
            // router, so the application's guards hold its request first,
            // as they hold any: one sent elsewhere, or one opened from a
            // page of another site, is refused, and the rate limits are
            // asked. Its admissions then put who opened it beside it, for
            // the connections to say whether they let it open.
            let carried = match app.admit(&mut head).await {
                Err(refused) => return respond(&fetched(refused)),
                Ok(carried) => carried,
            };
            return match check(&head) {
                Err(refusal) => respond(&fetched(app.refuse(&head, refusal))),
                Ok(()) if upgrades(&head) => accepted(object, tags, &carried),
                Ok(()) => unserved(Some(app), &Unserved::Unupgraded),
            };
        }
        // A stream is the application's route's, answered through its
        // router as anywhere, its guards and admissions among it, and let
        // in by the connections before its handler runs; the object keeps
        // a publisher of it.
        Opened::Stream { tags } => {
            let keep = |events: &Events| object.hold(tags, events.publisher());
            answered(app, head, request, Some(&check), |_| {}, keep).await
        }
        Opened::Answer => answered(app, head, request, None, seen, |_| {}).await,
    };
    afterwards(&host, &Kept::Object);
    if let Some(wake) = wake {
        woken(&host, wake, &Kept::Object);
    }
    answer
}

/// A WebSocket the object accepts with `tags`, and the `101` that hands its
/// other end to the client, with the headers its guards `carried`.
fn accepted(object: &Object, tags: Vec<String>, carried: &http::HeaderMap) -> Answered {
    let mut pair = WebSocketPair::new()?;
    let client = pair.client()?;
    let server = pair.server()?;
    let tags = tags.into_iter().map(JsValue::from).collect();
    object.state().accept_websocket_with_tags(&server, tags)?;
    let headers = Headers::new()?;
    for (name, value) in carried {
        headers.append(name.as_str(), &isomorphic(value.as_bytes()))?;
    }
    let mut init = ResponseInit::new();
    init.set_status(101);
    init.set_headers(&headers);
    init.websocket(&client)?;
    Response::new_with_opt_str_and_init(None, &init)
}

/// Hands `socket`'s close to the application's connections.
async fn closed(
    env: &Env,
    object: &Object,
    build: &dyn Starts,
    socket: &WebSocket,
    code: u16,
    reason: &str,
) -> Result<(), JsValue> {
    let host = started(env, build)
        .await
        .ok_or_else(|| thrown(&Unserved::Unstarted))?;
    if let Some(connections) = &host.connections {
        let socket = object.socket(socket.clone());
        connections.closed(object, socket, code, reason).await;
    }
    Ok(())
}
