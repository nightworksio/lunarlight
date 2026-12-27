// Each message this package says, its English, its id and what of it leaves as JSON: the text of a
// failure is held where it fails, and the id and the arguments are what a client reads instead.
import { expect, test } from 'vitest';

import * as messages from '../src/messages.ts';

test.each([
    [
        messages.memberName(),
        'the name of an extension member is not a letter and then letters, digits and `_`',
        'problem.member.name',
        {},
    ],
    [
        messages.memberReserved(),
        'the name of an extension member is one the document writes itself',
        'problem.member.reserved',
        {},
    ],
    [
        messages.memberRepeated(),
        'the problem has an extension member of the name already',
        'problem.member.repeated',
        {},
    ],
    [
        messages.memberTooMany(),
        'the problem has as many extension members as it holds',
        'problem.member.too_many',
        {},
    ],
    [
        messages.memberTooLong(),
        'the value of an extension member is longer than one holds',
        'problem.member.too_long',
        {},
    ],
    [
        messages.memberTooDeep(),
        'the value of an extension member nests deeper than one holds',
        'problem.member.too_deep',
        {},
    ],
    [
        messages.memberJson(),
        'the value of an extension member is not one JSON value',
        'problem.member.json',
        {},
    ],
    [messages.foldedTimes(1), 'this happened 1 time', 'problem.folded.times', { times: 1 }],
    [messages.foldedTimes(2), 'this happened 2 times', 'problem.folded.times', { times: 2 }],
    [
        messages.triedStillFailing(2),
        'still failing after 2 attempts',
        'problem.tried.still_failing',
        { attempts: 2 },
    ],
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});
