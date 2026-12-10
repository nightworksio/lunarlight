use std::collections::VecDeque;
use std::future::{Future, ready};
use std::sync::Mutex;

use lunarlight_secret::SecretText;

use super::*;
use crate::error::UnansweredKind;
use crate::headers::Headers;
use crate::method::Method;
use crate::testing::now;

/// A client that answers with each of its responses in turn, and with
/// nothing once they are spent, keeping the URL of each request sent.
struct Script {
    answers: Mutex<VecDeque<Response>>,
    sent: Mutex<Vec<String>>,
}

impl Script {
    fn new(answers: impl IntoIterator<Item = Response>) -> Self {
        Self {
            answers: Mutex::new(answers.into_iter().collect()),
            sent: Mutex::new(Vec::new()),
        }
    }
}

impl Http for Script {
    fn send(&self, request: Request) -> impl Future<Output = Result<Response, HttpError>> + Send {
        self.sent
            .lock()
            .unwrap()
            .push(request.url.expose().to_string());
        let answer = self.answers.lock().unwrap().pop_front().ok_or_else(|| {
            HttpError::new(UnansweredKind::Unconnected, &request.url, "nothing left")
        });
        ready(answer)
    }
}

/// Why the pages below fail: the client's, or a page they refuse.
#[derive(Debug, PartialEq)]
enum Failed {
    Unanswered(UnansweredKind),
    UnansweredAt(u32),
    Refused(u16),
}

impl From<HttpError> for Failed {
    fn from(error: HttpError) -> Self {
        Self::Unanswered(error.unanswered())
    }
}

/// Reads pages numbered from 1 until one is empty, counting the items.
struct Pages {
    page: u32,
    items: usize,
}

fn page(number: u32) -> Request {
    let url = format!("https://api.example/items?page={number}");
    Request::new(Method::Get, SecretText::plain(url))
}

impl Flow for Pages {
    type Output = usize;
    type Error = Failed;

    fn start(&mut self) -> Request {
        self.page = 1;
        self.items = 0;
        page(1)
    }

    fn answer(&mut self, response: Response) -> Result<Step<usize>, Failed> {
        if !response.succeeded() {
            return Err(Failed::Refused(response.status));
        }
        let items = response.body.unwrap_or_default().len();
        if items == 0 {
            return Ok(Step::Done(self.items));
        }
        self.items = self.items.saturating_add(items);
        self.page = self.page.saturating_add(1);
        Ok(Step::Send(page(self.page)))
    }
}

fn answer(status: u16, body: &str) -> Response {
    Response::new(status, Headers::new(), body)
}

fn pages() -> Pages {
    Pages { page: 0, items: 0 }
}

#[test]
fn a_flow_is_sent_each_request_it_asks_for_until_it_is_done() {
    let client = Script::new([answer(200, "ab"), answer(200, "c"), answer(200, "")]);
    assert_eq!(now(run(pages(), &client)), Ok(3));
    assert_eq!(
        *client.sent.lock().unwrap(),
        [1, 2, 3].map(|n| format!("https://api.example/items?page={n}"))
    );
}

#[test]
fn a_flow_s_own_refusal_ends_it() {
    let client = Script::new([answer(200, "ab"), answer(503, "")]);
    assert_eq!(now(run(pages(), &client)), Err(Failed::Refused(503)));
}

#[test]
fn nothing_answered_is_the_flow_s_error_made_of_the_client_s() {
    let client = Script::new([answer(200, "ab")]);
    assert_eq!(
        now(run(pages(), &client)),
        Err(Failed::Unanswered(UnansweredKind::Unconnected))
    );
}

/// The pages, where nothing answering a request is told with the page it
/// asked for.
struct Placed(Pages);

impl Flow for Placed {
    type Output = usize;
    type Error = Failed;

    fn start(&mut self) -> Request {
        self.0.start()
    }

    fn answer(&mut self, response: Response) -> Result<Step<usize>, Failed> {
        self.0.answer(response)
    }

    fn unanswered(&self, _: HttpError) -> Failed {
        Failed::UnansweredAt(self.0.page)
    }
}

#[test]
fn nothing_answered_is_told_as_the_flow_tells_it() {
    let client = Script::new([answer(200, "ab")]);
    assert_eq!(
        now(run(Placed(pages()), &client)),
        Err(Failed::UnansweredAt(2))
    );
    let mut placed = Placed(pages());
    let _ = placed.start();
    assert_eq!(placed.answer(answer(200, "")).ok().map(|_| ()), Some(()));
}

#[test]
fn a_flow_answered_by_hand_starts_over_when_it_is_started_again() {
    let mut flow = pages();
    let _ = flow.start();
    let Ok(Step::Send(second)) = flow.answer(answer(200, "x")) else {
        panic!("a page with items asks for the next");
    };
    assert_eq!(
        second.url.expose().as_str(),
        "https://api.example/items?page=2"
    );
    assert_eq!(
        flow.start().url.expose().as_str(),
        "https://api.example/items?page=1"
    );
    assert!(matches!(flow.answer(answer(200, "")), Ok(Step::Done(0))));
    assert!(format!("{:?}", Step::<()>::Done(())).contains("Done"));
}
