// Each message this package says, its English, its id and what of it leaves as JSON.
import { Message } from '@nightworksio/lunarlight-said';
import { expect, test } from 'vitest';

import * as messages from '../src/messages.ts';

/** A message within another, and what it leaves as. */
const within = new Message('acme.within', 'within');
const WITHIN = { id: 'acme.within', arguments: {} };

test.each([
    [messages.reasonUnanswered(), 'nothing answered', 'forge.reason.unanswered', {}],
    [
        messages.annotatedRefused(within, 8),
        'within, after 8 annotations were sent',
        'forge.annotated.refused',
        { error: WITHIN, sent: 8 },
    ],
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});
