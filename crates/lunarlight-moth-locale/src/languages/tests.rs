use http::Request;
use lunarlight_catalog::{Catalog, Limits, source_of};
use lunarlight_locale::Direction;
use lunarlight_moth::{App, Response, TestAnswer, TestHost, TestRequest, Unheld};
use lunarlight_said::Sentence;
use lunarlight_testkit::answered;

use super::*;
use crate::Language;

/// A catalog that says one thing, in English, in Dutch and in Hebrew.
fn catalogs() -> Catalogs {
    let english = "[hello]\nnote = \"n\"\nmessage = \"Hello\"";
    let source = source_of("Hello");
    let other = |text: &str| {
        format!("[hello]\nmessage = \"{text}\"\nstate = \"reviewed\"\nsource = \"{source}\"")
    };
    let (dutch, hebrew) = (other("Hallo"), other("שלום"));
    let files = [
        ("catalog.toml", "prefix = \"acme\""),
        ("en.toml", english),
        ("he.toml", hebrew.as_str()),
        ("nl.toml", dutch.as_str()),
    ];
    let own = Catalog::read(files, Limits::new()).unwrap();
    let core = lunarlight_moth::CATALOGS.map(|files| Catalog::read(files, Limits::new()).unwrap());
    let own = Catalogs::new().drafts().with(&own).unwrap();
    core.iter()
        .fold(own, |catalogs, core| catalogs.with(core).unwrap())
}

fn tag(text: &str) -> Tag {
    text.parse().unwrap()
}

/// English, Dutch, Hebrew and Brazilian Portuguese, which has no message.
fn languages() -> Languages {
    Languages::new(tag("en"), catalogs())
        .and(tag("nl"))
        .and(tag("he"))
        .and(tag("pt-BR"))
}

/// The language `languages` finds in a request of `path` and `headers`,
/// and what an answer written by it varies by.
fn found(languages: &Languages, path: &str, headers: &[(&str, &str)]) -> (String, Option<String>) {
    let mut request = Request::get(path);
    for (name, value) in headers {
        request = request.header(*name, value.as_bytes());
    }
    let (parts, ()) = request.body(()).unwrap().into_parts();
    let asking = languages.asking(&parts);
    assert_eq!(asking.varies(), None, "nothing is written by it yet");
    let language = asking.language().as_str().to_owned();
    (language, asking.varies().map(str::to_owned))
}

fn is(language: &str, varies: Option<&str>) -> (String, Option<String>) {
    (language.to_owned(), varies.map(str::to_owned))
}

#[test]
fn an_application_that_names_no_source_has_its_first_language() {
    let asked = [("accept-language", "nl"), ("cookie", "language=nl")];
    assert_eq!(found(&languages(), "/nl", &asked), is("en", None));
}

#[test]
fn the_header_is_looked_up_among_the_languages_offered() {
    let by = languages().by(Source::Header);
    let varies = Some("Accept-Language");
    for (asked, language) in [
        ("nl-BE, en;q=0.5", "nl"),
        ("fr, nl;q=0.2", "nl"),
        ("pt-BR", "pt-BR"),
        ("pt", "en"),
        ("fr", "en"),
        ("nl;q=0, *", "en"),
        ("", "en"),
    ] {
        let headers = [("accept-language", asked)];
        assert_eq!(found(&by, "/", &headers), is(language, varies), "{asked}");
    }
    let two = [("accept-language", "fr"), ("accept-language", "he")];
    assert_eq!(found(&by, "/", &two), is("he", varies));
    assert_eq!(found(&by, "/", &[]), is("en", varies));
}

#[test]
fn a_path_names_a_language_by_its_first_part() {
    let by = languages().by(Source::Path);
    for (path, language) in [
        ("/nl", "nl"),
        ("/nl/notes", "nl"),
        ("/NL/notes", "nl"),
        ("/pt-br/notes", "pt-BR"),
        ("/notes/nl", "en"),
        ("/nl-BE", "en"),
        ("/nlx", "en"),
        ("/", "en"),
    ] {
        assert_eq!(found(&by, path, &[]), is(language, None), "{path}");
    }
}

