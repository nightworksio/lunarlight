use std::sync::atomic::{AtomicBool, Ordering};
use std::task::Poll;

use http::header::{CONTENT_LANGUAGE, VARY};
use http::{Request, StatusCode};
use lunarlight_said::Says as _;
use serde_json::Value;

use super::*;
use crate::answer::Response;
use crate::testing::header;
use crate::{Cors, FeatureRefusal, Refusal};

/// Readers whose languages are the request's `Accept-Language`, as they are
/// written: `nl` and `nl-BE` have every message but the one of the id
/// `gone`, which `nl-BE` alone lacks where `near`, and `fr` has none.
struct Asked {
    gone: &'static str,
    near: bool,
}

struct Asking {
    languages: Vec<String>,
    gone: &'static str,
    near: bool,
    told: AtomicBool,
}

/// Readers who lack no message.
fn all() -> Asked {
    Asked {
        gone: "",
        near: false,
    }
}

impl Readers for Asked {
    fn reader(&self, request: &mut Parts) -> Arc<dyn Reader> {
        let asked = request.headers.get("accept-language");
        let language = asked.and_then(|value| value.to_str().ok());
        Arc::new(Asking {
            languages: language
                .unwrap_or("fr")
                .split(", ")
                .map(str::to_owned)
                .collect(),
            gone: self.gone,
            near: self.near,
            told: AtomicBool::new(false),
        })
    }
}

impl Reader for Asking {
    fn languages(&self) -> Vec<String> {
        self.languages.clone()
    }

