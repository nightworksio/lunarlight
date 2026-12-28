// Each message this package says, its English, its id and what of it leaves as JSON: the text of a
// failure is held where it fails, and the id and the arguments are what a client reads instead.
import { Message } from '@nightworksio/lunarlight-said';
import { expect, test } from 'vitest';

import { MergeError } from '../src/error.ts';
import * as messages from '../src/messages.ts';

/** A message within another. */
const within = new Message('acme.within', 'within');

test.each([
    [
        messages.kindTooManyLines(),
        'a text has more lines than are merged',
        'merge.kind.too_many_lines',
        {},
    ],
    [
        messages.kindTooManyEdits(),
        'a side differs from the base by more lines than are merged',
        'merge.kind.too_many_edits',
        {},
    ],
    [
        messages.partOf('n-version', within, 1),
        'n-version: within, which is 1 line',
        'merge.part.of',
        { version: 'n-version', what: { id: 'acme.within', arguments: {} }, most: 1 },
    ],
    [
        messages.partOf('n-version', within, 2),
        'n-version: within, which is 2 lines',
        'merge.part.of',
        { version: 'n-version', what: { id: 'acme.within', arguments: {} }, most: 2 },
    ],
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});

test('an error carries the id and the arguments of what it says', () => {
    expect(JSON.stringify(new MergeError('too_many_lines', 'base', 3).said)).toBe(
        '{"id":"merge.part.of","arguments":{"version":"base","what":{"id":"merge.kind.too_many_lines","arguments":{}},"most":3}}',
    );
});
