//! `doctor`: a report made with its secrets lent as handles, rendered as
//! the bridge renders it, and a report, a list of secrets or an answer
//! that is not there refused.

use std::ptr;

use lunarlight_bridge::doctor as bridge;
use lunarlight_bridge::secret::Secret as Held;
use lunarlight_c::doctor::{
    LunarlightReport, lunarlight_report_annotations, lunarlight_report_code_quality,
    lunarlight_report_exit_code, lunarlight_report_free, lunarlight_report_github,
    lunarlight_report_json, lunarlight_report_markdown, lunarlight_report_new,
    lunarlight_report_sarif, lunarlight_report_status, lunarlight_report_text,
};
use lunarlight_c::secret::{LunarlightSecret, LunarlightSecrets};
use serde_json::json;

use super::surface::doctor::Report;
use super::surface::secret::{Secret, lent};
use super::surface::{Failure, Owned, called};
use super::{NOT_UTF8, NOWHERE, UNREAD, declined, nowhere, said};

/// A token, which no rendering shows.
const TOKEN: &[u8] = b"tok-4f9a";

/// A report of a check that failed, whose evidence holds the secret at 0.
fn failing() -> String {
    json!({ "name": "doctor", "checks": [{
        "id": "token",
        "title": "Token",
        "status": "fail",
        "what": "The token is refused.",
        "means": "Nothing is sent.",
        "todo": "Issue another.",
        "location": { "file": "config/app.toml", "line": 3 },
        "evidence": [
            { "name": "token", "value": [{ "plain": "Bearer " }, { "secret": 0 }] },
            { "name": "held", "value": null },
        ],
    }] })
    .to_string()
}

/// Why the report `failing` writes is refused with the secrets `secrets`
/// lists, which is a request of the host's written wrong.
fn refused(secrets: LunarlightSecrets) -> String {
    let refused = declined(made(secrets));
    assert_eq!(refused.kind, "request");
    refused.message
}

/// The report `failing` writes, made with the secrets `secrets` lists.
fn made(secrets: LunarlightSecrets) -> Result<Owned<LunarlightReport>, Failure> {
    let report = failing();
    called(|out, failure| {
        // SAFETY: the report is lent for the call, and the list is as each
        // case writes it.
        unsafe { lunarlight_report_new(report.as_ptr(), report.len(), secrets, out, failure) }
    })
    .map(|made| Owned::new(made, lunarlight_report_free))
}

#[test]
fn a_report_renders_as_the_bridge_s_and_shows_no_secret() {
    let token = Secret::new(TOKEN, Some("API_TOKEN"));
    let report = Report::new(&failing(), &[&token]).unwrap();
    let held = Held::new(TOKEN, Some("API_TOKEN"));
    let bridged = bridge::Report::new(&failing(), &[&held]).unwrap();
    assert_eq!(report.status(), bridged.status());
    assert_eq!(report.exit_code(3, 4), bridged.exit_code(3, 4));
    let (unplaced, root) = (Some("Cargo.toml"), Some("/src"));
    let rendered = [
        (report.text(), bridged.text()),
        (report.json(), bridged.json()),
        (report.github(), bridged.github()),
        (report.markdown(80), bridged.markdown(80)),
        (report.sarif(None, None), bridged.sarif(None, None)),
        (report.sarif(unplaced, root), bridged.sarif(unplaced, root)),
        (report.code_quality(None), bridged.code_quality(None)),
        (
            report.code_quality(unplaced),
            bridged.code_quality(unplaced),
        ),
        (report.annotations(None), bridged.annotations(None)),
        (report.annotations(unplaced), bridged.annotations(unplaced)),
    ];
    for (through, bridged) in rendered {
        assert_eq!(through, bridged);
        assert!(!through.contains("tok-4f9a"), "{through}");
    }
}

