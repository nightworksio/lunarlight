// Why a stream was not read on, or an event not written.

import { numbered } from '@nightworksio/lunarlight-bytes';

/**
 * Why a stream was not read on, or an event not written, by the name it has in every language:
 * `line_too_long`, `event_too_large` and `held_too_much` for a stream, `id_breaks_line`,
 * `id_holds_null` and `id_unsendable` for an id to resume from, and `id_breaks_line`,
 * `id_holds_null`, `name_breaks_line` and `retry_too_long` for a frame.
 */
export type Reason =
    | 'line_too_long'
    | 'event_too_large'
    | 'held_too_much'
    | 'id_breaks_line'
    | 'id_holds_null'
    | 'id_unsendable'
    | 'name_breaks_line'
    | 'retry_too_long';

/** What each reason means, with the limit it went past where it has one. */
const SAYS: Readonly<Record<Reason, (limit: number | undefined) => string>> = {
    line_too_long: (limit) =>
        `the stream has a line longer than ${numbered(Number(limit), 'byte', 'bytes')}`,
    event_too_large: (limit) =>
        `the stream has an event larger than ${numbered(Number(limit), 'byte', 'bytes')}`,
    held_too_much: (limit) =>
        `the stream asks to hold more than ${numbered(Number(limit), 'byte', 'bytes')}`,
    id_breaks_line: () => 'the id holds a line break',
    id_holds_null: () => 'the id holds NUL',
    id_unsendable: () => 'the id cannot be sent back in a header',
    name_breaks_line: () => 'the event name holds a line break',
    retry_too_long: () => 'the retry is longer than a reader takes',
};

/**
 * Why a stream was not read on, or an event not written. It holds numbers and nothing of the
 * stream, so it may be printed.
 */
export class SseError extends Error {
    override readonly name = 'SseError';
    /** Its reason's name, the word a vector expects, the same in every language. */
    readonly kind: Reason;
    /** The limit the stream passed, in bytes, where the refusal is of a stream. */
    readonly limit: number | undefined;

    /** @internal */
    constructor(kind: Reason, limit?: number) {
        super(SAYS[kind](limit));
        this.kind = kind;
        this.limit = limit;
    }
}
