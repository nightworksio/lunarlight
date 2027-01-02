//! The suite of every host that connects by itself, as a module for a Worker,
//! which `workerd.rs` runs inside workerd.

#[cfg(all(target_family = "wasm", target_os = "unknown"))]
mod worker {
    use std::time::Duration;

    use js_sys::{Array, Function, Object, Promise, Reflect, Uint8Array, global};
    use lunarlight_egress::{Outward, Policy, Timeout, Timer as _};
    use lunarlight_egress_fetch::{FetchTimer, client_through, page, page_origin};
    use lunarlight_http::{Http, Method, Request, ShownHeaders, StreamedHttp as _, UnansweredKind};
    use lunarlight_secret::{REDACTED, SecretText};
    use lunarlight_testkit::hosted::{
        CONFORMS, HeaderBytes, Timers, egress_conformance, said, streamed_conformance,
    };
    use wasm_bindgen::prelude::*;

    /// What the suite does not ask of `fetch`: that a request leaves no
    /// timer behind once it is answered, its deadline's among them, as
    /// `timers` counts them. A line where it does, or where `fetch` keeps no
    /// deadline.
    async fn timed(service: &str, timers: &Function) -> Vec<String> {
        let policy = Policy::STANDARD
            .outward(Outward::InternalAllowed)
            .deadline(Timeout::seconds::<30>());
        let Ok(client) = lunarlight_egress_fetch::client(policy) else {
            return vec!["no client is made".to_owned()];
        };
        let said = SecretText::plain(format!("{service}/said"));
        let count = || timers.call0(&JsValue::UNDEFINED).ok()?.as_string();
        let before = Timers::counted(count);
        if let Err(error) = client.send(Request::new(Method::Get, said)).await {
            return vec![format!("a request was not answered: {error}")];
        }
        let after = Timers::counted(count);
        Timers::left("a request", before, after)
            .into_iter()
            .collect()
    }

    /// How many dripping answers the service has seen closed, or why it did
    /// not say.
    async fn dropped(client: &impl Http, service: &str) -> Result<u64, String> {
        let url = SecretText::plain(format!("{service}/dropped"));
        let answer = client.send(Request::new(Method::Get, url)).await;
        let body = answer.map_err(|error| error.to_string())?.body;
        let said = String::from_utf8(body.unwrap_or_default()).unwrap_or_default();
        said.parse()
            .map_err(|_| format!("{said:?} is no count of answers dropped"))
    }

    /// What the suite does not ask either: that a request given up on at its
    /// deadline is aborted, so the service sees it closed. What is wrong
    /// where it is not.
    async fn aborted(service: &str) -> Result<(), String> {
        let policy = Policy::STANDARD
            .outward(Outward::InternalAllowed)
            .deadline(Timeout::seconds::<1>());
        let client =
            lunarlight_egress_fetch::client(policy).map_err(|unkept| unkept.to_string())?;
        let before = dropped(&client, service).await?;
        let dripping = SecretText::plain(format!("{service}/dripping"));
        let answered = client.send(Request::new(Method::Get, dripping)).await;
        let said = answered.err().map(|error| error.reason().to_owned());
        if said.as_deref() != Some(Policy::DEADLINE_PASSED) {
            return Err(format!("an answer that never ends came to {said:?}"));
        }
        // The service hears of it a little later.
        for _ in 0..100 {
            if dropped(&client, service).await? > before {
                return Ok(());
            }
        }
        Err("a request given up on at its deadline was not aborted".to_owned())
    }

    /// A member of the host's, held to another value until this is dropped.
    struct Held {
        name: &'static str,
        was: JsValue,
    }

    impl Held {
        /// The host's `name`, as `value` until this is dropped.
        fn at(name: &'static str, value: &JsValue) -> Self {
            let was = Reflect::get(&global(), &name.into()).unwrap_or(JsValue::UNDEFINED);
            define(name, value);
            Self { name, was }
        }
    }

    impl Drop for Held {
        fn drop(&mut self) {
            define(self.name, &self.was);
        }
    }

    /// Defines the host's `name` as `value`, a member of the host's own that
    /// only answers among them.
    fn define(name: &str, value: &JsValue) {
        let how = object(&[
            ("value", value.clone()),
            ("configurable", true.into()),
            ("writable", true.into()),
        ]);
        Object::define_property(&global(), &name.into(), &how);
    }

    /// An object of `members`.
    fn object(members: &[(&str, JsValue)]) -> Object {
        let members = members.iter();
        let pairs: Array = members
            .map(|(name, value)| Array::of2(&(*name).into(), value))
            .collect();
        Object::from_entries(&pairs).unwrap_or_default()
    }

    /// What a page's client answers `path` of `service` with: its status, or
    /// why nothing answered.
    async fn asked(service: &str, path: &str) -> Result<u16, (UnansweredKind, String)> {
        let url = SecretText::plain(format!("{service}{path}"));
        let client = page(Timeout::seconds::<30>(), Timeout::seconds::<1>());
        let answer = client.send(Request::new(Method::Get, url)).await;
        answer
            .map(|answer| answer.status)
            .map_err(|error| (error.unanswered(), error.reason().to_owned()))
    }

