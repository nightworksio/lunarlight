// Each rule of a name as it is said, its English and its id: what a client reads instead of the words.
import { expect, test } from 'vitest';

import * as messages from '../src/messages.ts';

test.each([
    [
        messages.nameDisallowed(),
        'a label holds a character no label may hold',
        'idna.name.disallowed',
        {},
    ],
    [
        messages.namePunycode(),
        'a label that starts with xn-- writes no label in Punycode',
        'idna.name.punycode',
        {},
    ],
    [
        messages.nameHyphen(),
        "a label's hyphens are where no label holds them",
        'idna.name.hyphen',
        {},
    ],
    [messages.nameMark(), 'a label begins with a combining mark', 'idna.name.mark', {}],
    [
        messages.nameNormalization(),
        'a label is not in Normalization Form C',
        'idna.name.normalization',
        {},
    ],
    [messages.nameJoiner(), 'a joiner is where its rule does not take it', 'idna.name.joiner', {}],
    [
        messages.nameBidi(),
        'a label of a name written right to left breaks the Bidi rule',
        'idna.name.bidi',
        {},
    ],
    [messages.nameStd3(), 'a label holds ASCII that STD3 does not take', 'idna.name.std3', {}],
    [
        messages.nameLength(),
        'the name or a label is longer or shorter than DNS takes',
        'idna.name.length',
        {},
    ],
    [
        messages.nameTooLong(),
        'a label holds more characters than are read',
        'idna.name.too_long',
        {},
    ],
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});
