use lunarlight_http::{Headers, Method};
use lunarlight_testkit::exchange::header;

use super::*;
use crate::MOST_ANSWER_BYTES;

const ENDPOINT: &str = "https://server.example.com/device_authorization";

fn secret(text: &str) -> Secret<String> {
    Secret::new(text.to_owned())
}

fn body(request: &Request) -> String {
    String::from_utf8_lossy(&request.body).into_owned()
}

fn answer(status: u16, body: &str) -> Response {
    Response::new(status, Headers::new(), body)
}

/// RFC 8628's device code.
fn device_code() -> String {
    "GmRhmhcxhwAzkoEqiMEg_DnyEysNkuNhszIySk9eS".to_owned()
}

/// RFC 8628's answer of section 3.2, with `more` members after its own.
fn rfc_answer(more: &str) -> String {
    format!(
        r#"{{"device_code":"{}","user_code":"WDJB-MJHT","verification_uri":"https://example.com/device","verification_uri_complete":"https://example.com/device?user_code=WDJB-MJHT","expires_in":1800,"interval":5{more}}}"#,
        device_code()
    )
}

fn read(body: &str) -> Result<Device, Error> {
    Device::read(answer(200, body))
}

fn reason(body: &str) -> Reason {
    read(body).unwrap_err().reason()
}

#[test]
fn the_device_authorization_request_of_rfc_8628_section_3_1() {
    let request = DeviceAuthorization::new()
        .scope("example_scope")
        .request(ENDPOINT, &Client::public("1406020730"))
        .unwrap();
    assert_eq!(request.method, Method::Post);
    assert_eq!(request.url.expose().as_str(), ENDPOINT);
    assert_eq!(body(&request), "client_id=1406020730&scope=example_scope");
    assert_eq!(
        header(&request, "Content-Type").as_deref(),
        Some("application/x-www-form-urlencoded")
    );
    assert_eq!(
        header(&request, "Accept").as_deref(),
        Some("application/json")
    );
    assert_eq!(header(&request, "Authorization"), None);
    assert_eq!(request.most, Some(MOST_ANSWER_BYTES));
    assert!(request.sealed);
    let unscoped = DeviceAuthorization::default()
        .request(ENDPOINT, &Client::public("app"))
        .unwrap();
    assert_eq!(body(&unscoped), "client_id=app");
}

#[test]
fn a_confidential_client_proves_itself_as_it_does_at_the_token_endpoint() {
    let basic = DeviceAuthorization::new()
        .scope("a b")
        .request(ENDPOINT, &Client::basic("s6BhdRkqt3", secret("gX1fBat3bV")))
        .unwrap();
    assert_eq!(body(&basic), "scope=a+b");
    assert_eq!(
        header(&basic, "Authorization").as_deref(),
        Some("Basic czZCaGRSa3F0MzpnWDFmQmF0M2JW")
    );
    assert!(!format!("{basic:?}").contains("gX1fBat3bV"));
    let post = DeviceAuthorization::new()
        .with("audience", "https://api.example.com")
        .request(ENDPOINT, &Client::post("app", secret("s")))
        .unwrap();
    assert_eq!(
        body(&post),
        "client_id=app&client_secret=s&audience=https%3A%2F%2Fapi.example.com"
    );
}

#[test]
fn a_device_authorization_takes_a_grant_s_settings() {
    let request = DeviceAuthorization::new()
        .scope("x y")
        .order(&["scope"])
        .encoding(Encoding::Unreserved)
        .within(4096)
        .identified("device/1.0")
        .request(ENDPOINT, &Client::public("app"))
        .unwrap();
    assert_eq!(body(&request), "scope=x%20y&client_id=app");
    assert_eq!(request.most, Some(4096));
    assert_eq!(
        header(&request, "User-Agent").as_deref(),
        Some("device/1.0")
    );
    let plain = "http://oauth.internal/device";
    assert_eq!(
        DeviceAuthorization::new()
            .request(plain, &Client::public("app"))
            .unwrap_err()
            .reason(),
        Reason::Url
    );
    assert!(
        DeviceAuthorization::new()
            .allowing_http()
            .request(plain, &Client::public("app"))
            .is_ok()
    );
}

