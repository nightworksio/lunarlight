// Why a stream was not read on, or an event not written.

import type { Message, Said, Says } from '@nightworksio/lunarlight-said';

import * as messages from './messages.ts';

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
const SAID: Readonly<Record<Reason, (limit: number) => Message>> = {
    line_too_long: messages.streamLineTooLong,
    event_too_large: messages.streamEventTooLarge,
    held_too_much: messages.streamHeldTooMuch,
    id_breaks_line: messages.frameIdBreaksLine,
    id_holds_null: messages.frameIdHoldsNull,
    id_unsendable: messages.frameIdUnsendable,
    name_breaks_line: messages.frameNameBreaksLine,
    retry_too_long: messages.frameRetryTooLong,
};

/**
 * Why a stream was not read on, or an event not written. It holds numbers and nothing of the
 * stream, so it may be printed.
 */
export class SseError extends Error implements Says {
    override readonly name = 'SseError';
    /** What it says, in no language. */
    readonly said: Said;
    /** Its reason's name, the word a vector expects, the same in every language. */
    readonly kind: Reason;
    /** The limit the stream passed, in bytes, where the refusal is of a stream. */
    readonly limit: number | undefined;

    /** @internal */
    constructor(kind: Reason, limit?: number) {
        const message = SAID[kind](Number(limit));
        super(message.english);
        this.said = message.said;
        this.kind = kind;
        this.limit = limit;
    }
}
