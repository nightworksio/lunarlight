// Each message this package says, its English, its id and what of it leaves as JSON: the text of a
// failure is held where it fails, and the id and the arguments are what a client reads instead.
import { Message } from '@nightworksio/lunarlight-said';
import { expect, test } from 'vitest';

import * as messages from '../src/messages.ts';

/** A message within another. */
const within = new Message('acme.within', 'within');

test.each([
    [
        messages.durationSyntax(),
        'the text is not written as ISO 8601 writes a duration',
        'jsonld.duration.syntax',
        {},
    ],
    [
        messages.durationCalendar(),
        'the duration counts years or months, which have no one length',
        'jsonld.duration.calendar',
        {},
    ],
    [
        messages.durationTooLong(),
        'the duration is longer than is read',
        'jsonld.duration.too_long',
        {},
    ],
    [
        messages.stopTooLarge(1),
        'the page is larger than 1 byte',
        'jsonld.stop.too_large',
        { limit: 1 },
    ],
    [
        messages.stopTooLarge(2),
        'the page is larger than 2 bytes',
        'jsonld.stop.too_large',
        { limit: 2 },
    ],
    [
        messages.stopTooDeep(2),
        'the page nests its elements deeper than 2',
        'jsonld.stop.too_deep',
        { limit: 2 },
    ],
    [messages.stopSyntax(), 'the page ends inside a tag', 'jsonld.stop.syntax', {}],
    [
        messages.atByte(within, 2),
        'within, at byte 2',
        'jsonld.at.byte',
        { what: { id: 'acme.within', arguments: {} }, byte: 2 },
    ],
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});
