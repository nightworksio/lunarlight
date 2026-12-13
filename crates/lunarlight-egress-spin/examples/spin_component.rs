//! The suite of every host that connects by itself, as a component that serves
//! it, which `component.rs` runs under a component host.

#[cfg(all(target_os = "wasi", target_env = "p2"))]
#[path = "../../lunarlight-egress/tests/hosted/suite.rs"]
mod suite;

#[cfg(all(target_os = "wasi", target_env = "p2"))]
#[path = "component/answer.rs"]
mod answer;

#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod component {
    use wasip2::exports::http::incoming_handler::{Guest, IncomingRequest, ResponseOutparam};

    struct Component;

    impl Guest for Component {
        /// Runs the suite against the service the query names, and answers what
        /// failed.
        fn handle(request: IncomingRequest, out: ResponseOutparam) {
            let path = request.path_with_query().unwrap_or_default();
            let (_, service) = path.split_once('?').unwrap_or_default();
            let suite = crate::suite::conformance(lunarlight_egress_spin::client, service);
            crate::answer::serve(out, suite);
        }
    }

    wasip2::http::proxy::export!(Component);
}
