use lunarlight_secret::Secret;

use super::*;

fn secret(text: &str) -> Secret<String> {
    Secret::new(text.to_owned())
}

#[test]
fn every_service_is_named_and_found_by_its_name() {
    for service in Service::ALL {
        assert_eq!(Service::named(service.name()), Some(service));
    }
    assert_eq!(Service::nearest("googel"), Some(Service::Google));
    assert_eq!(Service::named("bing"), None);
}

#[test]
fn each_service_bounds_a_request_as_its_documentation_says() {
    let deepl = Service::DeepL.bounds();
    assert_eq!(
        (
            deepl.most_texts(),
            deepl.most_characters(),
            deepl.most_bytes()
        ),
        (None, None, Some(DEEPL_MOST_BYTES))
    );
    let google = Service::Google.bounds();
    assert_eq!(
        (google.most_texts(), google.most_characters()),
        (Some(GOOGLE_MOST_TEXTS), Some(GOOGLE_MOST_CHARACTERS))
    );
    let basic = Service::GoogleBasic.bounds();
    assert_eq!(
        (basic.most_texts(), basic.most_bytes()),
        (Some(GOOGLE_BASIC_MOST_TEXTS), Some(GOOGLE_BASIC_MOST_BYTES))
    );
    let azure = Service::Azure.bounds();
    assert_eq!(
        (azure.most_texts(), azure.most_characters()),
        (Some(AZURE_MOST_TEXTS), Some(AZURE_MOST_CHARACTERS))
    );
    assert_eq!(Service::LibreTranslate.bounds(), Bounds::NONE);
    assert_eq!(Bounds::default(), Bounds::NONE);
}

#[test]
fn what_each_service_takes() {
    let takes = |service: Service| {
        (
            service.takes_context(),
            service.takes_glossary(),
            service.takes_formality(),
        )
    };
    assert_eq!(takes(Service::DeepL), (true, true, true));
    assert_eq!(takes(Service::Google), (false, true, false));
    assert_eq!(takes(Service::GoogleBasic), (false, false, false));
    assert_eq!(takes(Service::Azure), (false, false, false));
    assert_eq!(takes(Service::LibreTranslate), (false, false, false));
}

#[test]
fn a_language_is_named_as_each_service_names_it() {
    let tag = "en-GB".parse::<Tag>().unwrap();
    assert_eq!(Service::DeepL.target_code(&tag), "EN-GB");
    assert_eq!(Service::DeepL.source_code(&tag), "EN");
    assert_eq!(Service::Azure.target_code(&tag), "en");
}

#[test]
fn bounds_hold_what_is_set() {
    let bounds = Bounds::NONE
        .texts(0)
        .characters(10)
        .text_characters(5)
        .bytes(100);
    assert_eq!(bounds.most_texts(), Some(1));
    assert_eq!(bounds.most_characters(), Some(10));
    assert_eq!(bounds.most_text_characters(), Some(5));
    assert_eq!(bounds.most_bytes(), Some(100));
    assert_eq!(Bounds::NONE.texts(7).most_texts(), Some(7));
}

#[test]
fn limits_hold_within_their_own() {
    let limits = Limits::default();
    assert_eq!(limits, Limits::new());
    assert_eq!(
        (
            limits.most_answer(),
            limits.most_depth(),
            limits.most_excerpt()
        ),
        (MOST_ANSWER_BYTES, MOST_DEPTH, MOST_EXCERPT)
    );
    let set = limits.answer(0).depth(0).excerpt(12);
    assert_eq!(
        (set.most_answer(), set.most_depth(), set.most_excerpt()),
        (1, 1, 12)
    );
    assert_eq!(limits.depth(1000).most_depth(), MOST_DEPTH_SET);
    assert_eq!(limits.answer(10).most_answer(), 10);
    assert_eq!(limits.depth(5).most_depth(), 5);
}

#[test]
fn each_api_starts_at_its_service_s_base() {
    let deepl = Api::deepl();
    assert_eq!((deepl.service(), deepl.base()), (Service::DeepL, DEEPL_API));
    assert_eq!(deepl.sent_within(), Service::DeepL.bounds());
    assert_eq!(deepl.read_within(), Limits::new());
    assert_eq!(Api::google_basic().base(), GOOGLE_BASIC_API);
    assert_eq!(Api::azure().base(), AZURE_API);
    let google = Api::google("my-project", "us-central1").unwrap();
    assert_eq!(google.base(), GOOGLE_API);
    assert_eq!(google.project(), Some(("my-project", "us-central1")));
    assert_eq!(Api::deepl().project(), None);
}

#[test]
fn a_google_project_and_location_are_names_a_path_holds() {
    for (project, location) in [
        ("", "global"),
        ("My-Project", "global"),
        ("p", ""),
        ("p", "us.central1"),
        ("p/q", "global"),
        (&"p".repeat(MOST_NAME + 1), "global"),
    ] {
        assert_eq!(
            Api::google(project, location).unwrap_err().reason(),
            Kind::BadProject,
            "{project} {location}"
        );
    }
    assert!(Api::google("example.com:my-project", "global").is_ok());
    assert!(Api::google(&"p".repeat(MOST_NAME), "global").is_ok());
}

