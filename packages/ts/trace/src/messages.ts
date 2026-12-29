// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-check messages --write`, and never by
// hand: a test fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/** A traceparent is a header that says which trace a request belongs to, as the standard W3C Trace Context writes it. */
export function traceparentMalformed(): said.Message {
    return new said.Message('trace.traceparent.malformed', 'the traceparent is not of the form W3C Trace Context writes');
}

/** A traceparent is a header that says which trace a request belongs to, as the standard W3C Trace Context writes it. */
export function traceparentForbiddenVersion(): said.Message {
    return new said.Message('trace.traceparent.forbidden_version', 'the traceparent is of the version ff, which is none');
}

/** A traceparent is a header that says which trace a request belongs to, as the standard W3C Trace Context writes it. The flags are its last field. */
export function traceparentTrailing(): said.Message {
    return new said.Message('trace.traceparent.trailing', 'the traceparent of version 00 has more after its flags');
}

/** A traceparent is a header that says which trace a request belongs to, as the standard W3C Trace Context writes it. */
export function traceparentZeroTraceId(): said.Message {
    return new said.Message('trace.traceparent.zero_trace_id', 'the traceparent names a trace that is all zero');
}

/** A traceparent is a header that says which trace a request belongs to, as the standard W3C Trace Context writes it. The parent is the part of the trace the request was made in. */
export function traceparentZeroParentId(): said.Message {
    return new said.Message('trace.traceparent.zero_parent_id', 'the traceparent names a parent that is all zero');
}

/** A tracestate is a header in which the services of a trace keep something of their own, in members such as key=value, as the standard W3C Trace Context writes it. */
export function tracestateMember(): said.Message {
    return new said.Message('trace.tracestate.member', 'a member of the tracestate has no `=`');
}

/** A tracestate is a header in which the services of a trace keep something of their own, in members such as key=value, as the standard W3C Trace Context writes it. */
export function tracestateKey(): said.Message {
    return new said.Message('trace.tracestate.key', 'a key of the tracestate is not of the form W3C Trace Context writes');
}

/** A tracestate is a header in which the services of a trace keep something of their own, in members such as key=value, as the standard W3C Trace Context writes it. */
export function tracestateValue(): said.Message {
    return new said.Message('trace.tracestate.value', 'a value of the tracestate is not of the form W3C Trace Context writes');
}

/** A tracestate is a header in which the services of a trace keep something of their own, in members such as key=value, as the standard W3C Trace Context writes it. */
export function tracestateRepeated(): said.Message {
    return new said.Message('trace.tracestate.repeated', 'a key of the tracestate is given twice');
}

/** A tracestate is a header in which the services of a trace keep something of their own, in members such as key=value, as the standard W3C Trace Context writes it. */
export function tracestateTooMany(): said.Message {
    return new said.Message('trace.tracestate.too_many', 'the tracestate holds more than 32 members');
}

/** A collector is the service the records of what a program did are sent to. How it did not answer is a word of the program, such as `timed_out`, and what was lost one of the messages under `lost`. */
export function exportUnanswered(how: string, lost: said.Message): said.Message {
    return new said.Message('trace.export.unanswered', `the collector did not answer (${how}), and ${lost.english}`, [
        said.publicly('how', said.text(how)),
        said.publicly('lost', said.nested(lost.said)),
    ]);
}

/** A collector is the service the records of what a program did are sent to. The status is the number it answered with, and what was lost one of the messages under `lost`. */
export function exportRefused(status: number | bigint, lost: said.Message): said.Message {
    return new said.Message('trace.export.refused', `the collector answered ${status}, and ${lost.english}`, [
        said.publicly('status', said.whole(status)),
        said.publicly('lost', said.nested(lost.said)),
    ]);
}

/** A collector is the service the records of what a program did are sent to. gRPC is a way services speak to each other, its status a number, and what was lost one of the messages under `lost`. */
export function exportFailed(status: number | bigint, lost: said.Message): said.Message {
    return new said.Message('trace.export.failed', `the collector answered with gRPC status ${status}, and ${lost.english}`, [
        said.publicly('status', said.whole(status)),
        said.publicly('lost', said.nested(lost.said)),
    ]);
}

/** It ends the messages under `export`, and is said of records of what a program did, a word of the standard OpenTelemetry for each kind. */
export function lostTraces(records: number | bigint): said.Message {
    return new said.Message('trace.lost.traces', `${records} spans were lost`, [
        said.publicly('records', said.whole(records)),
    ]);
}

/** It ends the messages under `export`, and is said of records of what a program did, a word of the standard OpenTelemetry for each kind. */
export function lostMetrics(records: number | bigint): said.Message {
    return new said.Message('trace.lost.metrics', `${records} data points were lost`, [
        said.publicly('records', said.whole(records)),
    ]);
}

/** It ends the messages under `export`, and is said of records of what a program did, a word of the standard OpenTelemetry for each kind. */
export function lostLogs(records: number | bigint): said.Message {
    return new said.Message('trace.lost.logs', `${records} log records were lost`, [
        said.publicly('records', said.whole(records)),
    ]);
}
