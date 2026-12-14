//! The bridge's `cassette` module, through the C ABI: a cassette read,
//! written, scrubbed and replayed, and a recorder that sends through the
//! test's own client.

use lunarlight_c::cassette::{
    LunarlightCassette, LunarlightRecorder, LunarlightReplay, LunarlightSendTask,
    lunarlight_cassette_exchanges, lunarlight_cassette_free, lunarlight_cassette_read,
    lunarlight_cassette_scrubbed, lunarlight_cassette_written, lunarlight_recorder_cassette,
    lunarlight_recorder_free, lunarlight_recorder_new, lunarlight_recorder_send,
    lunarlight_replay_finish, lunarlight_replay_free, lunarlight_replay_new,
    lunarlight_replay_send, lunarlight_send_task_answer, lunarlight_send_task_free,
    lunarlight_send_task_question,
};

use super::redact::Told;
use super::secret::{Secret, handles, lent};
use super::{Asking, Failure, Owned, Step, called, checked, stepped, text};

/// Recorded HTTP exchanges.
pub struct Cassette(pub Owned<LunarlightCassette>);

impl Cassette {
    pub fn read(written: &str, limits: &str) -> Result<Self, Failure> {
        called(|out, failure| {
            // SAFETY: the text and the limits are lent for the call.
            unsafe {
                lunarlight_cassette_read(
                    written.as_ptr(),
                    written.len(),
                    limits.as_ptr(),
                    limits.len(),
                    out,
                    failure,
                )
            }
        })
        .map(|made| Self(Owned::new(made, lunarlight_cassette_free)))
    }

    pub fn exchanges(&self) -> String {
        let held = called(|out, failure| {
            lunarlight_cassette_exchanges(self.0.lent(), out, failure)
        });
        text(held.unwrap())
    }

    pub fn written(&self) -> Result<String, Failure> {
        called(|out, failure| lunarlight_cassette_written(self.0.lent(), out, failure)).map(text)
    }

    pub fn scrubbed(&self, scrub: &str, secrets: &[&Secret]) -> Result<Self, Failure> {
        let handles = handles(secrets);
        called(|out, failure| {
            // SAFETY: the scrub and the handles are lent for the call.
            unsafe {
                lunarlight_cassette_scrubbed(
                    self.0.lent(),
                    scrub.as_ptr(),
                    scrub.len(),
                    lent(&handles),
                    out,
                    failure,
                )
            }
        })
        .map(|made| Self(Owned::new(made, lunarlight_cassette_free)))
    }
}

/// A cassette played back.
pub struct Replay(pub Owned<LunarlightReplay>);

impl Replay {
    pub fn new(cassette: &Cassette, rules: &str) -> Result<Self, Failure> {
        called(|out, failure| {
            // SAFETY: the rules are lent for the call.
            unsafe {
                lunarlight_replay_new(cassette.0.lent(), rules.as_ptr(), rules.len(), out, failure)
            }
        })
        .map(|made| Self(Owned::new(made, lunarlight_replay_free)))
    }

    pub fn send(&self, request: &str, secrets: &[&Secret]) -> Result<String, Failure> {
        let handles = handles(secrets);
        called(|out, failure| {
            // SAFETY: the request and the handles are lent for the call.
            unsafe {
                lunarlight_replay_send(
                    self.0.lent(),
                    request.as_ptr(),
                    request.len(),
                    lent(&handles),
                    out,
                    failure,
                )
            }
        })
        .map(text)
    }

    pub fn finish(&self) -> Result<(), Failure> {
        checked(|failure| lunarlight_replay_finish(self.0.lent(), failure))
    }
}

/// A recorder, which asks the test to send each request.
pub struct Recorder(pub Owned<LunarlightRecorder>);

/// What a request the recorder sent comes to, as JSON.
pub struct Sent(pub String);

impl Recorder {
    pub fn new(recording: &str, secrets: &[&Secret], told: &Told) -> Result<Self, Failure> {
        let handles = handles(secrets);
        called(|out, failure| {
            // SAFETY: the recording and the handles are lent for the call.
            unsafe {
                lunarlight_recorder_new(
                    recording.as_ptr(),
                    recording.len(),
                    lent(&handles),
                    told.0.lent(),
                    out,
                    failure,
                )
            }
        })
        .map(|made| Self(Owned::new(made, lunarlight_recorder_free)))
    }

    pub fn send(&self, request: &str, secrets: &[&Secret]) -> Step<Sent> {
        let handles = handles(secrets);
        stepped(
            |out, task, failure| {
                // SAFETY: the request and the handles are lent for the call.
                unsafe {
                    lunarlight_recorder_send(
                        self.0.lent(),
                        request.as_ptr(),
                        request.len(),
                        lent(&handles),
                        out,
                        task,
                        failure,
                    )
                }
            },
            |task, out, failure| lunarlight_send_task_question(task, out, failure),
            |answer| Sent(text(answer)),
        )
    }

    pub fn cassette(&self) -> Result<Cassette, Failure> {
        called(|out, failure| lunarlight_recorder_cassette(self.0.lent(), out, failure))
            .map(|made| Cassette(Owned::new(made, lunarlight_cassette_free)))
    }
}

impl Asking for Sent {
    type Handle = LunarlightSendTask;

    fn answer(task: Box<LunarlightSendTask>, answer: &str) -> Step<Self> {
        stepped(
            |out, next, failure| {
                // SAFETY: the answer is lent for the call, which takes the
                // task.
                unsafe {
                    lunarlight_send_task_answer(
                        Some(task),
                        answer.as_ptr(),
                        answer.len(),
                        out,
                        next,
                        failure,
                    )
                }
            },
            |task, out, failure| lunarlight_send_task_question(task, out, failure),
            |answer| Self(text(answer)),
        )
    }

    fn free(task: Box<LunarlightSendTask>) {
        lunarlight_send_task_free(Some(task));
    }
}
