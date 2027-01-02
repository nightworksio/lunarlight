//! An application run by the test host over `lunarlight-testkit`'s fakes
//! and a recording of `lunarlight-cassette`'s, as a test of an
//! application's own is written: no runtime, no socket and no service
//! reached.

use std::sync::Arc;
use std::time::Duration;

use lunarlight_cassette::{Cassette, Limits, Replay};
use lunarlight_clock::Clock as _;
use lunarlight_http::{Http as _, Method, Request};
use lunarlight_moth::{App, TestHost};
use lunarlight_testkit::{StoppedClock, answered};

/// What the application's handlers reach: the weather service, as it was
/// recorded, and the time.
struct Context {
    weather: Replay,
    clock: StoppedClock,
}

/// Today's weather, as the service says it, and when it was asked.
async fn today(context: Arc<Context>) -> Result<String, http::StatusCode> {
    let asked = Request::new(Method::Get, "https://weather.example/today".into());
    let said = context.weather.send(asked).await;
    let said = said.map_err(|_| http::StatusCode::BAD_GATEWAY)?;
    let text = String::from_utf8(said.body.unwrap_or_default()).unwrap_or_default();
    Ok(format!("{text} at {}", context.clock.now()))
}

#[test]
fn an_application_answers_over_a_recording_and_a_clock_the_test_moves() {
    let recorded = include_str!("cassettes/forecast.json");
    let weather = Replay::new(Cassette::from_json(recorded, Limits::new()).unwrap());
    let clock = StoppedClock::default();
    clock.advance(Duration::from_secs(60));
    let app = App::new(Context { weather, clock })
        .get("/today", today)
        .unwrap();
    let host = answered(TestHost::start(app)).unwrap().unwrap();
    let request = http::Request::get("/today").header("host", "localhost");
    let answer = answered(host.answer(request.body(Vec::new()).unwrap())).unwrap();
    assert_eq!(answer.status(), 200);
    assert_eq!(answer.body(), b"sunny at 1970-01-01T00:01:00Z");
    assert_eq!(host.app().context().weather.finish(), Ok(()));
    let again = http::Request::get("/today").header("host", "localhost");
    let answer = answered(host.answer(again.body(Vec::new()).unwrap())).unwrap();
    assert_eq!(answer.status(), 502);
}
