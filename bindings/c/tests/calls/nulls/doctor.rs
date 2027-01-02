//! A report's calls lent a null.

use super::super::unheld;
use super::{NO_SECRETS, NOTHING, unplaced};

#[cfg(feature = "doctor")]
#[test]
fn a_report_refuses_a_null_and_frees_one() {
    use lunarlight_c::doctor::{
        lunarlight_report_annotations, lunarlight_report_code_quality, lunarlight_report_exit_code,
        lunarlight_report_free, lunarlight_report_github, lunarlight_report_json,
        lunarlight_report_markdown, lunarlight_report_new, lunarlight_report_sarif,
        lunarlight_report_status, lunarlight_report_text,
    };

    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_report_new(NOTHING, 0, NO_SECRETS, 0, None, failure) }
    });
    unplaced(|failure| lunarlight_report_status(None, None, failure));
    unplaced(|failure| lunarlight_report_exit_code(None, 1, 2, None, failure));
    unplaced(|failure| lunarlight_report_text(None, None, failure));
    unplaced(|failure| lunarlight_report_json(None, None, failure));
    unplaced(|failure| lunarlight_report_github(None, None, failure));
    unplaced(|failure| lunarlight_report_markdown(None, 80, None, failure));
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_report_sarif(None, NOTHING, 0, NOTHING, 0, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_report_code_quality(None, NOTHING, 0, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_report_annotations(None, NOTHING, 0, None, failure) }
    });

    unheld("the report", |out, failure| {
        lunarlight_report_status(None, out, failure)
    });
    unheld("the report", |out, failure| {
        lunarlight_report_exit_code(None, 1, 2, out, failure)
    });
    unheld("the report", |out, failure| {
        lunarlight_report_text(None, out, failure)
    });
    unheld("the report", |out, failure| {
        lunarlight_report_json(None, out, failure)
    });
    unheld("the report", |out, failure| {
        lunarlight_report_github(None, out, failure)
    });
    unheld("the report", |out, failure| {
        lunarlight_report_markdown(None, 80, out, failure)
    });
    unheld("the report", |out, failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_report_sarif(None, NOTHING, 0, NOTHING, 0, out, failure) }
    });
    unheld("the report", |out, failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_report_code_quality(None, NOTHING, 0, out, failure) }
    });
    unheld("the report", |out, failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_report_annotations(None, NOTHING, 0, out, failure) }
    });

    lunarlight_report_free(None);
}