#[test]
fn a_list_of_secrets_that_is_not_there_is_refused_by_its_place() {
    let none = LunarlightSecrets {
        ptr: ptr::null(),
        len: 1,
    };
    let why = refused(none);
    assert_eq!(why, "a pointer to secrets of a length above 0 is null");
    let words = [0_usize; 2];
    let crooked = LunarlightSecrets {
        ptr: words.as_ptr().cast::<u8>().wrapping_add(1).cast(),
        len: 1,
    };
    let why = refused(crooked);
    assert_eq!(why, "the secrets do not start where a pointer may");
    let token = Secret::new(TOKEN, None);
    let held = token.0.lent().map_or(ptr::null(), ptr::from_ref);
    let askew: *const LunarlightSecret = held.cast::<u8>().wrapping_add(1).cast();
    for handle in [ptr::null(), askew] {
        let handles = [held, handle];
        let why = refused(lent(&handles));
        assert_eq!(why, "the secret at 1 is null or no handle");
    }
    let unlent = LunarlightSecrets {
        ptr: ptr::null(),
        len: 0,
    };
    assert!(refused(unlent).contains("secret at 0"));
    assert!(made(lent(&[held])).is_ok());
}

#[test]
fn a_report_or_an_answer_that_is_not_there_is_refused() {
    let refused = [
        called(|out, failure| lunarlight_report_status(None, out, failure)).map(drop),
        called(|out, failure| lunarlight_report_exit_code(None, 1, 2, out, failure)).map(drop),
        called(|out, failure| lunarlight_report_text(None, out, failure)).map(drop),
        called(|out, failure| lunarlight_report_json(None, out, failure)).map(drop),
        called(|out, failure| lunarlight_report_github(None, out, failure)).map(drop),
        called(|out, failure| lunarlight_report_markdown(None, 80, out, failure)).map(drop),
        called(|out, failure| {
            // SAFETY: neither text is lent.
            unsafe { lunarlight_report_sarif(None, ptr::null(), 0, ptr::null(), 0, out, failure) }
        })
        .map(drop),
        called(|out, failure| {
            // SAFETY: no text is lent.
            unsafe { lunarlight_report_code_quality(None, ptr::null(), 0, out, failure) }
        })
        .map(drop),
        called(|out, failure| {
            // SAFETY: no text is lent.
            unsafe { lunarlight_report_annotations(None, ptr::null(), 0, out, failure) }
        })
        .map(drop),
    ];
    for refused in refused {
        assert_eq!(said(&declined(refused)), ("request", "the report is null"));
    }
    lunarlight_report_free(None);
    let token = Secret::new(TOKEN, None);
    let report = Report::new(&failing(), &[&token]).unwrap();
    let held = report.0.lent();
    let unwritten = [
        nowhere(|failure| lunarlight_report_status(held, None, failure)),
        nowhere(|failure| lunarlight_report_exit_code(held, 1, 2, None, failure)),
        nowhere(|failure| lunarlight_report_text(held, None, failure)),
    ];
    for refused in unwritten {
        assert_eq!(said(&refused), ("request", NOWHERE));
    }
}

#[test]
fn a_text_that_is_not_utf8_is_refused() {
    let none = LunarlightSecrets {
        ptr: ptr::null(),
        len: 0,
    };
    let unread = called(|out, failure| {
        // SAFETY: the bytes are lent for the call, and no secret.
        unsafe { lunarlight_report_new(NOT_UTF8.as_ptr(), 2, none, out, failure) }
    });
    assert_eq!(said(&declined(unread)), UNREAD);
    let token = Secret::new(TOKEN, None);
    let report = Report::new(&failing(), &[&token]).unwrap();
    let held = report.0.lent();
    let rendered = [
        called(|out, failure| {
            // SAFETY: the bytes are lent for the call.
            unsafe {
                lunarlight_report_sarif(held, NOT_UTF8.as_ptr(), 2, ptr::null(), 0, out, failure)
            }
        }),
        called(|out, failure| {
            // SAFETY: the bytes are lent for the call.
            unsafe {
                lunarlight_report_sarif(held, ptr::null(), 0, NOT_UTF8.as_ptr(), 2, out, failure)
            }
        }),
        called(|out, failure| {
            // SAFETY: the bytes are lent for the call.
            unsafe { lunarlight_report_code_quality(held, NOT_UTF8.as_ptr(), 2, out, failure) }
        }),
        called(|out, failure| {
            // SAFETY: the bytes are lent for the call.
            unsafe { lunarlight_report_annotations(held, NOT_UTF8.as_ptr(), 2, out, failure) }
        }),
    ];
    for refused in rendered {
        assert_eq!(said(&declined(refused)), UNREAD);
    }
}
