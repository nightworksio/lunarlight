// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-check messages --write`, and never by
// hand: a test fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/** The stream is one of events a server sends, in lines. */
export function streamLineTooLong(limit: number | bigint): said.Message {
    const given = [
        said.publicly('limit', said.whole(limit)),
    ];
    if (String(limit) === '1') {
        return new said.Message('sse.stream.line_too_long', 'the stream has a line longer than 1 byte', given);
    }
    return new said.Message('sse.stream.line_too_long', `the stream has a line longer than ${limit} bytes`, given);
}

/** The stream is one of events a server sends. */
export function streamEventTooLarge(limit: number | bigint): said.Message {
    const given = [
        said.publicly('limit', said.whole(limit)),
    ];
    if (String(limit) === '1') {
        return new said.Message('sse.stream.event_too_large', 'the stream has an event larger than 1 byte', given);
    }
    return new said.Message('sse.stream.event_too_large', `the stream has an event larger than ${limit} bytes`, given);
}

/** The stream is one of events a server sends, and what is held of it is what waits for the end of an event. */
export function streamHeldTooMuch(limit: number | bigint): said.Message {
    const given = [
        said.publicly('limit', said.whole(limit)),
    ];
    if (String(limit) === '1') {
        return new said.Message('sse.stream.held_too_much', 'the stream asks to hold more than 1 byte', given);
    }
    return new said.Message('sse.stream.held_too_much', `the stream asks to hold more than ${limit} bytes`, given);
}

/** The id is that of an event, by which a page says where in the stream it was. */
export function frameIdBreaksLine(): said.Message {
    return new said.Message('sse.frame.id_breaks_line', 'the id holds a line break');
}

/** The id is that of an event. NUL is the name of a character that shows as nothing. */
export function frameIdHoldsNull(): said.Message {
    return new said.Message('sse.frame.id_holds_null', 'the id holds NUL');
}

/** The id is that of the last event a program read, which it sends in a header, a line at the head of a request, to be sent those after it. */
export function frameIdUnsendable(): said.Message {
    return new said.Message('sse.frame.id_unsendable', 'the id cannot be sent back in a header');
}

/** The name is that of an event, which says what kind of one it is. */
export function frameNameBreaksLine(): said.Message {
    return new said.Message('sse.frame.name_breaks_line', 'the event name holds a line break');
}

/** The retry is how long a page is asked to wait before it comes back. */
export function frameRetryTooLong(): said.Message {
    return new said.Message('sse.frame.retry_too_long', 'the retry is longer than a reader takes');
}
