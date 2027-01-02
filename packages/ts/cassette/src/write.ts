import { textOf } from '@nightworksio/lunarlight-shared';
import { base64 } from '@nightworksio/lunarlight-encoding';

import { type Body, pieces } from './body.ts';
import { type Exchange, type Header, type Recording, why } from './cassette.ts';
import { VERSION, read, written } from './read.ts';

/** A header as the file writes it, in one line. */
function line([name, value]: Header): string {
    return `${name}: ${value}`;
}

/** A body in the form the file writes it in: text where it is UTF-8, and Base64 where not. */
function form(body: Body): object {
    if ('omitted' in body) {
        return { omitted: body.omitted };
    }
    const text = textOf(body.bytes);
    return {
        text: text === undefined ? undefined : pieces(text),
        base64: text === undefined ? base64(body.bytes) : undefined,
        scrubbed: body.scrubbed ? true : undefined,
    };
}

/** An exchange, its fields in the order the file has them. */
function exchange(one: Exchange): object {
    const { request, answer, latencyMs } = one;
    return {
        request: {
            method: request.method,
            url: request.url,
            headers: request.headers.map(line),
            body: form(request.body),
        },
        response:
            typeof answer === 'string'
                ? undefined
                : {
                      status: answer.status,
                      headers: answer.headers.map(line),
                      body: form(answer.body),
                  },
        failure: typeof answer === 'string' ? answer : undefined,
        unconnected: why(one),
        latency_ms: latencyMs,
    };
}

/**
 * `recording` as its file holds it, ending in a newline. The same recording is the same text
 * wherever it is written.
 *
 * @throws {@link ReadError} where what it holds is nothing a reader takes, such as a URL that is
 * not absolute, or it is longer than the default {@link Limits} let a file be: no file is written
 * that a reader with its defaults cannot read.
 */
export function write(recording: Recording): string {
    const file = {
        version: VERSION,
        recorded_at: recording.recordedAt === undefined ? undefined : written(recording.recordedAt),
        exchanges: recording.exchanges.map(exchange),
    };
    const json = `${JSON.stringify(file, null, 2)}\n`;
    read(json);
    return json;
}
