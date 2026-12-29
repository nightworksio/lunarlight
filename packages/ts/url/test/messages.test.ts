// Each message this package says, its English, its id and what of it leaves as JSON: the text of a
// failure is held where it fails, and the id and the arguments are what a client reads instead.
import { expect, test } from 'vitest';

import * as messages from '../src/messages.ts';

test.each([
    [messages.kindTooLong(), 'the text is too long to be read as a URL', 'url.kind.too_long', {}],
    [messages.platformInvalid(), 'the text is no URL', 'url.platform.invalid', {}],
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});
