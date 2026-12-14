//! Cassettes of recorded HTTP exchanges, over the bridge's `cassette`
//! module, whose doc writes every request and answer.
//!
//! A cassette is read once, `lunarlight_cassette_read`, and asked what it
//! holds, written again or scrubbed. A replay of it answers each request a
//! test sends. A recorder sends each request through the host's own
//! client: `lunarlight_recorder_send` answers `ASKS` with a task whose
//! question asks the host to send the request it lent, and
//! `lunarlight_send_task_answer` takes the task on with what came of it. A
//! request's secrets, and a scrub's, are `LunarlightSecret`s lent in a
//! list and named by their places in it, so no credential crosses as text.

use std::mem::MaybeUninit;

use lunarlight_bridge::cassette::{Cassette, Recorder, Replay};
use lunarlight_bridge::{Failure, Task};

use crate::abi::{
    LunarlightBuffer, LunarlightFailure, LunarlightStatus, LunarlightStr, answered, called, handed,
    held, secrets, text,
};
use crate::redact::learned::LunarlightTold;
use crate::secret::LunarlightSecrets;
use crate::task::{self, Asking};

/// Recorded HTTP exchanges.
pub struct LunarlightCassette(Cassette);

/// A cassette played back, which answers each request with what was
/// recorded for the request it matches.
pub struct LunarlightReplay(Replay);

/// A recorder, which sends each request through the host's own client and
/// records it with what came of it.
pub struct LunarlightRecorder(Recorder);

/// A request being recorded, which waits for the host's client to send it.
pub struct LunarlightSendTask(Task<String>);

/// The cassette the text of a file at `text` holds, read within the limits
/// the JSON at `limits` writes.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_cassette_read(
    text: *const u8,
    text_len: usize,
    limits: *const u8,
    limits_len: usize,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightCassette>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        // SAFETY: the caller lends `text_len` bytes at `text`.
        let text = unsafe { self::text(text, text_len) }?;
        // SAFETY: the caller lends `limits_len` bytes at `limits`.
        let limits = unsafe { self::text(limits, limits_len) }?;
        handed(out, LunarlightCassette(Cassette::read(text, limits)?))
    })
}

/// What the cassette holds, as JSON.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_cassette_exchanges(
    cassette: Option<&LunarlightCassette>,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        answered(out, held(cassette, "the cassette")?.0.exchanges())
    })
}

/// The text of the cassette's file, as every implementation writes it.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_cassette_written(
    cassette: Option<&LunarlightCassette>,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        answered(out, held(cassette, "the cassette")?.0.written()?)
    })
}

/// The cassette, scrubbed by the scrub the JSON at `scrub` writes, each
/// secret it names the one at its place among the handles of `secrets`,
/// which are lent for the call. The cassette is lent and not given: it is
/// still the host's after.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_cassette_scrubbed(
    cassette: Option<&LunarlightCassette>,
    scrub: *const u8,
    scrub_len: usize,
    secrets: LunarlightSecrets,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightCassette>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let cassette = held(cassette, "the cassette")?;
        // SAFETY: the caller lends `scrub_len` bytes at `scrub`.
        let scrub = unsafe { text(scrub, scrub_len) }?;
        // SAFETY: the caller lends the handles of `secrets`.
        let secrets = unsafe { self::secrets(secrets) }?;
        let scrubbed = cassette.0.scrubbed(scrub, &secrets)?;
        handed(out, LunarlightCassette(scrubbed))
    })
}

/// Frees `cassette`. A null `cassette` is nothing to free.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_cassette_free(cassette: Option<Box<LunarlightCassette>>) {
    drop(cassette);
}

/// A replay of `cassette` by the rules the JSON at `rules` writes. The
/// cassette is lent and not given: it is still the host's after.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_replay_new(
    cassette: Option<&LunarlightCassette>,
    rules: *const u8,
    rules_len: usize,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightReplay>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let cassette = held(cassette, "the cassette")?;
        // SAFETY: the caller lends `rules_len` bytes at `rules`.
        let rules = unsafe { text(rules, rules_len) }?;
        handed(out, LunarlightReplay(Replay::new(&cassette.0, rules)?))
    })
}

/// The answer to the request the JSON at `request` writes, each secret it
/// names the one at its place among the handles of `secrets`, which are
/// lent for the call: `{ "status", "headers", "body" }`.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_replay_send(
    replay: Option<&LunarlightReplay>,
    request: *const u8,
    request_len: usize,
    secrets: LunarlightSecrets,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let replay = held(replay, "the replay")?;
        // SAFETY: the caller lends `request_len` bytes at `request`.
        let request = unsafe { text(request, request_len) }?;
        // SAFETY: the caller lends the handles of `secrets`.
        let secrets = unsafe { self::secrets(secrets) }?;
        answered(out, replay.0.send(request, &secrets)?)
    })
}

