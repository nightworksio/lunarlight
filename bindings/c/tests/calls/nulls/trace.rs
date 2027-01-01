//! An endpoint's, an export's, a tracer's, a span's, a meter's and a
//! logger's calls lent a null.

use lunarlight_c::trace::logger::{
    lunarlight_trace_logger_counts, lunarlight_trace_logger_due, lunarlight_trace_logger_emit,
    lunarlight_trace_logger_free, lunarlight_trace_logger_new, lunarlight_trace_logger_pending,
    lunarlight_trace_logger_settle, lunarlight_trace_logger_take,
};
use lunarlight_c::trace::meter::{
    lunarlight_trace_counter_add, lunarlight_trace_counter_free, lunarlight_trace_histogram_free,
    lunarlight_trace_histogram_record, lunarlight_trace_meter_counter,
    lunarlight_trace_meter_counts, lunarlight_trace_meter_free, lunarlight_trace_meter_histogram,
    lunarlight_trace_meter_new, lunarlight_trace_meter_prometheus, lunarlight_trace_meter_settle,
    lunarlight_trace_meter_take,
};
use lunarlight_c::trace::{
    lunarlight_trace_carried, lunarlight_trace_endpoint_free, lunarlight_trace_endpoint_host,
    lunarlight_trace_endpoint_new, lunarlight_trace_export_body, lunarlight_trace_export_free,
    lunarlight_trace_export_host, lunarlight_trace_export_records, lunarlight_trace_export_request,
    lunarlight_trace_export_secret, lunarlight_trace_export_secrets,
    lunarlight_trace_export_signal, lunarlight_trace_received, lunarlight_trace_span_context,
    lunarlight_trace_span_end, lunarlight_trace_span_free, lunarlight_trace_span_name,
    lunarlight_trace_span_recording, lunarlight_trace_span_set, lunarlight_trace_span_status,
    lunarlight_trace_traceparent, lunarlight_trace_tracer_begin,
    lunarlight_trace_tracer_carried_on, lunarlight_trace_tracer_counts,
    lunarlight_trace_tracer_due, lunarlight_trace_tracer_free, lunarlight_trace_tracer_new,
    lunarlight_trace_tracer_pending, lunarlight_trace_tracer_settle, lunarlight_trace_tracer_take,
    lunarlight_trace_tracestate,
};

use super::super::surface::checked;
use super::super::surface::redact::Redactor;
use super::super::surface::trace::Endpoint;
use super::super::unheld;
use super::{NO_SECRETS, NOTHING, unplaced};

/// An endpoint whose address is plain, which no test here sends to.
fn endpoint() -> Endpoint {
    Endpoint::new(
        r#"{ "encoding": "json", "url": "https://collector.example" }"#,
        &[],
    )
    .unwrap()
}

#[test]
fn every_call_refuses_an_answer_with_nowhere_to_go() {
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_trace_traceparent(NOTHING, 0, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_trace_tracestate(NOTHING, 0, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_trace_received(NOTHING, 0, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_trace_carried(NOTHING, 0, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_trace_endpoint_new(NOTHING, 0, NO_SECRETS, 0, None, failure) }
    });
    unplaced(|failure| lunarlight_trace_endpoint_host(None, None, failure));
    unplaced(|failure| lunarlight_trace_export_signal(None, None, failure));
    unplaced(|failure| lunarlight_trace_export_records(None, None, failure));
    unplaced(|failure| lunarlight_trace_export_host(None, None, failure));
    unplaced(|failure| lunarlight_trace_export_request(None, None, failure));
    unplaced(|failure| lunarlight_trace_export_secrets(None, None, failure));
    unplaced(|failure| lunarlight_trace_export_secret(None, 0, None, failure));
    unplaced(|failure| lunarlight_trace_export_body(None, None, failure));
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_trace_tracer_new(NOTHING, 0, None, None, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_trace_tracer_begin(None, NOTHING, 0, NOTHING, 0, 0.0, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_trace_tracer_carried_on(None, NOTHING, 0, None, failure) }
    });
    unplaced(|failure| lunarlight_trace_tracer_counts(None, None, failure));
    unplaced(|failure| lunarlight_trace_tracer_pending(None, None, failure));
    unplaced(|failure| lunarlight_trace_tracer_due(None, 0.0, None, failure));
    unplaced(|failure| lunarlight_trace_tracer_take(None, None, failure));
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_trace_tracer_settle(None, 1, NOTHING, 0, NOTHING, 0, None, failure) }
    });
    unplaced(|failure| lunarlight_trace_span_context(None, None, failure));
    unplaced(|failure| lunarlight_trace_span_recording(None, None, failure));
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_trace_meter_new(NOTHING, 0, None, 0.0, None, failure) }
    });
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe {
            lunarlight_trace_meter_counter(None, NOTHING, 0, NOTHING, 0, NOTHING, 0, None, failure)
        }
    });
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe {
            lunarlight_trace_meter_histogram(
                None, NOTHING, 0, NOTHING, 0, NOTHING, 0, NOTHING, 0, None, failure,
            )
        }
    });
    unplaced(|failure| lunarlight_trace_meter_take(None, None, 0.0, None, failure));
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_trace_meter_settle(None, 1, NOTHING, 0, NOTHING, 0, None, failure) }
    });
    unplaced(|failure| lunarlight_trace_meter_counts(None, None, failure));
    unplaced(|failure| lunarlight_trace_meter_prometheus(None, 0.0, None, failure));
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_trace_logger_new(NOTHING, 0, None, None, None, failure) }
    });
    unplaced(|failure| lunarlight_trace_logger_counts(None, None, failure));
    unplaced(|failure| lunarlight_trace_logger_pending(None, None, failure));
    unplaced(|failure| lunarlight_trace_logger_due(None, 0.0, None, failure));
    unplaced(|failure| lunarlight_trace_logger_take(None, None, failure));
    unplaced(|failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_trace_logger_settle(None, 1, NOTHING, 0, NOTHING, 0, None, failure) }
    });
}