#[test]
fn a_device_authorization_that_cannot_be_sent_is_refused() {
    let client = Client::public("app");
    for refused in [
        DeviceAuthorization::new().scope(""),
        DeviceAuthorization::new().scope("a").scope("b"),
        DeviceAuthorization::new().with("client_id", "other"),
        DeviceAuthorization::new().with("", "x"),
        DeviceAuthorization::new().order(&["scope", "scope"]),
        DeviceAuthorization::new().identified(""),
        DeviceAuthorization::new().identified("a\r\nb"),
    ] {
        assert_eq!(
            refused.request(ENDPOINT, &client).unwrap_err().reason(),
            Reason::Setting,
            "{refused:?}"
        );
    }
    // A value refused stays refused when another replaces it.
    let again = DeviceAuthorization::new().identified("").identified("ok");
    assert_eq!(
        again.request(ENDPOINT, &client).unwrap_err().reason(),
        Reason::Setting
    );
    assert_eq!(
        DeviceAuthorization::new()
            .request(ENDPOINT, &Client::post("app", secret("")))
            .unwrap_err()
            .reason(),
        Reason::Setting
    );
}

#[test]
fn a_device_authorization_is_previewed_with_the_client_s_secret_left_empty() {
    let preview = DeviceAuthorization::new()
        .scope("s")
        .preview(ENDPOINT, &Client::post("app", secret("hunter2")))
        .unwrap();
    assert_eq!(preview.method(), Method::Post);
    assert_eq!(preview.url(), ENDPOINT);
    assert_eq!(preview.body(), "client_id=app&client_secret=&scope=s");
    let empty = DeviceAuthorization::new()
        .preview(ENDPOINT, &Client::post("app", secret("")))
        .unwrap();
    assert_eq!(empty.body(), "client_id=app&client_secret=");
    assert_eq!(
        DeviceAuthorization::new()
            .preview("http://elsewhere/device", &Client::public("app"))
            .unwrap_err()
            .reason(),
        Reason::Url
    );
}

#[test]
fn the_device_authorization_answer_of_rfc_8628_section_3_2() {
    let device = read(&rfc_answer("")).unwrap();
    assert_eq!(device.device_code().expose(), &device_code());
    assert_eq!(device.user_code().expose(), "WDJB-MJHT");
    assert_eq!(device.verification_uri(), "https://example.com/device");
    assert_eq!(
        device
            .verification_uri_complete()
            .map(|uri| uri.expose().as_str()),
        Some("https://example.com/device?user_code=WDJB-MJHT")
    );
    assert_eq!(device.expires_in(), Duration::from_mins(30));
    assert_eq!(device.interval(), Duration::from_secs(5));
    let shown = format!("{device:?}");
    assert!(!shown.contains(&device_code()), "{shown}");
    assert!(!shown.contains("WDJB-MJHT"), "{shown}");
    assert!(shown.contains("https://example.com/device"), "{shown}");
}

#[test]
fn an_unsaid_interval_is_five_seconds_and_a_said_one_a_second_at_least() {
    let unsaid = r#"{"device_code":"d","user_code":"u","verification_uri":"https://example.com/device","expires_in":"600"}"#;
    let device = read(unsaid).unwrap();
    assert_eq!(device.interval(), Device::INTERVAL);
    assert_eq!(Device::INTERVAL, Duration::from_secs(5));
    assert_eq!(device.expires_in(), Duration::from_mins(10));
    assert_eq!(device.verification_uri_complete(), None);
    let said = r#"{"device_code":"d","user_code":"u","verification_uri":"https://example.com/device","expires_in":-1,"interval":"0","verification_uri_complete":null}"#;
    let device = read(said).unwrap();
    assert_eq!(device.interval(), Polling::SHORTEST);
    assert_eq!(Polling::SHORTEST, Duration::from_secs(1));
    assert_eq!(device.expires_in(), Duration::ZERO);
    assert_eq!(device.polling().interval(), Polling::SHORTEST);
    let said = r#"{"device_code":"d","user_code":"u","verification_uri":"https://example.com/device","expires_in":60,"interval":2}"#;
    assert_eq!(read(said).unwrap().interval(), Duration::from_secs(2));
}

