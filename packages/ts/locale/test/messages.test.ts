// Each message this package says, its English, its id and what of it leaves as JSON: the text of a
// failure is held where it fails, and the id and the arguments are what a client reads instead.
import { expect, test } from 'vitest';

import * as messages from '../src/messages.ts';

test.each([
    [
        messages.tagTooLong(2),
        'the language tag is longer than 2 bytes',
        'locale.tag.too_long',
        { most: 2 },
    ],
    [messages.tagNotUtf8(), 'the language tag is not UTF-8', 'locale.tag.not_utf8', {}],
    [
        messages.tagMalformed('s1'),
        '"s1" cannot be where it is in a language tag',
        'locale.tag.malformed',
        { subtag: null },
    ],
    [
        messages.tagRepeated('s1'),
        '"s1" is in the language tag twice',
        'locale.tag.repeated',
        { subtag: null },
    ],
    [
        messages.tagUnregistered('s1'),
        '"s1" is not in the registry of language subtags',
        'locale.tag.unregistered',
        { subtag: null },
    ],
    [
        messages.tagUnspellable('p1'),
        '"p1" cannot be said both in a language tag and in that spelling',
        'locale.tag.unspellable',
        { part: null },
    ],
    [
        messages.tagNoLikelySubtags('l1'),
        'no script or region is known to be likely for "l1"',
        'locale.tag.no_likely_subtags',
        { language: null },
    ],
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});
