use std::future::ready;
use std::sync::Arc;

use lunarlight_secret::SecretText;

use super::*;
use crate::error::UnansweredKind;
use crate::headers::Headers;
use crate::method::Method;
use crate::testing::now;

/// A client that answers each request with its own URL, and nothing to one
/// that has none.
struct Echo;

impl Echo {
    fn answer(request: &Request) -> Result<Response, HttpError> {
        let url = request.url.expose();
        if url.is_empty() {
            Err(HttpError::new(
                UnansweredKind::Refused,
                &request.url,
                "it names no host",
            ))
        } else {
            Ok(Response::new(404, Headers::new(), url.as_bytes()))
        }
    }
}

impl Http for Echo {
    fn send(&self, request: Request) -> impl Future<Output = Result<Response, HttpError>> + Send {
        ready(Self::answer(&request))
    }
}

fn to(url: &str) -> Request {
    Request::new(Method::Get, SecretText::plain(url))
}

/// Code generic over the port, as a component is written: what it was
/// answered with, or the kind of error it was given.
fn asked(http: &impl Http, url: &str) -> String {
    match now(http.send(to(url))) {
        Ok(response) => String::from_utf8(response.body.unwrap()).unwrap(),
        Err(error) => error.unanswered().name().to_owned(),
    }
}

#[test]
fn a_refusal_is_an_answer_and_silence_is_the_error() {
    let refused = now(Echo.send(to("https://a.example"))).unwrap();
    assert_eq!(refused.status, 404);
    assert_eq!(asked(&Echo, ""), "refused");
}

#[test]
fn an_erased_client_answers_as_the_client_it_erases() {
    let http: &dyn DynHttp = &Echo;
    assert_eq!(
        now(http.send_boxed(to("https://b.example"))),
        Echo::answer(&to("https://b.example"))
    );
    assert_eq!(now(http.send_boxed(to(""))), Echo::answer(&to("")));
}

#[test]
fn a_trait_object_is_taken_by_code_generic_over_the_port() {
    let borrowed: &dyn DynHttp = &Echo;
    assert_eq!(asked(&borrowed, "borrowed"), "borrowed");
    let owned: Box<dyn DynHttp> = Box::new(Echo);
    assert_eq!(asked(&owned, "owned"), "owned");
    let sent: Box<dyn DynHttp + Send> = Box::new(Echo);
    assert_eq!(asked(&sent, "sent"), "sent");
    let shared: Arc<dyn DynHttp + Send> = Arc::new(Echo);
    assert_eq!(asked(&shared, "shared"), "shared");
    assert_eq!(asked(&shared, ""), "refused");
}

#[test]
fn a_borrowed_an_owned_and_a_shared_client_are_the_client() {
    assert_eq!(asked(&&Echo, "a"), "a");
    assert_eq!(asked(&Box::new(Echo), "b"), "b");
    assert_eq!(asked(&Arc::new(Echo), "c"), "c");
}

#[test]
fn a_client_and_its_future_cross_threads() {
    fn sendable<T: Send>(value: T) -> T {
        value
    }
    let shared: Arc<dyn DynHttp + Send> = sendable(Arc::new(Echo));
    let response = now(sendable(shared.send(to("https://t.example"))));
    assert_eq!(response, Echo::answer(&to("https://t.example")));
}
