//! The suite of every key-value store, as a component that serves it, which
//! `component.rs` runs in Spin.

#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod component {
    use std::pin::pin;
    use std::task::{Context, Poll, Waker};

    use lunarlight_rand::SystemRandom;
    use lunarlight_store::{Failed, Kv, StoreError, Versionstamp};
    use lunarlight_store_spin::{Spin, SpinKv};
    use lunarlight_testkit::conformance::kv_conformance;
    use wasip2::exports::http::incoming_handler::{Guest, IncomingRequest, ResponseOutparam};
    use wasip2::http::types::{Fields, OutgoingBody, OutgoingResponse};

    struct Component;

    impl Guest for Component {
        /// Does what the query asks of the store `default`, and answers what came
        /// of it.
        fn handle(request: IncomingRequest, out: ResponseOutparam) {
            let path = request.path_with_query().unwrap_or_default();
            let (_, asked) = path.split_once('?').unwrap_or_default();
            // No executor: the host answers each call before the component runs on.
            let said = match pin!(said(asked)).poll(&mut Context::from_waker(Waker::noop())) {
                Poll::Ready(Ok(said)) => said,
                Poll::Ready(Err(error)) => error.to_string(),
                Poll::Pending => "a call was left waiting".to_owned(),
            };
            answer(out, &said);
        }
    }

    /// Without a query, the suite. `make=<name>` makes a key and `replace=<name>=
    /// <versionstamp>` replaces its value, each as one of the writers that
    /// `spin.mjs` sends at once, and answers whether this one won.
    async fn said(asked: &str) -> Result<String, StoreError> {
        let kv = SpinKv::making_unprotected(Spin::open("default")?, SystemRandom);
        let mut asked = asked.split('=');
        let (what, name, stamp) = (asked.next(), asked.next(), asked.next());
        let key = [
            "lunarlight-race".to_owned(),
            name.unwrap_or_default().to_owned(),
        ];
        let expected = match (what, stamp) {
            (Some("make"), None) => None,
            (Some("replace"), Some(stamp)) => Some(Versionstamp(stamp.to_owned())),
            _ => return Ok(suite(&kv).await),
        };
        let won = kv.set_if(&key, b"written".to_vec(), expected).await?;
        Ok(won.map_or_else(|| "lost".to_owned(), |stamp| format!("won {}", stamp.0)))
    }

    /// What failed of the suite, and of opening a store the manifest does not name.
    async fn suite(kv: &SpinKv<Spin, SystemRandom>) -> String {
        if let Err(failures) = kv_conformance().run(kv).await {
            return failures.to_string();
        }
        match Spin::open("lunarlight-not-given") {
            Err(refused) if refused.failed() == Failed::Refused => "it conforms".to_owned(),
            other => format!("a store the component is not given was not refused: {other:?}"),
        }
    }

    /// Answers `said`, or as much of it as the host takes: a part is not what
    /// the test waits for, so it fails on it.
    fn answer(out: ResponseOutparam, said: &str) -> Option<()> {
        let response = OutgoingResponse::new(Fields::new());
        let body = response.body().ok()?;
        ResponseOutparam::set(out, Ok(response));
        let stream = body.write().ok()?;
        for part in said.as_bytes().chunks(4096) {
            stream.blocking_write_and_flush(part).ok()?;
        }
        drop(stream);
        OutgoingBody::finish(body, None).ok()
    }

    wasip2::http::proxy::export!(Component);
}
