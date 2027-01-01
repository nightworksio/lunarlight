//! The suite of every host that connects by itself, as a component that serves
//! it, which `component.rs` runs under a component host.

#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod component {
    use std::time::Duration;

    use lunarlight_egress::{Outward, Policy, Timeout};
    use lunarlight_http::{Http, Method, Request};
    use lunarlight_secret::SecretText;
    use lunarlight_testkit::hosted;
    use wasip2::exports::http::incoming_handler::{Guest, IncomingRequest, ResponseOutparam};

    /// A body larger than what a connection holds, so that the host waits
    /// for room to write it, again and again.
    const SIPPED: usize = 16 * 1_048_576;

    /// How long the client waits with nothing taken: the suite's own idle.
    const IDLE: Timeout = match Timeout::new(Duration::from_millis(400)) {
        Ok(idle) => idle,
        Err(_) => Timeout::seconds::<1>(),
    };

    struct Component;

    impl Guest for Component {
        /// Runs the suite against the service the query names, once with
        /// whole bodies and once with streamed ones, and this
        /// host's own case past it, and answers what failed.
        fn handle(request: IncomingRequest, out: ResponseOutparam) {
            let path = request.path_with_query().unwrap_or_default();
            let (_, service) = path.split_once('?').unwrap_or_default();
            let reads = hosted::HeaderBytes::Latin1;
            let said = async {
                let suite =
                    hosted::egress_conformance(lunarlight_egress_wasi::client, service, reads)
                        .await;
                let suite = (suite != hosted::CONFORMS).then_some(suite);
                let streamed =
                    hosted::streamed_conformance(lunarlight_egress_wasi::client, service, reads)
                        .await;
                let streamed =
                    (streamed != hosted::CONFORMS).then(|| format!("streamed: {streamed}"));
                let sipped = sipped(service).await;
                let failures = suite.into_iter().chain(streamed).chain(sipped);
                hosted::said(failures.map(Err::<(), String>))
            };
            hosted::serve(out, said);
        }
    }

    /// What is wrong with how a body the service takes a part at a time is
    /// sent, by a client that waits no longer than its idle and has no
    /// total, or nothing: the parts are closer together than the idle and
    /// longer than it in all, so it is sent whole where each part the host
    /// takes sets the idle again.
    async fn sipped(service: &str) -> Option<String> {
        let policy = Policy::STANDARD
            .outward(Outward::InternalAllowed)
            .idle(IDLE)
            .without_total();
        let client = match lunarlight_egress_wasi::client(policy) {
            Ok(client) => client,
            Err(unkept) => return Some(format!("a sipping client: {unkept}")),
        };
        let url = SecretText::plain(format!("{service}/sipping"));
        let request = Request::new(Method::Post, url).body("a".repeat(SIPPED));
        let answered = client.send(request).await;
        let came = match answered {
            Ok(response) => {
                let body = response.body.unwrap_or_default();
                format!("{} {}", response.status, String::from_utf8_lossy(&body))
            }
            Err(error) => error.unanswered().name().to_owned(),
        };
        let expected = format!("200 {} {SIPPED}", "a".repeat(SIPPED / 524_288));
        (came != expected).then(|| format!("a body taken a part at a time: {came}, not {expected}"))
    }

    wasip2::http::proxy::export!(Component);
}