#[test]
fn an_endpoint_an_export_a_tracer_and_a_span_refuse_a_null_handle() {
    let (endpoint, redactor) = (endpoint(), Redactor::new("{}", &[]).unwrap());
    let described = br#"{ "service": "notes" }"#;
    let answer = br#"{ "status": 200, "headers": [] }"#;

    unheld("the endpoint", |out, failure| {
        lunarlight_trace_endpoint_host(None, out, failure)
    });
    unheld("the export", |out, failure| {
        lunarlight_trace_export_signal(None, out, failure)
    });
    unheld("the export", |out, failure| {
        lunarlight_trace_export_records(None, out, failure)
    });
    unheld("the export", |out, failure| {
        lunarlight_trace_export_host(None, out, failure)
    });
    unheld("the export", |out, failure| {
        lunarlight_trace_export_request(None, out, failure)
    });
    unheld("the export", |out, failure| {
        lunarlight_trace_export_secrets(None, out, failure)
    });
    unheld("the export", |out, failure| {
        lunarlight_trace_export_secret(None, 0, out, failure)
    });
    unheld("the export", |out, failure| {
        lunarlight_trace_export_body(None, out, failure)
    });
    unheld("the endpoint", |out, failure| {
        // SAFETY: the configuration is lent for the call.
        unsafe {
            lunarlight_trace_tracer_new(
                described.as_ptr(),
                described.len(),
                None,
                redactor.0.lent(),
                out,
                failure,
            )
        }
    });
    unheld("the redactor", |out, failure| {
        // SAFETY: the configuration is lent for the call.
        unsafe {
            lunarlight_trace_tracer_new(
                described.as_ptr(),
                described.len(),
                endpoint.0.lent(),
                None,
                out,
                failure,
            )
        }
    });
    unheld("the tracer", |out, failure| {
        // SAFETY: nothing is lent.
        unsafe { lunarlight_trace_tracer_begin(None, NOTHING, 0, NOTHING, 0, 0.0, out, failure) }
    });
    unheld("the tracer", |out, failure| {
        // SAFETY: the headers are lent for the call.
        unsafe { lunarlight_trace_tracer_carried_on(None, b"[]".as_ptr(), 2, out, failure) }
    });
    unheld("the tracer", |out, failure| {
        lunarlight_trace_tracer_counts(None, out, failure)
    });
    unheld("the tracer", |out, failure| {
        lunarlight_trace_tracer_pending(None, out, failure)
    });
    unheld("the tracer", |out, failure| {
        lunarlight_trace_tracer_due(None, 0.0, out, failure)
    });
    unheld("the tracer", |out, failure| {
        lunarlight_trace_tracer_take(None, out, failure)
    });
    unheld("the tracer", |out, failure| {
        // SAFETY: the answer is lent for the call.
        unsafe {
            lunarlight_trace_tracer_settle(
                None,
                1,
                answer.as_ptr(),
                answer.len(),
                NOTHING,
                0,
                out,
                failure,
            )
        }
    });
    unheld("the span", |out, failure| {
        lunarlight_trace_span_context(None, out, failure)
    });
    unheld("the span", |out, failure| {
        lunarlight_trace_span_recording(None, out, failure)
    });
}

