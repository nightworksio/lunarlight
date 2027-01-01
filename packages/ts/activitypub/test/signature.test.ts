// Each message about a signature RFC 9421 writes, its English, its id and what of it leaves as JSON.
import { expect, test } from 'vitest';

import * as signature from '../src/signature.ts';

test.each([
    [
        signature.baseMissing('x-part'),
        'the message has no x-part, which the signature covers',
        'signature.base.missing',
        { component: null },
    ],
    [
        signature.baseBroken('x-part'),
        "the message's x-part holds a line break, so it cannot be signed",
        'signature.base.broken',
        { component: null },
    ],
    [
        signature.baseNotADictionary('x-part'),
        "the message's x-part is not a dictionary",
        'signature.base.not_a_dictionary',
        { component: null },
    ],
    [
        signature.baseRepeated('x-part'),
        'the signature covers x-part twice',
        'signature.base.repeated',
        { component: null },
    ],
    [
        signature.baseUnwritable(),
        'a parameter cannot be written in a structured field',
        'signature.base.unwritable',
        {},
    ],
    [
        signature.shownUnsigned(),
        'the message carries no such signature',
        'signature.shown.unsigned',
        {},
    ],
    [
        signature.shownTooLong('x-field', 1),
        'the x-field field holds more than the 1 byte read',
        'signature.shown.too_long',
        { field: 'x-field', most: 1 },
    ],
    [
        signature.shownTooLong('x-field', 2),
        'the x-field field holds more than the 2 bytes read',
        'signature.shown.too_long',
        { field: 'x-field', most: 2 },
    ],
    [
        signature.shownMalformed('x-field'),
        'the x-field field is not a dictionary',
        'signature.shown.malformed',
        { field: 'x-field' },
    ],
    [
        signature.shownComponent(),
        'the signature covers a component that is not derived',
        'signature.shown.component',
        {},
    ],
    [
        signature.shownParameter(),
        'a parameter of the signature is not of its type',
        'signature.shown.parameter',
        {},
    ],
    [
        signature.shownNoSignature(),
        'no signature travels under its label',
        'signature.shown.no_signature',
        {},
    ],
    [
        signature.shownUndated(),
        'the signature does not say when it was made',
        'signature.shown.undated',
        {},
    ],
    [
        signature.shownUnexpiring(),
        'the signature does not say when it expires',
        'signature.shown.unexpiring',
        {},
    ],
    [
        signature.shownLasting(),
        'the signature lasts longer than allowed',
        'signature.shown.lasting',
        {},
    ],
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});
