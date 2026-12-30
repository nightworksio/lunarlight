// Each message this package says, its English, its id and what of it leaves as JSON: the text of a
// failure is held where it fails, and the id and the arguments are what a client reads instead.
import { Message } from '@nightworksio/lunarlight-said';
import { expect, test } from 'vitest';

import * as messages from '../src/messages.ts';

/** A message within another. */
const within = new Message('acme.within', 'within');

test.each([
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
        messages.kindTooLarge(2),
        'the schema or the text is past its limit of 2',
        'schema.kind.too_large',
        { limit: 2 },
    ],
    [
        messages.kindTooDeep(3),
        'the schema or the text nests past its limit of 3',
        'schema.kind.too_deep',
        { limit: 3 },
    ],
    [
        messages.kindTooMuch(4),
        'the check does more work than its limit of 4',
        'schema.kind.too_much',
        { limit: 4 },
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
        messages.placeSchemaByte(within, 'd1', 3, 2),
        'within, in "d1" on line 3 at byte 2',
        'schema.place.schema_byte',
        { what: { id: 'acme.within', arguments: {} }, document: null, line: 3, byte: 2 },
    ],
    [
        messages.placeValueByte(within, 3, 2),
        'within, in the value checked on line 3 at byte 2',
        'schema.place.value_byte',
        { what: { id: 'acme.within', arguments: {} }, line: 3, byte: 2 },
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
