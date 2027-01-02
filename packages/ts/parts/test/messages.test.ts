// Each message this package says, its English, its id and what of it leaves as JSON: the text of a
// failure is held where it fails, and the id and the arguments are what a client reads instead.
import { Message } from '@nightworksio/lunarlight-said';
import { expect, test } from 'vitest';

import * as messages from '../src/messages.ts';

/** A message within another. */
const within = new Message('acme.within', 'within');

test.each([
    [messages.kindEmpty(), 'the list has nothing in it', 'parts.kind.empty', {}],
    [messages.kindTwice(), 'a key is in the list twice', 'parts.kind.twice', {}],
    [messages.kindMany(), 'the list has more rows than are held', 'parts.kind.many', {}],
    [
        messages.placed(within, 2),
        'within, at 2',
        'parts.placed',
        { what: { id: 'acme.within', arguments: {} }, place: 2 },
    ],
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});