#[test]
fn a_polling_waits_a_second_at_least() {
    for under in [Duration::ZERO, Duration::from_millis(999)] {
        assert_eq!(Polling::every(under).interval(), Polling::SHORTEST);
    }
    let second = Duration::from_millis(1001);
    assert_eq!(Polling::every(second).interval(), second);
    let mut none = Polling::every(Duration::ZERO);
    assert_eq!(none.read(refused("authorization_pending")), Ok(None));
    assert_eq!(none.interval(), Polling::SHORTEST);
}

#[test]
fn a_verification_url_is_read_where_there_is_no_verification_uri() {
    let url = r#"{"device_code":"d","user_code":"u","verification_url":"https://example.com/url","expires_in":1}"#;
    assert_eq!(
        read(url).unwrap().verification_uri(),
        "https://example.com/url"
    );
    let both = r#"{"device_code":"d","user_code":"u","verification_uri":"https://example.com/uri","verification_url":"https://example.com/url","expires_in":1}"#;
    assert_eq!(
        read(both).unwrap().verification_uri(),
        "https://example.com/uri"
    );
    // The second is not read where the first is there, whatever it holds.
    let other = r#"{"device_code":"d","user_code":"u","verification_uri":"https://example.com/uri","verification_url":1,"expires_in":1}"#;
    assert!(read(other).is_ok());
    let null = r#"{"device_code":"d","user_code":"u","verification_uri":null,"verification_url":"https://example.com/url","expires_in":1}"#;
    assert_eq!(
        read(null).unwrap().verification_uri(),
        "https://example.com/url"
    );
}

