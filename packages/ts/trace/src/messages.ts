// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-catalog`, and never by hand: a test
// fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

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
