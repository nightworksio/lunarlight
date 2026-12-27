use std::sync::atomic::{AtomicBool, Ordering};
use std::task::Poll;

use http::header::{CONTENT_LANGUAGE, VARY};
use http::{Request, StatusCode};
use lunarlight_said::Says as _;
use serde_json::Value;

use super::*;
use crate::answer::Response;
use crate::{Cors, FeatureRefusal, Refusal};

/// Readers whose language is the request's `Accept-Language`, whole: `nl`
/// has every message but the one of the id `gone`, and `fr` none.
struct Asked {
    gone: &'static str,
}

struct Asking {
    language: String,
    gone: &'static str,
    told: AtomicBool,
}

impl Readers for Asked {
    fn reader(&self, request: &mut Parts) -> Arc<dyn Reader> {
        let asked = request.headers.get("accept-language");
        let language = asked.and_then(|value| value.to_str().ok());
        Arc::new(Asking {
            language: language.unwrap_or("en").to_owned(),
            gone: self.gone,
            told: AtomicBool::new(false),
        })
    }
}

impl Reader for Asking {
    fn told(&self, said: &Said<'_>) -> Option<Told> {
        if self.language != "nl" {
            return None;
        }
        self.told.store(true, Ordering::Relaxed);
        // One that is not there is told in another language.
        let language = if said.id() == self.gone { "en" } else { "nl" };
        Some(Told {
            text: format!("<{}>", said.id()),
            language: language.to_owned(),
        })
    }

    fn varies(&self) -> Option<&str> {
        self.told
            .load(Ordering::Relaxed)
            .then_some("Accept-Language")
    }
}

fn answered(app: &App<()>, method: &str, path: &str, language: &str) -> Response {
    let request = Request::builder()
        .method(method)
        .uri(path)
        .header("accept-language", language)
        .header("origin", "https://pages.example")
        .body(Vec::new())
        .unwrap();
    match lunarlight_port::poll_once(app.answer(request)) {
        Poll::Ready(response) => response,
        Poll::Pending => panic!("the handler answers at once"),
    }
}

fn header(response: &Response, name: http::HeaderName) -> Option<&str> {
    response
        .headers()
        .get(name)
        .map(|value| value.to_str().unwrap())
}

fn document(response: &Response) -> Value {
    serde_json::from_slice(response.body()).unwrap()
}

#[test]
fn a_refusal_is_told_in_the_language_of_its_reader() {
    let app = App::new(()).readers(Asked { gone: "" });
    let dutch = answered(&app, "GET", "/none", "nl");
    assert_eq!(document(&dutch)["detail"], "<moth.refused.not_found>");
    let id = &document(&dutch)["message"]["detail"]["id"];
    assert_eq!(id, "moth.refused.not_found");
    assert_eq!(header(&dutch, CONTENT_LANGUAGE), Some("nl"));
    assert_eq!(header(&dutch, VARY), Some("Accept-Language"));
    // A reader of none of the languages reads the English, as each does of
    // an application that knows none.
    for app in [&app, &App::new(())] {
        let english = answered(app, "GET", "/none", "fr");
        let detail = &document(&english)["detail"];
        assert_eq!(detail, "no route answers the request's path");
        assert_eq!(header(&english, CONTENT_LANGUAGE), None);
        assert_eq!(header(&english, VARY), None);
    }
}

#[test]
fn a_text_that_is_no_message_stays_as_it_is() {
    let refused = || async {
        let refused = FeatureRefusal::new("off", "closed", StatusCode::CONFLICT);
        Err::<(), Refusal>(refused.into())
    };
    let app = App::new(()).readers(Asked { gone: "" });
    let app = app.get("/closed", refused).unwrap();
    let response = answered(&app, "GET", "/closed", "nl");
    assert_eq!(document(&response)["detail"], "off");
    assert_eq!(document(&response).get("message"), None);
    assert_eq!(header(&response, CONTENT_LANGUAGE), None);
}

/// What CORS varies by is kept beside it.
#[test]
fn an_answer_varies_by_all_it_was_chosen_by() {
    let cors = Cors::origins(["https://pages.example"]).unwrap();
    let app = App::new(()).readers(Asked { gone: "" });
    let app = app.cors(cors);
    let response = answered(&app, "GET", "/none", "nl");
    let varies = header(&response, VARY).unwrap().to_ascii_lowercase();
    assert!(varies.contains("accept-language"), "{varies}");
    assert!(varies.contains("origin"), "{varies}");
}

