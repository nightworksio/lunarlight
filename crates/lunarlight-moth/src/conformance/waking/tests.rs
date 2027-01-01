use http::Request;

use super::*;
use crate::Line;
use crate::testing::answered;

/// The application of [`waking`], and the texts of the lines it writes.
fn woken() -> (App<()>, Arc<Mutex<Vec<String>>>) {
    let lines = Arc::new(Mutex::new(Vec::new()));
    let written = Arc::clone(&lines);
    let app = waking(App::new(())).unwrap().log(move |line: &Line| {
        written.lock().unwrap().push(line.text().to_owned());
    });
    (app, lines)
}

/// What `app` answers a `POST` of `path` with.
fn posted(app: &App<()>, path: &str) -> Response {
    answered(app, Request::post(path).body(Vec::new()).unwrap())
}

#[test]
fn an_answer_wakes_tick_at_the_milliseconds_its_query_names() {
    let (app, _) = woken();
    let mut answer = posted(&app, "/wake?at=1500");
    assert_eq!(answer.status(), 200);
    assert_eq!(answer.body(), b"woken");
    let at = UNIX_EPOCH + Duration::from_millis(1500);
    assert_eq!(Wake::taken(&mut answer), Some(Wake::at("tick", at)));
}

#[test]
fn an_answer_wakes_chime_which_wakes_tick_at_the_instant_it_was_due_at() {
    let (app, lines) = woken();
    let mut answer = posted(&app, "/wake/chime?at=1500");
    assert_eq!(answer.body(), b"woken");
    let at = UNIX_EPOCH + Duration::from_millis(1500);
    assert_eq!(Wake::taken(&mut answer), Some(Wake::at("chime", at)));
    let left = lunarlight_testkit::answered(app.fire("chime", at)).unwrap();
    assert_eq!(left.unwrap(), Some(Wake::at("tick", at)));
    assert!(lines.lock().unwrap().contains(&"chimed".to_owned()));
}

#[test]
fn an_instant_that_is_no_whole_number_of_milliseconds_wakes_nothing() {
    let (app, _) = woken();
    for path in ["/wake", "/wake?at=1.5", "/wake?at=-1"] {
        let mut answer = posted(&app, path);
        assert_eq!(answer.status(), 400, "{path}");
        assert_eq!(Wake::taken(&mut answer), None, "{path}");
    }
}

#[test]
fn the_work_after_an_answer_is_none_until_tick_ran_and_then_once() {
    let (app, lines) = woken();
    assert!(app.afterwards(Then::Runs).is_none());
    let due = UNIX_EPOCH + Duration::from_secs(60);
    lunarlight_testkit::answered(app.fire("tick", due))
        .unwrap()
        .unwrap();
    assert!(lines.lock().unwrap().contains(&"ticked".to_owned()));
    let after = app.afterwards(Then::Runs).unwrap();
    lunarlight_testkit::answered(after).unwrap();
    assert_eq!(lines.lock().unwrap().last().unwrap(), "after the tick");
    assert!(app.afterwards(Then::Runs).is_none());
}

#[test]
fn an_application_that_wakes_already_is_refused_another_wake() {
    let app = waking(App::new(())).unwrap();
    assert!(waking(app).is_err());
    let ticking = App::new(())
        .schedule("tick", Interval::minutes(1).unwrap(), |_, _| async {
            Ok::<(), Infallible>(())
        })
        .unwrap();
    assert!(waking(ticking).is_err());
}
