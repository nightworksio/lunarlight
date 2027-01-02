//! The `session/signed/` cases: flows sent through one session, as the head
//! of `vectors.rs` describes them.

use lunarlight_http::{Headers, Jar, Method, Request, Response, Session, SessionError};
use lunarlight_secret::{Bound, SecretText};
use lunarlight_testkit::StoppedClock;
use lunarlight_testkit::exchange::{self, Each};
use serde::Deserialize;
use serde_json::{Value as Json, json};

use crate::runner::Input;

/// How the session of a case is opened and carried.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Setup {
    pub(crate) opening: String,
    pub(crate) sign_in: Option<String>,
    pub(crate) header: Option<String>,
    pub(crate) refused_with: Option<u16>,
    pub(crate) hosts: Option<Vec<String>>,
}

/// One answer of a case, to whichever request is sent next.
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub(crate) struct Answered {
    pub(crate) status: u16,
    pub(crate) headers: Vec<(String, String)>,
}

/// A request sent, as a vector holds it: its method and URL, its `Cookie`,
/// the header the session rides in, and the kind of refusal of the token
/// it carries where no client sends it for that.
fn seen(request: &Request, header: Option<&str>) -> Json {
    json!({
        "request": format!("{} {}", request.method.as_str(), &*request.url.expose()),
        "cookie": exchange::header(request, "Cookie"),
        "header": header.and_then(|name| exchange::header(request, name)),
        "misdirected": request.misdirected().map(|refused| refused.kind()),
    })
}

/// The answer to a vector below `session/signed/`.
pub(crate) fn answer(input: &Input) -> Json {
    let setup = input
        .session
        .as_ref()
        .expect("the vector names its session");
    let jar = Jar::new(StoppedClock::default());
    let header = setup.header.as_deref();
    let mut session = match setup.opening.as_str() {
        "sign_in" => {
            let url = setup.sign_in.as_deref().expect("a sign-in names its URL");
            let sign_in = Request::new(Method::Post, SecretText::plain(url));
            let session = Session::signing_in(jar, sign_in);
            match header {
                Some(header) => session.carried_in(header),
                None => session,
            }
        }
        "handed" => Session::handed(jar, header.expect("a handed session names its header")),
        other => panic!("{other} is no way a session is opened"),
    };
    if let Some(status) = setup.refused_with {
        session = session.refused_with(status);
    }
    if let Some(hosts) = &setup.hosts {
        session = session.for_hosts(Bound::new(hosts).expect("the vector names hosts"));
    }
    let mut answers = input
        .answers
        .clone()
        .expect("the vector names its answers")
        .into_iter()
        .map(|next| Response::new(next.status, Headers::received(next.headers), ""));
    let mut sent = Vec::new();
    let mut runs = Vec::new();
    for urls in input.runs.clone().expect("the vector names its runs") {
        let mut flow = session.signed(Each::<SessionError>::new(urls));
        let ran = exchange::driven(&mut flow, &mut answers);
        sent.extend(ran.sent.iter().map(|request| seen(request, header)));
        let outcome = match ran.came.expect("the vector answers each request sent") {
            Ok(found) => json!({ "found": found }),
            Err(refused) => json!({ "error": refused.kind(), "status": refused.status() }),
        };
        runs.push(outcome);
    }
    assert!(
        answers.next().is_none(),
        "the vector answers more than was sent"
    );
    json!({ "ok": { "sent": sent, "runs": runs } })
}
