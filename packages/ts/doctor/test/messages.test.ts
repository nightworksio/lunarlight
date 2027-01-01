// Each message this package says, its English, its id and what of it leaves as JSON.
import { Message } from '@nightworksio/lunarlight-said';
import { expect, test } from 'vitest';

import * as messages from '../src/messages.ts';

/** A message within another, and what it leaves as. */
const within = new Message('acme.within', 'within');
const WITHIN = { id: 'acme.within', arguments: {} };

test.each([
    [
        messages.counted('x-name', 8, 9, 10, 11),
        'x-name: 8 failed, 9 warned, 10 ok, 11 skipped',
        'doctor.counted',
        { name: 'x-name', failed: 8, warned: 9, ok: 10, skipped: 11 },
    ],
    [
        messages.tally(7, 8, 9, 10),
        '7 failed, 8 warned, 9 ok, 10 skipped',
        'doctor.tally',
        { failed: 7, warned: 8, ok: 9, skipped: 10 },
    ],
    [
        messages.leftOut(7, 8, 9),
        'Left out to fit in 7 bytes: 8 of 9 checks.',
        'doctor.left_out',
        { limit: 7, left: 8, total: 9 },
    ],
    [
        messages.lateWhat(7),
        'The check gave no answer within 7 ms.',
        'doctor.late.what',
        { millis: 7 },
    ],
    [
        messages.lateMeans(),
        'What it looks at may wait on a service that does not answer, so what it would have found is not known.',
        'doctor.late.means',
        {},
    ],
    [
        messages.lateTodo(),
        'Find out what it waits on, or give it more time.',
        'doctor.late.todo',
        {},
    ],
    [messages.fieldWhat(), 'what', 'doctor.field.what', {}],
    [messages.fieldMeans(), 'means', 'doctor.field.means', {}],
    [messages.fieldTodo(), 'todo', 'doctor.field.todo', {}],
    [messages.fieldAt(), 'at', 'doctor.field.at', {}],
    [messages.fieldId(), 'id', 'doctor.field.id', {}],
    [messages.fieldEvidence(), 'evidence', 'doctor.field.evidence', {}],
    [
        messages.root(),
        'The root of what the doctor looks at, which every file is written from.',
        'doctor.root',
        {},
    ],
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});