#[test]
fn the_first_source_that_names_a_language_settles_it() {
    let by = languages()
        .by(Source::Path)
        .by(Source::Choice("language".to_owned()))
        .by(Source::Header);
    let header = ("accept-language", "he");
    let cookie = ("cookie", "a=b; language=nl");
    let both = Some("Cookie, Accept-Language");
    assert_eq!(found(&by, "/he", &[cookie, header]), is("he", None));
    assert_eq!(found(&by, "/", &[cookie, header]), is("nl", Some("Cookie")));
    assert_eq!(found(&by, "/", &[header]), is("he", both));
    for other in [
        "language=fr",
        "language=",
        "languages=nl",
        "language=\u{e9}",
    ] {
        let headers = [("cookie", other), header];
        assert_eq!(found(&by, "/", &headers), is("he", both), "{other}");
    }
    let apart = [("cookie", "a=b"), ("cookie", "language=nl")];
    assert_eq!(found(&by, "/", &apart), is("nl", Some("Cookie")));
}

async fn hello(language: Language) -> Response {
    let hello = Sentence::plain("acme.hello", "Hello");
    let told = language.say(&hello);
    let text = format!("{} {}", language.tag(), told.text);
    let mut response = Response::new(text.into_bytes());
    response.headers_mut().extend(told.header());
    response
}

async fn unread(_: Language) {}

fn host() -> TestHost<()> {
    let app = App::new(())
        .readers(languages().by(Source::Header))
        .get("/hello", hello)
        .and_then(|app| app.get("/unread", unread))
        .and_then(|app| app.get("/plain", || async { "plain" }))
        .unwrap();
    answered(TestHost::start(app)).unwrap().unwrap()
}

/// The answer to `request`, asked in `language`.
fn asked(request: TestRequest<'_, (), Unheld>, language: &str) -> TestAnswer {
    request
        .header("accept-language", language)
        .answer()
        .unwrap()
}

#[test]
fn a_handler_answers_in_the_language_it_is_handed() {
    let host = host();
    for (language, text, content) in [
        ("nl", "nl Hallo", "nl"),
        ("he", "he שלום", "he"),
        ("fr", "en Hello", "en"),
        // It is offered, and the message is not in it.
        ("pt-BR", "pt-BR Hello", "en"),
    ] {
        let answer = asked(host.get("/hello"), language);
        answer.body(text.as_bytes()).unwrap();
        answer.header("content-language", content).unwrap();
        answer.header("vary", "Accept-Language").unwrap();
    }
    // What takes the language writes by it, whatever it reads of it.
    let unread = asked(host.get("/unread"), "nl");
    unread.header("vary", "Accept-Language").unwrap();
    asked(host.get("/plain"), "nl").no_header("vary").unwrap();
}

#[test]
fn a_refusal_is_told_in_the_language_of_its_reader() {
    let host = host();
    let dutch = asked(host.get("/none"), "nl");
    dutch.member("kind", &"not_found".into()).unwrap();
    dutch.header("content-language", "nl").unwrap();
    dutch.header("vary", "Accept-Language").unwrap();
    let detail = "geen route beantwoordt het pad van het verzoek".into();
    dutch.member("detail", &detail).unwrap();
    // The core has no Hebrew, so its English stands, and says that it does.
    let hebrew = asked(host.get("/none"), "he");
    hebrew.header("content-language", "en").unwrap();
    let detail = "no route answers the request's path".into();
    hebrew.member("detail", &detail).unwrap();
}

#[test]
fn a_handler_that_takes_a_language_needs_the_languages() {
    let app = App::new(()).get("/unread", unread).unwrap();
    let Err(refused) = answered(TestHost::start(app)).unwrap() else {
        panic!("nothing gives the handler its language");
    };
    assert_eq!(
        refused.to_string(),
        "the application lacks what its routes take: GET /unread takes the reader's language, \
         which `App::readers` with `Languages` gives"
    );
}

#[test]
fn a_language_says_which_way_it_is_written() {
    let mut parts = Request::get("/he").body(()).unwrap().into_parts().0;
    let _ = languages().by(Source::Path).reader(&mut parts);
    let asking = parts.extensions.get::<Arc<Asking>>().unwrap();
    assert_eq!(asking.language().direction(), Direction::Rtl);
}

/// Whoever sends a request of the path `/{tag}`.
pub(crate) fn reading(tag: &str) -> Arc<Asking> {
    let request = Request::get(format!("/{tag}")).body(()).unwrap();
    let (mut parts, ()) = request.into_parts();
    let _ = languages().by(Source::Path).reader(&mut parts);
    Arc::clone(parts.extensions.get().unwrap())
}