#[test]
fn a_page_of_the_application_s_is_told_who_reads_it() {
    let page = |refusal: &Refusal, reader: Option<&dyn Reader>| {
        let sentence = refusal.sentence()?;
        let told = reader?.told(&sentence.said())?;
        Some(Response::new(told.text.into_bytes()))
    };
    let app = App::new(()).readers(Asked { gone: "" }).refusals(page);
    let dutch = answered(&app, "GET", "/none", "nl");
    assert_eq!(dutch.body(), b"<moth.refused.not_found>");
    assert_eq!(header(&dutch, VARY), Some("Accept-Language"));
    let french = answered(&app, "GET", "/none", "fr");
    assert_eq!(document(&french)["kind"], "not_found");
}

/// A host answers what a connection's own check refuses by `App::refuse`,
/// to whoever the request it let past was read for.
#[test]
fn a_connection_that_is_refused_is_told_its_reader_s_language() {
    let app = App::new(()).readers(Asked { gone: "" });
    let request = Request::get("/")
        .header("accept-language", "nl")
        .body(())
        .unwrap();
    let (mut parts, ()) = request.into_parts();
    let Poll::Ready(admitted) = lunarlight_port::poll_once(app.admit(&mut parts)) else {
        panic!("it is let past at once");
    };
    assert!(admitted.is_ok(), "{admitted:?}");
    let refused = app.refuse(&parts, Refusal::Handshake);
    assert_eq!(document(&refused)["detail"], "<moth.refused.handshake>");
}

/// What a handler reads of its reader, which `Asked` finds.
struct Known;

impl<C> crate::Extract<C> for Known {
    type Refused = std::convert::Infallible;

    fn wiring() -> crate::Wiring {
        crate::Wiring::of(crate::Need::reader::<Asked>("a reader", "`Asked`"))
    }

    fn extract(_: &crate::Incoming, _: &Arc<C>) -> Result<Self, Self::Refused> {
        Ok(Self)
    }
}

#[test]
fn a_handler_that_asks_for_its_reader_needs_what_finds_one() {
    async fn read(_: Known) -> &'static str {
        "read"
    }
    let app = || App::new(()).get("/", read).unwrap();
    assert_eq!(
        crate::testing::unwired(app()),
        ["GET / takes a reader, which `Asked` gives"]
    );
    let given = app().readers(Asked { gone: "" });
    assert_eq!(crate::testing::unwired(given), Vec::<String>::new());
}

#[cfg(feature = "problem")]
mod problems {
    use lunarlight_problem::Problem;

    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        NOWHERE = "ACME-1" { status: 404, title: "Nowhere", docs: "Go elsewhere." }
    }

    fn app(gone: &'static str) -> App<()> {
        App::new(())
            .readers(Asked { gone })
            .codes(|refusal| matches!(refusal, Refusal::NotFound).then_some(NOWHERE))
    }

    #[test]
    fn a_problem_is_told_whole_in_one_language() {
        let response = answered(&app(""), "GET", "/none", "nl");
        let told = document(&response);
        assert_eq!(told["code"], "ACME-1");
        assert_eq!(told["detail"], "<moth.explained.not_found.what>");
        assert_eq!(told["means"], "<moth.undone>");
        assert_eq!(told["todo"], "<moth.explained.not_found.todo>");
        assert_eq!(header(&response, CONTENT_LANGUAGE), Some("nl"));
    }

    #[test]
    fn one_sentence_in_another_language_leaves_the_problem_in_english() {
        for gone in ["moth.undone", "moth.explained.not_found.todo"] {
            let response = answered(&app(gone), "GET", "/none", "nl");
            let told = document(&response);
            assert_eq!(told["detail"], "Nothing is found at the request's path.");
            assert_eq!(told["means"], "The request was not acted on.");
            assert_eq!(header(&response, CONTENT_LANGUAGE), None);
        }
    }

    #[test]
    fn a_problem_of_a_handler_s_that_is_no_message_stays_as_it_is() {
        let app = App::new(()).readers(Asked { gone: "" });
        let app = app
            .get("/own", || async {
                Err::<(), Problem>(Problem::new(NOWHERE, "Weg.", "Niets.", "Ga weg."))
            })
            .unwrap();
        let response = answered(&app, "GET", "/own", "nl");
        assert_eq!(document(&response)["detail"], "Weg.");
        assert_eq!(header(&response, CONTENT_LANGUAGE), None);
    }
}
