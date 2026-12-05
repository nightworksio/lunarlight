//! The suite of every host that connects by itself, as a component that serves
//! it, which `component.rs` runs under a component host.

#[cfg(all(target_os = "wasi", target_env = "p2"))]
#[path = "../../lunarlight-egress/tests/hosted/suite.rs"]
mod suite;

#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod component {
    use std::pin::pin;
    use std::task::{Context, Poll, Waker};

    use wasip2::exports::http::incoming_handler::{Guest, IncomingRequest, ResponseOutparam};
    use wasip2::http::types::{Fields, OutgoingBody, OutgoingResponse};

    struct Component;

    impl Guest for Component {
        /// Runs the suite against the service the query names, and answers what
        /// failed.
        fn handle(request: IncomingRequest, out: ResponseOutparam) {
            let path = request.path_with_query().unwrap_or_default();
            let (_, service) = path.split_once('?').unwrap_or_default();
            let suite = crate::suite::conformance(lunarlight_egress_spin::client, service);
            // No executor: every request is over by the time it is polled.
            let said = match pin!(suite).poll(&mut Context::from_waker(Waker::noop())) {
                Poll::Ready(said) => said,
                Poll::Pending => "a request was left waiting".to_owned(),
            };
            answer(out, &said);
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
