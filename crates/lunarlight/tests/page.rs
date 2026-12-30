//! What two guides show, run: a field that asks as a person types
//! (`.docs/guides/ask-as-a-person-types.md`), and a text that outlives the
//! session it was written in (`.docs/guides/keep-unsaved-text.md`).
//!
//! They are of this crate, since each joins two components of one layer,
//! which name each other nowhere.

// The helpers are test code, which clippy does not tell from other code
// outside a test's own body, so the crate says it is one.
#![cfg(test)]

use std::cell::RefCell;
use std::pin::pin;
use std::task::Poll;
use std::time::Duration;

use lunarlight::client::{Ask, CSRF_HEADER, Client, ClientError, Kind, Newest};
use lunarlight::http::{Base, Credential, Headers, Http, Method, Plain, Response};
use lunarlight::parts::{Asking, Does, Leave, Leaving, State, Way};
use lunarlight::secret::Secret;
use lunarlight_testkit::{Counted, ScriptedHttp, StoppedTimer, answered, poll_with};

const NOTE: &str = "https://notes.example/api/notes/7";

/// The client of a page whose session has the token `token`.
fn signed_in<H>(http: H, token: &str) -> Client<H> {
    let base = Base::new("https://notes.example", Plain::Refused).unwrap();
    let token = Credential::new(Secret::new(token.to_owned())).unwrap();
    Client::new(http, base).csrf(token)
}

/// A field that searches the notes as a person types.
struct Search {
    asking: RefCell<Asking<Vec<String>>>,
    newest: Newest,
}

impl Search {
    /// Carries out what the field `does`, and has `say` read a state aloud.
    async fn carry_out<H: Http>(
        &self,
        client: &Client<H>,
        does: Does,
        say: impl Fn(State),
    ) -> Result<(), ClientError> {
        if does.drops.is_some() {
            self.newest.forget();
        }
        if let Some(state) = does.says {
            say(state);
        }
        let Some((number, text)) = does.asks else {
            return Ok(());
        };
        let ask = Ask::get("/api/notes").query("q", &text);
        let asked = self.newest.ask(client.ask(ask.reads::<Vec<String>>()));
        // Nothing comes back of a question that was given up.
        let Some(found) = asked.await else {
            return Ok(());
        };
        let (does, came) = match found {
            Ok(notes) => (self.asking.borrow_mut().answered(number, notes), Ok(())),
            Err(why) => (self.asking.borrow_mut().failed(number), Err(why)),
        };
        if let Some(state) = does.says {
            say(state);
        }
        came
    }
}

