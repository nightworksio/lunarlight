// Each message this package says, its English, its id and what of it leaves as JSON: the text of a
// failure is held where it fails, and the id and the arguments are what a client reads instead.
import { Message } from '@nightworksio/lunarlight-said';
import { expect, test } from 'vitest';

import * as messages from '../src/messages.ts';

/** A message within another. */
const within = new Message('acme.within', 'within');

test.each([
    [messages.kindJson(), 'the text is not JSON within the limits', 'schema.kind.json', {}],
    [messages.kindUntaken(), 'the keyword is not one this reader takes', 'schema.kind.untaken', {}],
    [
        messages.kindDialect(),
        'the schema is of another dialect than 2020-12',
        'schema.kind.dialect',
        {},
    ],
    [messages.kindInvalid(), 'the keyword holds what it does not take', 'schema.kind.invalid', {}],
    [messages.kindPattern(), 'the pattern is not one this reader takes', 'schema.kind.pattern', {}],
    [
        messages.kindRemote(),
        'the reference names a document that was not handed over',
        'schema.kind.remote',
        {},
    ],
    [
        messages.kindUnresolved(),
        'the reference names no schema of its document',
        'schema.kind.unresolved',
        {},
    ],
    [messages.kindDuplicate(), 'the name is given twice', 'schema.kind.duplicate', {}],
    [
        messages.kindCycle(),
        'the schema reaches itself without reading into the value',
        'schema.kind.cycle',
        {},
    ],
    [
        messages.kindTooLarge(),
        'the schema is larger than the limits take',
        'schema.kind.too_large',
        {},
    ],
    [
        messages.kindTooDeep(),
        'the check nests deeper than the limits take',
        'schema.kind.too_deep',
        {},
    ],
    [
        messages.kindTooMuch(),
        'the check does more work than the limits take',
        'schema.kind.too_much',
        {},
    ],
    [
        messages.kindUnmodelled(),
        'the schema has no place in a model of types',
        'schema.kind.unmodelled',
        {},
    ],
    [
        messages.placeSchema(within, 'd1', 'a1'),
        'within, in "d1" at "a1"',
        'schema.place.schema',
        { what: { id: 'acme.within', arguments: {} }, document: null, at: null },
    ],
    [
        messages.placeKeyword(within, 'k1', 'd1', 'a1'),
        'within: `k1`, in "d1" at "a1"',
        'schema.place.keyword',
        { what: { id: 'acme.within', arguments: {} }, keyword: null, document: null, at: null },
    ],
    [
        messages.placeSchemaByte(within, 'd1', 2),
        'within, in "d1" at byte 2',
        'schema.place.schema_byte',
        { what: { id: 'acme.within', arguments: {} }, document: null, byte: 2 },
    ],
    [
        messages.placeValueByte(within, 2),
        'within, in the value checked at byte 2',
        'schema.place.value_byte',
        { what: { id: 'acme.within', arguments: {} }, byte: 2 },
    ],
    [
        messages.placeValue(within),
        'within, in the value checked',
        'schema.place.value',
        { what: { id: 'acme.within', arguments: {} } },
    ],
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});