#[test]
fn a_meter_and_a_logger_refuse_a_null_handle() {
    let (endpoint, redactor) = (endpoint(), Redactor::new("{}", &[]).unwrap());
    let described = br#"{ "service": "notes" }"#;
    let answer = br#"{ "status": 200, "headers": [] }"#;

    unheld("the redactor", |out, failure| {
        // SAFETY: the configuration is lent for the call.
        unsafe {
            lunarlight_trace_meter_new(described.as_ptr(), described.len(), None, 0.0, out, failure)
        }
    });
    unheld("the meter", |out, failure| {
        // SAFETY: nothing is lent.
        unsafe {
            lunarlight_trace_meter_counter(None, NOTHING, 0, NOTHING, 0, NOTHING, 0, out, failure)
        }
    });
    unheld("the meter", |out, failure| {
        // SAFETY: nothing is lent.
        unsafe {
            lunarlight_trace_meter_histogram(
                None, NOTHING, 0, NOTHING, 0, NOTHING, 0, NOTHING, 0, out, failure,
            )
        }
    });
    unheld("the meter", |out, failure| {
        lunarlight_trace_meter_take(None, endpoint.0.lent(), 0.0, out, failure)
    });
    unheld("the meter", |out, failure| {
        // SAFETY: the answer is lent for the call.
        unsafe {
            lunarlight_trace_meter_settle(
                None,
                1,
                answer.as_ptr(),
                answer.len(),
                NOTHING,
                0,
                out,
                failure,
            )
        }
    });
    unheld("the meter", |out, failure| {
        lunarlight_trace_meter_counts(None, out, failure)
    });
    unheld("the meter", |out, failure| {
        lunarlight_trace_meter_prometheus(None, 0.0, out, failure)
    });
    unheld("the endpoint", |out, failure| {
        // SAFETY: the configuration is lent for the call.
        unsafe {
            lunarlight_trace_logger_new(
                described.as_ptr(),
                described.len(),
                None,
                redactor.0.lent(),
                out,
                failure,
            )
        }
    });
    unheld("the logger", |out, failure| {
        lunarlight_trace_logger_counts(None, out, failure)
    });
    unheld("the logger", |out, failure| {
        lunarlight_trace_logger_pending(None, out, failure)
    });
    unheld("the logger", |out, failure| {
        lunarlight_trace_logger_due(None, 0.0, out, failure)
    });
    unheld("the logger", |out, failure| {
        lunarlight_trace_logger_take(None, out, failure)
    });
    unheld("the logger", |out, failure| {
        // SAFETY: the answer is lent for the call.
        unsafe {
            lunarlight_trace_logger_settle(
                None,
                1,
                answer.as_ptr(),
                answer.len(),
                NOTHING,
                0,
                out,
                failure,
            )
        }
    });
}

#[test]
fn a_call_that_answers_nothing_refuses_a_null_handle_and_every_handle_frees_one() {
    for (what, refused) in [
        (
            "the span",
            checked(|failure| {
                // SAFETY: nothing is lent.
                unsafe { lunarlight_trace_span_name(None, NOTHING, 0, failure) }
            }),
        ),
        (
            "the span",
            checked(|failure| {
                // SAFETY: the attributes are lent for the call.
                unsafe { lunarlight_trace_span_set(None, b"[]".as_ptr(), 2, failure) }
            }),
        ),
        (
            "the span",
            checked(|failure| {
                // SAFETY: the status is lent for the call.
                unsafe { lunarlight_trace_span_status(None, b"\"ok\"".as_ptr(), 4, failure) }
            }),
        ),
        (
            "the span",
            checked(|failure| lunarlight_trace_span_end(None, 0.0, failure)),
        ),
        (
            "the counter",
            checked(|failure| {
                // SAFETY: the attributes are lent for the call.
                unsafe { lunarlight_trace_counter_add(None, 1, b"[]".as_ptr(), 2, failure) }
            }),
        ),
        (
            "the histogram",
            checked(|failure| {
                // SAFETY: the attributes are lent for the call.
                unsafe { lunarlight_trace_histogram_record(None, 1.0, b"[]".as_ptr(), 2, failure) }
            }),
        ),
        (
            "the logger",
            checked(|failure| {
                // SAFETY: nothing is lent.
                unsafe { lunarlight_trace_logger_emit(None, NOTHING, 0, 0.0, failure) }
            }),
        ),
    ] {
        assert_eq!(refused.unwrap_err().message, format!("{what} is null"));
    }

    lunarlight_trace_endpoint_free(None);
    lunarlight_trace_export_free(None);
    lunarlight_trace_tracer_free(None);
    lunarlight_trace_span_free(None);
    lunarlight_trace_meter_free(None);
    lunarlight_trace_counter_free(None);
    lunarlight_trace_histogram_free(None);
    lunarlight_trace_logger_free(None);
}
