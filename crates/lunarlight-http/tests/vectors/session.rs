//! The `session/signed/` cases: flows sent through one session, as the head
//! of `vectors.rs` describes them.

use lunarlight_http::{Flow, Headers, Jar, Method, Request, Response, Session, SessionError, Step};
use lunarlight_secret::SecretText;
use lunarlight_testkit::FakeClock;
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
}

/// One answer of a case, to whichever request is sent next.
#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
pub(crate) struct Answered {
    pub(crate) status: u16,
    pub(crate) headers: Vec<(String, String)>,
}

/// Asks for each URL in turn with `GET`, and finds the status each was
/// answered with.
struct Each {
    urls: Vec<String>,
    found: Vec<u16>,
}

impl Flow for Each {
    type Output = Vec<u16>;
    type Error = SessionError;

    fn start(&mut self) -> Request {
        self.found.clear();
        get(&self.urls[0])
    }

    fn answer(&mut self, response: Response) -> Result<Step<Vec<u16>>, SessionError> {
        self.found.push(response.status);
        Ok(match self.urls.get(self.found.len()) {
            Some(url) => Step::Send(get(url)),
            None => Step::Done(std::mem::take(&mut self.found)),
        })
    }
}

fn get(url: &str) -> Request {
    Request::new(Method::Get, SecretText::plain(url))
}

/// A request sent, as a vector holds it: its method and URL, its `Cookie`,
/// and the header the session rides in.
fn seen(request: &Request, header: Option<&str>) -> Json {
    let shown = |name: &str| {
        request
            .headers
            .get(name)
            .map(|value| value.expose().to_string())
    };
    json!({
        "request": format!("{} {}", request.method.as_str(), &*request.url.expose()),
        "cookie": shown("Cookie"),
        "header": header.and_then(shown),
    })
}

/// The answer to a vector below `session/signed/`.
pub(crate) fn answer(input: &Input) -> Json {
    let setup = input.session.as_ref().expect("the vector names its session");
    let jar = Jar::new(FakeClock::default());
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
    let mut answers = input
        .answers
        .clone()
        .expect("the vector names its answers")
        .into_iter();
    let mut sent = Vec::new();
    let mut runs = Vec::new();
    for urls in input.runs.clone().expect("the vector names its runs") {
        let mut flow = session.signed(Each {
            urls,
            found: Vec::new(),
        });
        let mut request = flow.start();
        let outcome = loop {
            sent.push(seen(&request, header));
            let next = answers.next().expect("the vector answers each request sent");
            let response = Response::new(next.status, Headers::received(next.headers), "");
            match flow.answer(response) {
                Ok(Step::Send(following)) => request = following,
                Ok(Step::Done(found)) => break json!({ "found": found }),
                Err(refused) => {
                    break json!({ "error": refused.kind(), "status": refused.status() });
                }
            }
        };
        runs.push(outcome);
    }
    assert!(answers.next().is_none(), "the vector answers more than was sent");
    json!({ "ok": { "sent": sent, "runs": runs } })
}