#[test]
fn a_libretranslate_server_is_https_or_on_this_machine() {
    let local = Api::libretranslate("http://localhost:5000/").unwrap();
    assert_eq!(local.base(), "http://localhost:5000");
    assert_eq!(
        Api::libretranslate("http://translate.example")
            .unwrap_err()
            .reason(),
        Kind::BadUrl
    );
    let allowed = Api::libretranslate_allowing_http("http://translate.example").unwrap();
    assert_eq!(allowed.base(), "http://translate.example");
    assert_eq!(
        Api::libretranslate_allowing_http("not a url")
            .unwrap_err()
            .reason(),
        Kind::BadUrl
    );
}

#[test]
fn an_api_moves_to_a_base_as_plain_as_it_allows() {
    let local = Api::libretranslate("http://localhost:5000").unwrap();
    assert_eq!(
        local.at("http://127.0.0.1:5001").unwrap().base(),
        "http://127.0.0.1:5001"
    );
    assert_eq!(
        Api::deepl()
            .at("http://deepl.example")
            .unwrap_err()
            .reason(),
        Kind::BadUrl
    );
    assert_eq!(
        Api::deepl()
            .at_allowing_http("http://deepl.example/")
            .unwrap()
            .base(),
        "http://deepl.example"
    );
}

#[test]
fn a_key_of_deepl_s_free_plan_is_sent_to_its_free_api() {
    let free = Api::deepl().key(secret("abc:fx")).unwrap();
    assert_eq!(free.base(), DEEPL_FREE_API);
    let paid = Api::deepl().key(secret("abc")).unwrap();
    assert_eq!(paid.base(), DEEPL_API);
    let moved = Api::deepl()
        .at("https://deepl.example")
        .unwrap()
        .key(secret("abc:fx"))
        .unwrap();
    assert_eq!(moved.base(), "https://deepl.example");
    let azure = Api::azure().key(secret("abc:fx")).unwrap();
    assert_eq!(azure.base(), AZURE_API);
    let token = Api::azure().token(secret("abc:fx")).unwrap();
    assert_eq!(token.base(), AZURE_API);
}

#[test]
fn a_key_or_a_token_goes_where_the_service_reads_one() {
    assert!(matches!(
        Api::deepl().key(secret("k")).unwrap().carried(),
        Some(Carried::Key(_))
    ));
    assert!(matches!(
        Api::azure().token(secret("t")).unwrap().carried(),
        Some(Carried::Token(_))
    ));
    assert!(matches!(
        Api::google("p", "global")
            .unwrap()
            .token(secret("t"))
            .unwrap()
            .carried(),
        Some(Carried::Token(_))
    ));
    assert_eq!(Api::deepl().carried(), None);
    let google = Api::google("p", "global").unwrap();
    assert_eq!(
        google.key(secret("k")).unwrap_err().reason(),
        Kind::Unsupported
    );
    let libre = Api::libretranslate("https://translate.example").unwrap();
    for api in [Api::deepl(), Api::google_basic(), libre] {
        assert_eq!(
            api.token(secret("t")).unwrap_err().reason(),
            Kind::Unsupported
        );
    }
    assert_eq!(
        Api::deepl().key(secret("")).unwrap_err().reason(),
        Kind::BadKey
    );
    assert_eq!(
        Api::azure().token(secret("a\nb")).unwrap_err().reason(),
        Kind::BadKey
    );
}

#[test]
fn a_region_is_azure_s_alone() {
    let azure = Api::azure().region("westeurope").unwrap();
    assert_eq!(azure.at_region(), Some("westeurope"));
    assert_eq!(Api::azure().at_region(), None);
    for region in ["", "West", "west-europe", &"a".repeat(MOST_NAME + 1)] {
        assert_eq!(
            Api::azure().region(region).unwrap_err().reason(),
            Kind::BadRegion
        );
    }
    assert_eq!(
        Api::deepl().region("westeurope").unwrap_err().reason(),
        Kind::Unsupported
    );
}

#[test]
fn bounds_and_limits_are_set_in_place_of_the_service_s() {
    let api = Api::azure()
        .bounds(Bounds::NONE.texts(2))
        .limits(Limits::new().answer(10));
    assert_eq!(api.sent_within(), Bounds::NONE.texts(2));
    assert_eq!(api.read_within().most_answer(), 10);
}

#[test]
fn the_debug_of_an_api_shows_no_key() {
    let api = Api::deepl().key(secret("very-secret-key")).unwrap();
    assert!(!format!("{api:?}").contains("very-secret-key"));
}

#[test]
fn a_name_is_lowercase_letters_digits_and_the_marks_taken() {
    assert!(named("a1", |_| false));
    assert!(named("a-1", |byte| byte == b'-'));
    assert!(!named("a-1", |_| false));
    assert!(!named("A", |byte| byte == b'-'));
    assert!(!named("", |_| true));
}
