// Each message this package says, its English, its id and what of it leaves as JSON: the text of a
// failure is held where it fails, and the id and the arguments are what a client reads instead.
import { expect, test } from 'vitest';

import { NotMarked } from '../src/mark.ts';
import * as messages from '../src/messages.ts';

test.each([
    [
        messages.noName(),
        'a text is marked with a name, and this one is empty',
        'textmark.no_name',
        {},
    ],
    [messages.nameTooLong(3), 'a name is 3 bytes at most', 'textmark.name_too_long', { most: 3 }],
    [
        messages.partOutOfPlace(),
        'the parts to mark are in order, within the text and between its characters',
        'textmark.part_out_of_place',
        {},
    ],
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});

test('an error carries the id and the arguments of what it says', () => {
    expect(JSON.stringify(new NotMarked('part_out_of_place').said)).toBe(
        '{"id":"textmark.part_out_of_place","arguments":{}}',
    );
});
