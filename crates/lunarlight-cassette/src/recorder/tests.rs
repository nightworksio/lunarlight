use lunarlight_http::{Credential, Method};
use lunarlight_testkit::{ScriptedHttp, StoppedClock, answered};

use super::*;

const NOTES: &str = "https://api.example/notes";

#[test]
fn a_secret_carried_by_many_requests_is_kept_once() {
    let http = ScriptedHttp::default()
        .answering(Method::Get, NOTES, Response::new(200, Headers::new(), ""))
        .answering(Method::Get, NOTES, Response::new(200, Headers::new(), ""));
    let recorder = Recorder::new(&http, StoppedClock::default());
    let token = Credential::new(Secret::named("API_TOKEN", "hunter2-hunter2")).unwrap();
    for _ in 0..2 {
        let asking = Request::new(Method::Get, NOTES.into()).bearer(&token);
        answered(recorder.send(asking)).unwrap().unwrap();
    }
    assert_eq!(recorder.taken().secrets.len(), 1);
    let file = recorder.cassette().unwrap().to_json().unwrap();
    assert!(!file.contains("hunter2"), "{file}");
    http.finish().unwrap();
}
