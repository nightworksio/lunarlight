//! The suite of every host that connects by itself, as a component that serves
//! it, which `component.rs` runs under a component host.

#[cfg(all(target_os = "wasi", target_env = "p2"))]
mod component {
    use lunarlight_testkit::hosted;
    use wasip2::exports::http::incoming_handler::{Guest, IncomingRequest, ResponseOutparam};

    struct Component;

    impl Guest for Component {
        /// Runs the suite against the service the query names, and answers what
        /// failed.
        fn handle(request: IncomingRequest, out: ResponseOutparam) {
            let path = request.path_with_query().unwrap_or_default();
            let (_, service) = path.split_once('?').unwrap_or_default();
            let reads = hosted::HeaderBytes::Latin1;
            let suite = hosted::egress_conformance(lunarlight_egress_spin::client, service, reads);
            hosted::serve(out, suite);
        }
    }

    wasip2::http::proxy::export!(Component);
}