/// Whether each request was one the cassette holds, and each exchange that
/// had to be asked for was: `DONE` where they were.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_replay_finish(
    replay: Option<&LunarlightReplay>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        held(replay, "the replay")?.0.finish()?;
        Ok(LunarlightStatus::Done)
    })
}

/// Frees `replay`. A null `replay` is nothing to free.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_replay_free(replay: Option<Box<LunarlightReplay>>) {
    drop(replay);
}

/// A recorder of what the JSON at `recording` writes, each secret its
/// scrub names the one at its place among the handles of `secrets`, which
/// are lent for the call, reading the time from `told`, which the host
/// tells before it calls in. The clock is lent: the host frees its handle
/// as it would otherwise.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_recorder_new(
    recording: *const u8,
    recording_len: usize,
    secrets: LunarlightSecrets,
    told: Option<&LunarlightTold>,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightRecorder>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        // SAFETY: the caller lends `recording_len` bytes at `recording`.
        let recording = unsafe { text(recording, recording_len) }?;
        // SAFETY: the caller lends the handles of `secrets`.
        let secrets = unsafe { self::secrets(secrets) }?;
        let told = held(told, "the clock")?.0.clone();
        let recorder = Recorder::new(recording, &secrets, move || told.now())?;
        handed(out, LunarlightRecorder(recorder))
    })
}

/// Sends the request the JSON at `request` writes, each secret it names
/// the one at its place among the handles of `secrets`, which are lent
/// for the call, through the host's client, and records it: `ASKS` with
/// the task that waits for the host's client written to `task`, and once
/// it is answered `DONE` with the response written to `out`. The host
/// sends the request it lent here, its secrets as it holds them.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_recorder_send(
    recorder: Option<&LunarlightRecorder>,
    request: *const u8,
    request_len: usize,
    secrets: LunarlightSecrets,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    task: Option<&mut MaybeUninit<Option<Box<LunarlightSendTask>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let recorder = held(recorder, "the recorder")?;
        // SAFETY: the caller lends `request_len` bytes at `request`.
        let request = unsafe { text(request, request_len) }?;
        // SAFETY: the caller lends the handles of `secrets`.
        let secrets = unsafe { self::secrets(secrets) }?;
        task::stepped(out, task, || recorder.0.send(request, &secrets))
    })
}

/// What was recorded, scrubbed, as a cassette the host frees.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_recorder_cassette(
    recorder: Option<&LunarlightRecorder>,
    out: Option<&mut MaybeUninit<Option<Box<LunarlightCassette>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    called(failure, || {
        let recorded = held(recorder, "the recorder")?.0.cassette()?;
        handed(out, LunarlightCassette(recorded))
    })
}

/// Frees `recorder`, and what it recorded. A null `recorder` is nothing to
/// free.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_recorder_free(recorder: Option<Box<LunarlightRecorder>>) {
    drop(recorder);
}

/// What `task` asks, as JSON, which lasts as long as the task.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_send_task_question(
    task: Option<&LunarlightSendTask>,
    out: Option<&mut MaybeUninit<LunarlightStr>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    task::question(task, out, failure)
}

/// Takes `task` on with the answer the JSON at `answer` writes, and answers
/// as `lunarlight_recorder_send` does. The task is taken whatever the call
/// comes to, and is not freed by the host after.
///
/// # Safety
///
/// Each pointer is null or valid for what it is, as of every function,
/// and `task` is not used again.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn lunarlight_send_task_answer(
    task: Option<Box<LunarlightSendTask>>,
    answer: *const u8,
    answer_len: usize,
    out: Option<&mut MaybeUninit<LunarlightBuffer>>,
    next: Option<&mut MaybeUninit<Option<Box<LunarlightSendTask>>>>,
    failure: Option<&mut MaybeUninit<LunarlightFailure>>,
) -> LunarlightStatus {
    // SAFETY: the caller lends `answer_len` bytes at `answer`, and uses
    // `task` no more, as `task::answer` asks.
    unsafe { task::answer(task, answer, answer_len, out, next, failure) }
}

/// Frees `task`, which then asks nothing more: its request, which has no
/// answer, is left out of what is recorded. A null `task` is nothing to
/// free.
#[unsafe(no_mangle)]
pub extern "C" fn lunarlight_send_task_free(task: Option<Box<LunarlightSendTask>>) {
    drop(task);
}

impl Asking for LunarlightSendTask {
    type Answer = String;
    type Out = LunarlightBuffer;

    fn of(task: Task<String>) -> Self {
        Self(task)
    }

    fn task(&self) -> &Task<String> {
        &self.0
    }

    fn taken(self) -> Task<String> {
        self.0
    }

    fn done(
        out: &mut MaybeUninit<LunarlightBuffer>,
        answer: String,
    ) -> Result<LunarlightStatus, Failure> {
        answered(Some(out), answer)
    }
}