#[test]
fn an_answer_without_a_device_code_gives_none() {
    for body in [
        r#"{"user_code":"u","verification_uri":"https://example.com/device","expires_in":1}"#,
        r#"{"device_code":"","user_code":"u","verification_uri":"https://example.com/device","expires_in":1}"#,
        r#"{"device_code":null,"user_code":"u","verification_uri":"https://example.com/device","expires_in":1}"#,
    ] {
        assert_eq!(reason(body), Reason::Tokenless, "{body}");
    }
    let error = read(r#"{"error":"invalid_client","error_description":"x"}"#).unwrap_err();
    assert_eq!(
        (error.reason(), error.status(), error.code()),
        (Reason::Refused, Some(200), Some("invalid_client"))
    );
    assert_eq!(reason(r#"{"error":7}"#), Reason::Malformed);
}

#[test]
fn an_answer_that_lacks_what_rfc_8628_requires_is_malformed() {
    for body in [
        r#"{"device_code":"d","verification_uri":"https://example.com/device","expires_in":1}"#,
        r#"{"device_code":"d","user_code":"","verification_uri":"https://example.com/device","expires_in":1}"#,
        r#"{"device_code":"d","user_code":"u","expires_in":1}"#,
        r#"{"device_code":"d","user_code":"u","verification_uri":"https://example.com/device"}"#,
        r#"{"device_code":"d","user_code":"u","verification_uri":"https://example.com/device","expires_in":1.5}"#,
        r#"{"device_code":"d","user_code":"u","verification_uri":"https://example.com/device","expires_in":1,"interval":true}"#,
        r#"{"device_code":"d","user_code":"u","verification_uri":"https://example.com/device","expires_in":1,"verification_uri_complete":2}"#,
        r#"{"device_code":1,"user_code":"u","verification_uri":"https://example.com/device","expires_in":1}"#,
        r#"{"device_code":"d","user_code":["u"],"verification_uri":"https://example.com/device","expires_in":1}"#,
        r#"{"device_code":"d","device_code":"e","user_code":"u","verification_uri":"https://example.com/device","expires_in":1}"#,
        "[]",
        "",
    ] {
        assert_eq!(reason(body), Reason::Malformed, "{body}");
    }
}

#[test]
fn a_verification_uri_is_one_a_user_may_sign_in_at() {
    let at = |uri: &str, complete: &str| {
        format!(
            r#"{{"device_code":"d","user_code":"u","verification_uri":"{uri}","verification_uri_complete":"{complete}","expires_in":1}}"#
        )
    };
    let fine = "https://example.com/device";
    for (uri, complete) in [
        ("http://example.com/device", fine),
        (fine, "http://example.com/device?user_code=u"),
        ("https://example.com/device#code", fine),
        ("https://user:pass@example.com/device", fine),
        ("example.com/device", fine),
    ] {
        assert_eq!(reason(&at(uri, complete)), Reason::Url, "{uri} {complete}");
    }
    assert!(read(&at("http://localhost:8080/device", fine)).is_ok());
    let elsewhere = at(
        "http://oauth.internal/device",
        "http://oauth.internal/device?c=u",
    );
    let device = Device::read_allowing_http(answer(200, &elsewhere)).unwrap();
    assert_eq!(device.verification_uri(), "http://oauth.internal/device");
    let login = at("http://user:pass@oauth.internal/device", fine);
    assert_eq!(
        Device::read_allowing_http(answer(200, &login))
            .unwrap_err()
            .reason(),
        Reason::Url
    );
}

#[test]
fn a_device_authorization_refused_is_read_as_a_token_endpoint_s_refusal() {
    let error = Device::read(answer(400, r#"{"error":"invalid_scope"}"#)).unwrap_err();
    assert_eq!(
        (error.reason(), error.status(), error.code()),
        (Reason::Refused, Some(400), Some("invalid_scope"))
    );
    let mut busy = answer(503, "");
    busy.headers.add("Retry-After", "30".into());
    let error = Device::read(busy).unwrap_err();
    assert_eq!(
        (error.reason(), error.retry_after()),
        (Reason::Busy, Some(Duration::from_secs(30)))
    );
    let dropped = Response {
        body: None,
        ..answer(200, "")
    };
    assert_eq!(
        Device::read(dropped).unwrap_err().reason(),
        Reason::TooLarge
    );
}

#[test]
fn a_device_presents_its_code_as_its_grant() {
    let device = read(&rfc_answer("")).unwrap();
    let request = device
        .grant()
        .request(
            "https://server.example.com/token",
            &Client::public("1406020730"),
        )
        .unwrap();
    assert_eq!(
        body(&request),
        format!(
            "grant_type=urn%3Aietf%3Aparams%3Aoauth%3Agrant-type%3Adevice_code&device_code={}&client_id=1406020730",
            device_code()
        )
    );
}

/// How long `polling` waits after `response`, which gives no token.
fn waits(polling: &mut Polling, response: Response) -> Duration {
    assert_eq!(polling.read(response), Ok(None));
    polling.interval()
}

fn refused(code: &str) -> Response {
    answer(400, &format!(r#"{{"error":"{code}"}}"#))
}

#[test]
fn a_pending_answer_is_a_wait_and_a_slow_down_lengthens_every_wait_after_it() {
    let mut polling = read(&rfc_answer("")).unwrap().polling();
    assert_eq!(polling.interval(), Duration::from_secs(5));
    let wait = Duration::from_secs;
    assert_eq!(
        waits(&mut polling, refused("authorization_pending")),
        wait(5)
    );
    assert_eq!(waits(&mut polling, refused("slow_down")), wait(10));
    assert_eq!(
        waits(&mut polling, refused("authorization_pending")),
        wait(10)
    );
    assert_eq!(waits(&mut polling, refused("slow_down")), wait(15));
    assert_eq!(polling.interval(), Duration::from_secs(15));
    assert_eq!(Polling::SLOWER, Duration::from_secs(5));
    // Some services answer a pending device with a success that names it.
    let mut pending = Polling::every(Duration::from_secs(5));
    assert_eq!(
        waits(
            &mut pending,
            answer(200, r#"{"error":"authorization_pending"}"#)
        ),
        wait(5)
    );
}

#[test]
fn a_slow_down_that_states_a_longer_interval_waits_that_long() {
    let mut polling = Polling::every(Duration::from_secs(5));
    let stated = |interval: &str| {
        answer(
            200,
            &format!(r#"{{"error":"slow_down","interval":{interval}}}"#),
        )
    };
    let wait = Duration::from_secs;
    assert_eq!(waits(&mut polling, stated("12")), wait(12));
    // A shorter one than five seconds more is not taken.
    assert_eq!(waits(&mut polling, stated("13")), wait(17));
    assert_eq!(waits(&mut polling, stated("\"30\"")), wait(30));
    // One that is not a whole number is passed over.
    assert_eq!(waits(&mut polling, stated("\"x\"")), wait(35));
    assert_eq!(waits(&mut polling, stated("null")), wait(40));
    let mut stated_in_a_refusal = Polling::every(Duration::from_secs(5));
    assert_eq!(
        waits(
            &mut stated_in_a_refusal,
            answer(400, r#"{"error":"slow_down","interval":60}"#)
        ),
        wait(60)
    );
    let mut dropped = Polling::every(Duration::from_secs(5));
    let gone = Response {
        body: None,
        ..refused("slow_down")
    };
    // A refusal whose body was dropped names no code, and ends the polling.
    assert_eq!(dropped.read(gone).unwrap_err().reason(), Reason::Refused);
}

#[test]
fn every_other_answer_ends_the_polling_as_the_service_said_it() {
    for code in [
        "access_denied",
        "expired_token",
        "invalid_grant",
        "invalid_client",
    ] {
        let mut polling = Polling::every(Duration::from_secs(5));
        let error = polling.read(refused(code)).unwrap_err();
        assert_eq!(
            (error.reason(), error.code()),
            (Reason::Refused, Some(code))
        );
        assert_eq!(polling.interval(), Duration::from_secs(5));
    }
    let mut polling = Polling::every(Duration::from_secs(5));
    let mut busy = answer(429, "");
    busy.headers.add("Retry-After", "9".into());
    let error = polling.read(busy).unwrap_err();
    assert_eq!(
        (error.reason(), error.retry_after()),
        (Reason::RateLimited, Some(Duration::from_secs(9)))
    );
    assert_eq!(
        polling.read(answer(200, "{}")).unwrap_err().reason(),
        Reason::Tokenless
    );
}

#[test]
fn an_approved_device_is_granted_its_token() {
    let mut polling = Polling::every(Duration::from_secs(5));
    let granted = polling
        .read(answer(
            200,
            r#"{"access_token":"granted","token_type":"Bearer","expires_in":3600}"#,
        ))
        .unwrap();
    let Some(token) = granted else {
        panic!("no token");
    };
    assert_eq!(token.access_token().expose(), "granted");
    assert_eq!(token.expires_in(), Some(Duration::from_hours(1)));
    assert!(!format!("{token:?}").contains("granted"));
}

#[test]
fn a_timed_out_request_doubles_every_wait_after_it() {
    let mut polling = Polling::every(Duration::from_secs(5));
    assert_eq!(polling.timed_out(), Duration::from_secs(10));
    assert_eq!(polling.timed_out(), Duration::from_secs(20));
    assert_eq!(polling.interval(), Duration::from_secs(20));
    let mut none = Polling::every(Duration::ZERO);
    assert_eq!(none.timed_out(), Duration::from_secs(2));
    assert_eq!(none.timed_out(), Duration::from_secs(4));
    let mut most = Polling::every(Duration::MAX);
    assert_eq!(most.timed_out(), Duration::MAX);
    assert_eq!(most.read(refused("slow_down")), Ok(None));
    assert_eq!(most.interval(), Duration::MAX);
}
