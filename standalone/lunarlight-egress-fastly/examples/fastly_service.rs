//! The suite of every host that connects by itself, as a Compute program that
//! runs it against the service its argument names, with whole bodies and with
//! streamed ones, and writes what it says,
//! and then asks that a backend found under the name of the service's
//! origin but leading elsewhere, or sending another `Host`, is refused.
//! `tests/viceroy.mjs` runs it in Viceroy.

fn main() {
    #[cfg(all(target_arch = "wasm32", target_os = "wasi"))]
    run();
}

/// Runs the suite against the service, the one argument that is a URL, and
/// writes what it says. No executor runs in a Compute program: Fastly
/// answers each call before the program runs on, so what the suite does is
/// over by the time it is polled once.
#[cfg(all(target_arch = "wasm32", target_os = "wasi"))]
fn run() {
    use std::io::Write as _;

    let service = std::env::args()
        .find(|argument| argument.starts_with("http://"))
        .unwrap_or_default();
    let reads = lunarlight_testkit::hosted::HeaderBytes::Latin1;
    let suite = lunarlight_testkit::hosted::egress_conformance(
        lunarlight_egress_fastly::client,
        &service,
        reads,
    );
    let mut said =
        lunarlight_testkit::answered(suite).unwrap_or_else(|waiting| waiting.to_string());
    if said == lunarlight_testkit::hosted::CONFORMS {
        let streamed = lunarlight_testkit::hosted::streamed_conformance(
            lunarlight_egress_fastly::client,
            &service,
            reads,
        );
        said = lunarlight_testkit::answered(streamed).unwrap_or_else(|waiting| waiting.to_string());
    }
    if said == lunarlight_testkit::hosted::CONFORMS
        && let Err(why) = elsewhere_refused(&service)
    {
        said = why;
    }
    // What was not written fails the script that reads it, as no line of it
    // says the suite conforms.
    let _ = std::io::stdout().write_all(said.as_bytes());
}

/// Whether a request to the service is refused where a backend under the
/// name the client gives the service's origin, made before it by someone
/// else, leads to another port, and where one sends another `Host`. The
/// limits are none of the suite's, and another for each, so each name is
/// one nothing else took; it is written as the crate's doc says a backend
/// is named.
#[cfg(all(target_arch = "wasm32", target_os = "wasi"))]
fn elsewhere_refused(service: &str) -> Result<(), String> {
    let url = lunarlight_url::Url::parse(service).map_err(|error| error.to_string())?;
    let (Some(host), Some(port)) = (url.host_str(), url.port_or_known_default()) else {
        return Err(format!("the service's URL {service} names no origin"));
    };
    let other_port = format!("{host}:{}", port.checked_add(1).unwrap_or(1));
    refused_under_its_name(service, 1234, "leads to another port", |name| {
        fastly::Backend::builder(name, &other_port)
    })?;
    let target = format!("{host}:{port}");
    refused_under_its_name(service, 1235, "sends another Host", |name| {
        fastly::Backend::builder(name, &target).override_host("elsewhere.example")
    })
}

/// Whether a request to the service, under a policy whose connect limit is
/// `connect_ms`, is refused where the backend of its name is the one
/// `made` makes beforehand, which `what` says the difference of.
#[cfg(all(target_arch = "wasm32", target_os = "wasi"))]
fn refused_under_its_name(
    service: &str,
    connect_ms: u64,
    what: &str,
    made: impl FnOnce(&str) -> fastly::backend::BackendBuilder,
) -> Result<(), String> {
    use std::time::Duration;

    use lunarlight_egress::{Outward, Policy, Timeout};
    use lunarlight_http::{Http as _, Method, Request, UnansweredKind};
    use lunarlight_secret::SecretText;

    let connect =
        Timeout::new(Duration::from_millis(connect_ms)).map_err(|error| error.to_string())?;
    let policy = Policy {
        connect,
        ..Policy::STANDARD.outward(Outward::InternalAllowed)
    };
    let url = lunarlight_url::Url::parse(service).map_err(|error| error.to_string())?;
    let (Some(host), Some(port)) = (url.host_str(), url.port_or_known_default()) else {
        return Err(format!("the service's URL {service} names no origin"));
    };
    let name = format!(
        "{}ms {}ms http://{host}:{port}",
        policy.connect.ceil_millis(),
        policy.longest_wait().ceil_millis()
    );
    made(&name)
        .finish()
        .map_err(|error| format!("the backend {name} was not made: {error}"))?;
    let client = lunarlight_egress_fastly::client(policy).map_err(|error| error.to_string())?;
    let sent = client.send(Request::new(Method::Get, SecretText::plain(service)));
    match lunarlight_testkit::answered(sent) {
        Ok(Err(refused))
            if refused.unanswered() == UnansweredKind::Refused
                && refused.reason() == "a backend of its name leads elsewhere" =>
        {
            Ok(())
        }
        Ok(Err(other)) => Err(format!(
            "a backend under the origin's name that {what}: {other}"
        )),
        Ok(Ok(answer)) => Err(format!(
            "a backend under the origin's name that {what} was used, answered {}",
            answer.status
        )),
        Err(waiting) => Err(waiting.to_string()),
    }
}