    fn told(&self, said: &Said<'_>, language: &str) -> Option<String> {
        self.told.store(true, Ordering::Relaxed);
        let gone = said.id() == self.gone && (!self.near || language == "nl-BE");
        let known = language.starts_with("nl") && !gone;
        known.then(|| format!("<{language}: {}>", said.id()))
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

fn document(response: &Response) -> Value {
    serde_json::from_slice(response.body()).unwrap()
}

#[test]
fn a_refusal_is_told_in_the_language_of_its_reader() {
    let app = App::new(()).readers(all());
    let dutch = answered(&app, "GET", "/none", "nl");
    assert_eq!(document(&dutch)["detail"], "<nl: moth.refused.not_found>");
    let id = &document(&dutch)["message"]["detail"]["id"];
    assert_eq!(id, "moth.refused.not_found");
    assert_eq!(document(&dutch)["title"], "<nl: moth.title.not_found>");
    assert_eq!(header(&dutch, CONTENT_LANGUAGE), Some("nl"));
    assert_eq!(header(&dutch, VARY), Some("Accept-Language"));
    // A reader of none of the languages reads the English, as each does of
    // an application that knows none.
    let readers = (&app, Some("Accept-Language"));
    for (app, varies) in [readers, (&App::new(()), None)] {
        let english = answered(app, "GET", "/none", "fr");
        let detail = &document(&english)["detail"];
        assert_eq!(detail, "no route answers the request's path");
        assert_eq!(header(&english, CONTENT_LANGUAGE), None);
        assert_eq!(header(&english, VARY), varies);
    }
}

/// Both sentences are in `nl`, and the reader asked for `nl-BE` before it.
#[test]
fn a_refusal_is_told_whole_in_the_nearest_language_that_has_all_of_it() {
    for gone in ["moth.title.not_found", "moth.refused.not_found"] {
        let app = App::new(()).readers(Asked { gone, near: true });
        let response = answered(&app, "GET", "/none", "nl-BE, nl");
        let told = document(&response);
        assert_eq!(told["title"], "<nl: moth.title.not_found>");
        assert_eq!(told["detail"], "<nl: moth.refused.not_found>");
        assert_eq!(header(&response, CONTENT_LANGUAGE), Some("nl"));
    }
    let app = App::new(()).readers(all());
    let response = answered(&app, "GET", "/none", "nl-BE, nl");
    assert_eq!(header(&response, CONTENT_LANGUAGE), Some("nl-BE"));
}

/// The name of 418 is no message, so the whole is in no one language.
#[test]
fn a_title_that_is_no_message_leaves_the_language_unsaid() {
    let pot = || async {
        let what = lunarlight_said::Sentence::plain("acme.pot", "It is a pot.");
        let refused = FeatureRefusal::new("a pot", "pot", StatusCode::IM_A_TEAPOT);
        let refused = refused.saying(what.clone(), [what.clone(), what.clone(), what]);
        Err::<(), Refusal>(refused.into())
    };
    let app = App::new(()).readers(all()).get("/pot", pot).unwrap();
    let response = answered(&app, "GET", "/pot", "nl");
    assert_eq!(document(&response)["detail"], "<nl: acme.pot>");
    assert_eq!(header(&response, CONTENT_LANGUAGE), None);
}

#[test]
fn a_text_that_is_no_message_stays_as_it_is() {
    let refused = || async {
        let refused = FeatureRefusal::new("off", "closed", StatusCode::CONFLICT);
        Err::<(), Refusal>(refused.into())
    };
    let app = App::new(()).readers(all());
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
    let app = App::new(()).readers(all());
    let app = app.cors(cors);
    let response = answered(&app, "GET", "/none", "nl");
    let varies = header(&response, VARY).unwrap().to_ascii_lowercase();
    assert!(varies.contains("accept-language"), "{varies}");
    assert!(varies.contains("origin"), "{varies}");
}

#[test]
fn a_page_of_the_application_s_is_told_who_reads_it() {
    let page = |refusal: &Refusal, _: &Parts, reader: Option<&dyn Reader>| {
        let sentence = refusal.sentence()?;
        let told = super::told(reader?, &sentence.said())?;
        Some(Response::new(told.text.into_bytes()))
    };
    let app = App::new(()).readers(all()).refusals(page);
    let dutch = answered(&app, "GET", "/none", "nl");
    assert_eq!(dutch.body(), b"<nl: moth.refused.not_found>");
    assert_eq!(header(&dutch, VARY), Some("Accept-Language"));
    let french = answered(&app, "GET", "/none", "fr");
    assert_eq!(document(&french)["kind"], "not_found");
}

/// A host answers what a connection's own check refuses by `App::refuse`,
/// to whoever the request it let past was read for.
#[test]
fn a_connection_that_is_refused_is_told_its_reader_s_language() {
    let app = App::new(()).readers(all());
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
    assert_eq!(document(&refused)["detail"], "<nl: moth.refused.handshake>");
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
    let given = app().readers(all());
    assert_eq!(crate::testing::unwired(given), Vec::<String>::new());
}

#[cfg(feature = "problem")]
mod problems {
    use lunarlight_problem::Problem;

    use super::*;

    lunarlight_problem::codes! {
        index: "https://acme.example/errors",
        NOWHERE = "ACME-1" {
            status: 404,
            title: "Nowhere",
            title_id: "acme.nowhere",
            docs: "Go elsewhere.",
        },
        UNTITLED = "ACME-2" { status: 404, title: "Nowhere", docs: "Go elsewhere." }
    }

    fn app(gone: &'static str) -> App<()> {
        App::new(())
            .readers(Asked { gone, near: false })
            .codes(|refusal| matches!(refusal, Refusal::NotFound).then_some(NOWHERE))
    }

    #[test]
    fn a_problem_is_told_whole_in_one_language() {
        let response = answered(&app(""), "GET", "/none", "nl");
        let told = document(&response);
        assert_eq!(told["code"], "ACME-1");
        assert_eq!(told["title"], "<nl: acme.nowhere>");
        assert_eq!(told["detail"], "<nl: moth.explained.not_found.what>");
        assert_eq!(told["means"], "<nl: moth.undone>");
        assert_eq!(told["todo"], "<nl: moth.explained.not_found.todo>");
        assert_eq!(header(&response, CONTENT_LANGUAGE), Some("nl"));
    }

    #[test]
    fn one_sentence_in_another_language_leaves_the_problem_in_english() {
        for gone in [
            "moth.undone",
            "moth.explained.not_found.todo",
            "acme.nowhere",
        ] {
            let response = answered(&app(gone), "GET", "/none", "nl");
            let told = document(&response);
            assert_eq!(told["detail"], "Nothing is found at the request's path.");
            assert_eq!(told["means"], "The request was not acted on.");
            assert_eq!(header(&response, CONTENT_LANGUAGE), None);
        }
    }

    #[test]
    fn a_title_that_is_no_message_leaves_the_language_of_a_problem_unsaid() {
        let coded = |refusal: &Refusal| matches!(refusal, Refusal::NotFound).then_some(UNTITLED);
        let app = App::new(()).readers(all()).codes(coded);
        let response = answered(&app, "GET", "/none", "nl");
        assert_eq!(document(&response)["title"], "Nowhere");
        assert_eq!(document(&response)["means"], "<nl: moth.undone>");
        assert_eq!(header(&response, CONTENT_LANGUAGE), None);
    }

    #[test]
    fn a_problem_of_a_handler_s_that_is_no_message_stays_as_it_is() {
        let app = App::new(()).readers(all());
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