    /// How a page's client told to show one header of an answer shows that one
    /// and another, where `service` answers.
    async fn shown(service: &str) -> Option<[String; 2]> {
        let named = ShownHeaders::NONE.with("X-Test").ok()?;
        let client = page(Timeout::seconds::<30>(), Timeout::seconds::<1>()).showing(named);
        let url = SecretText::plain(format!("{service}/echo"));
        let answer = client.send(Request::new(Method::Get, url)).await.ok()?;
        let header = |name| answer.headers.get(name).map(ToString::to_string);
        Some(["x-test", "x-note"].map(|name| header(name).unwrap_or_default()))
    }

    /// Each thing a page's client did otherwise than it does: it sends to the
    /// page's own origin alone, nothing but to this machine itself while the
    /// browser is offline, and gives up in time.
    async fn paged(service: &str) -> Vec<String> {
        let mut wrong = Vec::new();
        let mut held = |what: &str, held: bool| {
            if !held {
                wrong.push(format!("a page's client: {what}"));
            }
        };
        let refused = |answer: &Result<u16, (UnansweredKind, String)>, kind| matches!(answer, Err((unanswered, _)) if *unanswered == kind);
        held("it names an origin in no page", page_origin().is_none());
        let nowhere = asked(service, "/said").await;
        held(
            "it sends from no page",
            refused(&nowhere, UnansweredKind::Refused),
        );

        let origin = object(&[("origin", service.into())]);
        let _page = Held::at("location", &origin);
        held("its origin", page_origin().as_deref() == Some(service));
        held(
            "it is not answered",
            asked(service, "/said").await == Ok(200),
        );
        held(
            "it shows other headers than it was told",
            shown(service).await == Some(["yes", REDACTED].map(str::to_owned)),
        );
        let elsewhere = asked("https://other.example", "/").await;
        held(
            "it sends elsewhere",
            refused(&elsewhere, UnansweredKind::Refused),
        );
        let late = asked(service, "/dripping").await;
        held("it waits on", refused(&late, UnansweredKind::TimedOut));

        // The service is on this machine, which is reached either way.
        for online in [false, true] {
            let navigator = object(&[("onLine", online.into())]);
            let _navigator = Held::at("navigator", &navigator);
            let answer = asked(service, "/said").await;
            held("it does not reach its own machine", answer == Ok(200));
        }
        {
            let away = "https://notes.example";
            let _page = Held::at("location", &object(&[("origin", away.into())]));
            let navigator = object(&[("onLine", false.into())]);
            let _navigator = Held::at("navigator", &navigator);
            let answer = asked(away, "/said").await;
            held(
                "it is not offline as the browser is",
                refused(&answer, UnansweredKind::Unconnected),
            );
        }

        // What a browser answers a page with where the server redirects.
        let redirected = Closure::<dyn FnMut() -> Promise>::new(|| {
            let headers = Array::new();
            let answer = object(&[("status", 0.into()), ("headers", headers.into())]);
            Promise::resolve(&JsValue::from(answer))
        });
        let _fetch = Held::at("fetch", redirected.as_ref());
        let answer = asked(service, "/said").await;
        held(
            "it hands over a redirect",
            refused(&answer, UnansweredKind::Broken),
        );
        wrong
    }

    /// What a client handed its own `fetch` did otherwise than it does: it
    /// sends what the policy lets through by that `fetch` and by no other,
    /// and hands it nothing the policy refuses.
    async fn through(service: &str) -> Vec<String> {
        let mut wrong = Vec::new();
        let host = Reflect::get(&global(), &"fetch".into()).unwrap_or(JsValue::UNDEFINED);
        let Ok(host) = host.dyn_into::<Function>() else {
            return vec!["the host has no fetch to hand over".to_owned()];
        };
        let counted = std::rc::Rc::new(std::cell::Cell::new(0_u32));
        let counting = std::rc::Rc::clone(&counted);
        let fetch = Closure::<dyn FnMut(JsValue) -> JsValue>::new(move |asked: JsValue| {
            counting.set(counting.get().saturating_add(1));
            host.call1(&JsValue::UNDEFINED, &asked)
                .unwrap_or_else(|thrown| thrown)
        });
        let handed: Function = fetch.as_ref().clone().unchecked_into();
        let policy = Policy::STANDARD.outward(Outward::InternalAllowed);
        let Ok(client) = client_through(policy, handed) else {
            return vec!["no client is made through a fetch it is handed".to_owned()];
        };
        let said = SecretText::plain(format!("{service}/said"));
        let answer = client.send(Request::new(Method::Get, said)).await;
        if answer.map(|answer| answer.status).ok() != Some(200) {
            wrong.push("a request through the fetch it is handed is not answered".to_owned());
        }
        if counted.get() != 1 {
            wrong.push(format!(
                "the fetch it is handed sent {} requests, not 1",
                counted.get()
            ));
        }
        let refused = SecretText::plain("ftp://notes.example/".to_owned());
        let _refused = client.send(Request::new(Method::Get, refused)).await;
        if counted.get() != 1 {
            wrong.push("a request the policy refuses reached the fetch it is handed".to_owned());
        }
        wrong
    }