#[test]
fn a_question_is_given_up_as_the_person_types_on() {
    let url = |text: &str| format!("https://notes.example/api/notes?q={text}");
    let json = Headers::received([("Content-Type", "application/json")]);
    let found = Response::new(200, json, r#"["a note"]"#);
    let http = ScriptedHttp::default()
        .silent(Method::Get, url("no"))
        .answering(Method::Get, url("note"), found)
        .unreached(Method::Get, url("notes"));
    let client = signed_in(&http, "a token");
    let search = Search {
        asking: RefCell::new(Asking::new(300)),
        newest: Newest::new(),
    };
    let said = RefCell::new(Vec::new());
    let say = |state| said.borrow_mut().push(state);

    let does = search.asking.borrow_mut().typed("no", 0);
    assert_eq!(does, Does::default());
    let does = search.asking.borrow_mut().tick(300);
    let mut first = pin!(search.carry_out(&client, does, say));
    let (woken, waker) = Counted::waker();
    assert!(poll_with(first.as_mut(), &waker).is_pending());

    // The person types on: the request is given up now, and not once the
    // next is sent.
    let does = search.asking.borrow_mut().typed("note", 400);
    let typed = answered(search.carry_out(&client, does, say)).unwrap();
    assert_eq!((typed, woken.woken()), (Ok(()), 1));
    assert_eq!(poll_with(first.as_mut(), &waker), Poll::Ready(Ok(())));
    assert_eq!(*said.borrow(), [State::Checking]);

    let does = search.asking.borrow_mut().tick(700);
    let last = answered(search.carry_out(&client, does, say)).unwrap();
    assert_eq!(last, Ok(()));
    assert_eq!(*said.borrow(), [State::Checking, State::Checked]);
    let notes = vec!["a note".to_owned()];
    assert_eq!(search.asking.borrow().good(), Some(("note", &notes)));

    // One that fails leaves the last good answer, and says why it failed.
    let does = search.asking.borrow_mut().typed("notes", 800);
    assert_eq!(does, Does::default());
    let does = search.asking.borrow_mut().tick(1_100);
    let failed = answered(search.carry_out(&client, does, say)).unwrap();
    assert_eq!(failed.map_err(|why| why.reason()), Err(Kind::Offline));
    assert_eq!(said.borrow().last(), Some(&State::Failed));
    assert_eq!(search.asking.borrow().good(), Some(("note", &notes)));
    http.finish().unwrap();
}

/// A note on the page, and the guard over leaving it.
#[derive(Default)]
struct Note {
    text: RefCell<String>,
    leaving: RefCell<Leaving>,
}

impl Note {
    /// The field holds `text`.
    fn typed(&self, text: &str) {
        self.text.replace(text.to_owned());
        self.leaving.borrow_mut().changed("note");
    }

    /// Saves the text as it is at this moment.
    async fn save<H: Http>(&self, client: &Client<H>) -> Result<(), ClientError> {
        let sent = self.text.borrow().clone();
        client.ask(Ask::put("/api/notes/7").json(&sent)?).await?;
        // A person may have typed on meanwhile, and that is not saved.
        if *self.text.borrow() == sent {
            self.leaving.borrow_mut().saved("note");
        }
        Ok(())
    }
}

#[test]
fn a_text_outlives_the_session_it_was_written_in() {
    let problem = Headers::received([("Content-Type", "application/problem+json")]);
    let ended = Response::new(401, problem, r#"{"kind": "session_idle"}"#);
    let http = ScriptedHttp::default()
        .answering(Method::Put, NOTE, ended)
        .answering(Method::Put, NOTE, Response::new(204, Headers::new(), ""));
    let client = signed_in(&http, "the first token");
    let note = Note::default();
    note.typed("a thought");

    let why = answered(note.save(&client)).unwrap().unwrap_err();
    assert_eq!((why.reason(), why.may_be_done()), (Kind::Ended, false));
    // The text is where it was, and is guarded still.
    assert_eq!(*note.text.borrow(), "a thought");
    assert_eq!(note.leaving.borrow_mut().leave(Way::Close), Leave::Browser);

    // The person signs in on the page, which is given the new token.
    let token = Credential::new(Secret::new("the second token".to_owned())).unwrap();
    let client = client.csrf(token);
    assert_eq!(answered(note.save(&client)).unwrap(), Ok(()));
    assert_eq!(note.leaving.borrow_mut().leave(Way::Close), Leave::Go);
    let tokens: Vec<String> = http
        .sent()
        .iter()
        .filter_map(|request| {
            Some(
                request
                    .headers
                    .get(CSRF_HEADER)?
                    .expose()
                    .as_str()
                    .to_owned(),
            )
        })
        .collect();
    assert_eq!(tokens, ["the first token", "the second token"]);
    http.finish().unwrap();
}

#[test]
fn what_is_typed_while_a_save_is_out_is_not_saved_by_it() {
    let timer = StoppedTimer::default();
    let saved = Response::new(204, Headers::new(), "");
    let http =
        ScriptedHttp::default().late(Method::Put, NOTE, saved, Duration::from_secs(1), &timer);
    let client = signed_in(&http, "a token");
    let note = Note::default();
    note.typed("a");
    let mut save = pin!(note.save(&client));
    let (_, waker) = Counted::waker();
    assert!(poll_with(save.as_mut(), &waker).is_pending());
    note.typed("a thought");
    assert_eq!(timer.ran(save).unwrap(), Ok(()));
    assert!(note.leaving.borrow().is_unsaved());
    http.finish().unwrap();
}
