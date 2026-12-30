// Each message this package says, its English, its id and what of it leaves as JSON: the text of a
// failure is held where it fails, and the id and the arguments are what a client reads instead.
import { expect, test } from 'vitest';

import * as messages from '../src/messages.ts';

test.each([
    [messages.kindSyntax(), 'the markup is not written as XML writes it', 'xml.kind.syntax', {}],
    [
        messages.kindTooDeep(1),
        'elements are nested deeper than 1',
        'xml.kind.too_deep',
        { limit: 1 },
    ],
    [
        messages.kindTooDeep(512n),
        'elements are nested deeper than 512',
        'xml.kind.too_deep',
        { limit: 512 },
    ],
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});
