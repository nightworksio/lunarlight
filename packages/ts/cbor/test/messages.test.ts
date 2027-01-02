// Each message this package says, its English, its id and what of it leaves as JSON: the text of a
// failure is held where it fails, and the id and the arguments are what a client reads instead.
import type * as said from '@nightworksio/lunarlight-said';
import { expect, test } from 'vitest';

import { CborError } from '../src/error.ts';
import * as messages from '../src/messages.ts';

test.each([
    [messages.tooLong(), 'the CBOR is longer than is read', 'cbor.too_long', {}],
    [messages.truncated(), 'the CBOR ends inside an item', 'cbor.truncated', {}],
    [
        messages.reserved(),
        "a head's additional information is one RFC 8949 reserves",
        'cbor.reserved',
        {},
    ],
    [messages.indefinite(), "an item's length is not given before it", 'cbor.indefinite', {}],
    [
        messages.notMinimal(),
        "a head's number is not written in its fewest bytes",
        'cbor.not_minimal',
        {},
    ],
    [messages.tag(), 'an item is tagged', 'cbor.tag', {}],
    [messages.float(), 'an item is a floating-point number', 'cbor.float', {}],
    [
        messages.simple(),
        'an item is a simple value other than false, true and null',
        'cbor.simple',
        {},
    ],
    [messages.utf8(), 'a text is not UTF-8', 'cbor.utf8', {}],
    [messages.depth(), 'a map or an array is nested deeper than is read', 'cbor.depth', {}],
    [messages.items(), 'the CBOR holds more items than are read', 'cbor.items', {}],
    [messages.unsorted(), "a map's key is written before the key it follows", 'cbor.unsorted', {}],
    [messages.duplicateKey(), "a map's key is written twice", 'cbor.duplicate_key', {}],
    [messages.trailing(), 'something follows the item', 'cbor.trailing', {}],
    ...[
        ['bytes', messages.partBytes, 'byte'] as const,
        ['levels', messages.partLevels, 'level'] as const,
        ['items', messages.partItems, 'item'] as const,
    ].flatMap(([name, part, one]) =>
        [1, 2].map((most): [said.Message, string, string, unknown] => [
            part(messages.depth(), most),
            `a map or an array is nested deeper than is read, which is ${most} ${most === 1 ? one : `${one}s`}`,
            `cbor.part.${name}`,
            { what: { id: 'cbor.depth', arguments: {} }, most },
        ]),
    ),
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});

test('an error carries the id and the arguments of what it says', () => {
    expect(JSON.stringify(new CborError('unsorted', 3).said)).toBe(
        '{"id":"said.joined.at_byte","arguments":{"what":{"id":"cbor.unsorted","arguments":{}},"at":3}}',
    );
});