    /// How long a body is that comes in one part, several times what is copied
    /// in at once.
    const LONG: u32 = 150_000;

    /// What a `fetch` answers that hands its whole body over as one part.
    fn answered_whole() -> JsValue {
        let mut left = Some(JsValue::from(Uint8Array::new_with_length(LONG)));
        let read = Closure::<dyn FnMut() -> Promise>::new(move || {
            let part = left.take().unwrap_or(JsValue::UNDEFINED);
            Promise::resolve(&JsValue::from(object(&[("value", part)])))
        });
        let reader = object(&[("read", read.into_js_value())]);
        let reads = Closure::<dyn FnMut() -> JsValue>::new(move || JsValue::from(reader.clone()));
        let body = object(&[("getReader", reads.into_js_value())]);
        JsValue::from(object(&[
            ("status", 200.into()),
            ("headers", Array::new().into()),
            ("body", body.into()),
        ]))
    }

    /// What was wrong with how a body that comes in one part is read: whole
    /// where the method is answered with one, and not at all where it is not,
    /// though the `fetch` it is handed answers a `HEAD` with a body as well.
    async fn parted(service: &str) -> Vec<String> {
        let fetch = Closure::<dyn FnMut() -> JsValue>::new(answered_whole);
        let handed: Function = fetch.as_ref().clone().unchecked_into();
        let policy = Policy::STANDARD.outward(Outward::InternalAllowed);
        let Ok(client) = client_through(policy, handed) else {
            return vec!["no client is made to read one part through".to_owned()];
        };
        let mut wrong = Vec::new();
        for (method, expected) in [(Method::Get, LONG), (Method::Head, 0)] {
            let url = SecretText::plain(format!("{service}/said"));
            let read = match client.send(Request::new(method, url)).await {
                Ok(answer) => answer.body.unwrap_or_default().len().to_string(),
                Err(error) => error.to_string(),
            };
            if read != expected.to_string() {
                wrong.push(format!(
                    "a body in one part, answered to {method}: {read}, not {expected}"
                ));
            }
        }
        wrong
    }

    /// What the suite does not ask of a body read as it arrives: that a
    /// reader which rests longer than the policy's idle between two pieces is
    /// not given up on for it, and that a piece it gives up waiting for is
    /// the next one's. What is wrong where either is not so.
    async fn rested(service: &str) -> Result<(), String> {
        let idle = Duration::from_millis(200);
        let policy = Policy::STANDARD
            .outward(Outward::InternalAllowed)
            .idle(Timeout::new(idle).map_err(|none| none.to_string())?);
        let client =
            lunarlight_egress_fetch::client(policy).map_err(|unkept| unkept.to_string())?;
        let url = SecretText::plain(format!("{service}/trickling"));
        let streamed = client.stream(Request::new(Method::Get, url)).await;
        let mut streamed = streamed.map_err(|error| error.to_string())?;
        let first = streamed.piece().await;
        first.map_err(|error| error.to_string())?;
        // Asked for and given up on at once, and then left alone.
        let given_up = lunarlight_testkit::answered(streamed.piece());
        drop(given_up);
        FetchTimer.sleep(idle.saturating_mul(2)).await;
        let read = streamed.read();
        let whole = streamed.whole().await.map_err(|error| error.to_string())?;
        let rest = whole.body.unwrap_or_default().len();
        match read.saturating_add(rest) {
            40 => Ok(()),
            other => Err(format!(
                "a body read with a rest came to {other} bytes, not 40"
            )),
        }
    }

    /// Runs the suite against `service`, with `timers` counting the timers
    /// the Worker set that wait, and answers what failed.
    #[wasm_bindgen]
    pub async fn conformance(service: String, timers: Function) -> String {
        // workerd reads a header's bytes as UTF-8, where Fetch reads
        // each as a character of its own.
        let reads = HeaderBytes::Utf8;
        let suite = egress_conformance(lunarlight_egress_fetch::client, &service, reads).await;
        let streamed = streamed_conformance(lunarlight_egress_fetch::client, &service, reads).await;
        let mut failures = timed(&service, &timers).await;
        failures.extend(aborted(&service).await.err());
        failures.extend(paged(&service).await);
        failures.extend(through(&service).await);
        failures.extend(parted(&service).await);
        failures.extend(rested(&service).await.err());
        if streamed != CONFORMS {
            failures.insert(0, format!("streamed: {streamed}"));
        }
        if suite != CONFORMS {
            failures.insert(0, suite);
        }
        said(failures.into_iter().map(Err::<(), String>))
    }
}
