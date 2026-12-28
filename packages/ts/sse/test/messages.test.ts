// Each message this package says, its English, its id and what of it leaves as JSON: the text of a
// failure is held where it fails, and the id and the arguments are what a client reads instead.
import { expect, test } from 'vitest';

import { SseError } from '../src/error.ts';
import * as messages from '../src/messages.ts';

test.each([
    [
        messages.streamLineTooLong(1),
        'the stream has a line longer than 1 byte',
        'sse.stream.line_too_long',
        { limit: 1 },
    ],
    [
        messages.streamLineTooLong(2),
        'the stream has a line longer than 2 bytes',
        'sse.stream.line_too_long',
        { limit: 2 },
    ],
    [
        messages.streamEventTooLarge(1),
        'the stream has an event larger than 1 byte',
        'sse.stream.event_too_large',
        { limit: 1 },
    ],
    [
        messages.streamEventTooLarge(2),
        'the stream has an event larger than 2 bytes',
        'sse.stream.event_too_large',
        { limit: 2 },
    ],
    [
        messages.streamHeldTooMuch(1),
        'the stream asks to hold more than 1 byte',
        'sse.stream.held_too_much',
        { limit: 1 },
    ],
    [
        messages.streamHeldTooMuch(2),
        'the stream asks to hold more than 2 bytes',
        'sse.stream.held_too_much',
        { limit: 2 },
    ],
    [messages.frameIdBreaksLine(), 'the id holds a line break', 'sse.frame.id_breaks_line', {}],
    [messages.frameIdHoldsNull(), 'the id holds NUL', 'sse.frame.id_holds_null', {}],
    [
        messages.frameIdUnsendable(),
        'the id cannot be sent back in a header',
        'sse.frame.id_unsendable',
        {},
    ],
    [
        messages.frameNameBreaksLine(),
        'the event name holds a line break',
        'sse.frame.name_breaks_line',
        {},
    ],
    [
        messages.frameRetryTooLong(),
        'the retry is longer than a reader takes',
        'sse.frame.retry_too_long',
        {},
    ],
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});

test('an error carries the id and the arguments of what it says', () => {
    expect(JSON.stringify(new SseError('id_holds_null').said)).toBe(
        '{"id":"sse.frame.id_holds_null","arguments":{}}',
    );
});
