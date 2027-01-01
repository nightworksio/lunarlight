//! A cassette's, a replay's and a recorder's calls lent a null.

use super::super::surface::Out;
use super::super::unheld;
use super::{NO_SECRETS, NOTHING, unplaced};

#[cfg(feature = "cassette")]
#[test]
fn a_cassette_refuses_a_null_and_frees_one() {
    use lunarlight_c::cassette::{
        lunarlight_cassette_exchanges, lunarlight_cassette_free, lunarlight_cassette_read,
        lunarlight_cassette_scrubbed, lunarlight_cassette_written, lunarlight_recorder_cassette,
        lunarlight_recorder_free, lunarlight_recorder_new, lunarlight_recorder_send,
        lunarlight_replay_finish, lunarlight_replay_free, lunarlight_replay_new,
        lunarlight_replay_send,
    };

    use super::super::surface::checked;

    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_cassette_read(NOTHING, 0, NOTHING, 0, None, failure) }
    });
    unplaced(|failure| lunarlight_cassette_exchanges(None, None, failure));
    unplaced(|failure| lunarlight_cassette_written(None, None, failure));
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_cassette_scrubbed(None, NOTHING, 0, NO_SECRETS, 0, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_replay_new(None, NOTHING, 0, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_replay_send(None, NOTHING, 0, NO_SECRETS, 0, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_recorder_new(NOTHING, 0, NO_SECRETS, 0, None, None, failure) }
    });
    let mut task = Out::uninit();
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe {
            lunarlight_recorder_send(
                None,
                NOTHING,
                0,
                NO_SECRETS,
                0,
                None,
                Some(&mut task),
                failure,
            )
        }
    });
    let mut out = Out::uninit();
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe {
            lunarlight_recorder_send(
                None,
                NOTHING,
                0,
                NO_SECRETS,
                0,
                Some(&mut out),
                None,
                failure,
            )
        }
    });
    unplaced(|failure| lunarlight_recorder_cassette(None, None, failure));

    unheld("the cassette", |out, failure| {
        lunarlight_cassette_exchanges(None, out, failure)
    });
    unheld("the cassette", |out, failure| {
        lunarlight_cassette_written(None, out, failure)
    });
    unheld("the cassette", |out, failure| {
        // SAFETY: the scrub is lent for the call.
        unsafe {
            lunarlight_cassette_scrubbed(None, b"{}".as_ptr(), 2, NO_SECRETS, 0, out, failure)
        }
    });
    unheld("the cassette", |out, failure| {
        // SAFETY: the rules are lent for the call.
        unsafe { lunarlight_replay_new(None, b"{}".as_ptr(), 2, out, failure) }
    });
    unheld("the replay", |out, failure| {
        // SAFETY: the request is lent for the call.
        unsafe { lunarlight_replay_send(None, b"{}".as_ptr(), 2, NO_SECRETS, 0, out, failure) }
    });
    let unfinished = checked(|failure| lunarlight_replay_finish(None, failure));
    assert_eq!(unfinished.unwrap_err().message, "the replay is null");
    unheld("the clock", |out, failure| {
        // SAFETY: the recording is lent for the call.
        unsafe { lunarlight_recorder_new(b"{}".as_ptr(), 2, NO_SECRETS, 0, None, out, failure) }
    });
    let mut task = Out::uninit();
    unheld("the recorder", |out, failure| {
        // SAFETY: the request is lent for the call.
        unsafe {
            lunarlight_recorder_send(
                None,
                b"{}".as_ptr(),
                2,
                NO_SECRETS,
                0,
                out,
                Some(&mut task),
                failure,
            )
        }
    });
    unheld("the recorder", |out, failure| {
        lunarlight_recorder_cassette(None, out, failure)
    });

    lunarlight_cassette_free(None);
    lunarlight_replay_free(None);
    lunarlight_recorder_free(None);
}
