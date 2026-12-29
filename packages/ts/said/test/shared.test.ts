// What several packages say alike, said by this package once: each message's English, its id and
// what of it leaves as JSON, as the Rust crate says them.
import { expect, test } from 'vitest';

import { Message, explained, joined, refused } from '../src/index.ts';

const what = new Message('acme.shut', 'it is shut');
const reason = new Message('acme.late', 'it is late');
const shut = { id: 'acme.shut', arguments: {} };

test.each([
    [
        joined.because(what, reason),
        'it is shut: it is late',
        'said.joined.because',
        { what: shut, reason: { id: 'acme.late', arguments: {} } },
    ],
    [
        joined.becauseWithheld(what, reason),
        'it is shut: it is late',
        'said.joined.because_withheld',
        { what: shut, reason: null },
    ],
    [
        joined.becauseWords(what, 'it is late'),
        'it is shut: it is late',
        'said.joined.because_words',
        { what: shut, reason: null },
    ],
    [joined.atByte(what, 7), 'it is shut, at byte 7', 'said.joined.at_byte', { what: shut, at: 7 }],
    [
        joined.atLine(3, 12, what),
        'line 3, column 12: it is shut',
        'said.joined.at_line',
        { line: 3, column: 12, what: shut },
    ],
    [
        refused.fileTooLong(1),
        'the file is longer than 1 byte',
        'said.refused.file_too_long',
        { limit: 1 },
    ],
    [
        refused.fileTooLong(2n),
        'the file is longer than 2 bytes',
        'said.refused.file_too_long',
        { limit: 2 },
    ],
    [
        refused.textTooLong(1),
        'the text is longer than 1 byte',
        'said.refused.text_too_long',
        { limit: 1 },
    ],
    [
        refused.textTooLong(2),
        'the text is longer than 2 bytes',
        'said.refused.text_too_long',
        { limit: 2 },
    ],
    [refused.fileTooLarge(), 'the file is larger than is read', 'said.refused.file_too_large', {}],
    [refused.tooDeep(64), 'the text nests deeper than 64', 'said.refused.too_deep', { limit: 64 }],
    [refused.notUtf8(), 'the text is not UTF-8', 'said.refused.not_utf8', {}],
    [refused.unrandom(), 'no random bytes could be drawn', 'said.refused.unrandom', {}],
    [
        refused.unrandomBecause(reason),
        'no random bytes could be drawn: it is late',
        'said.unrandom.because',
        { reason: null },
    ],
    [
        refused.unrandomThrown('it is late'),
        'no random bytes could be drawn: it is late',
        'said.unrandom.thrown',
        { reason: null },
    ],
    [refused.hostUnrandom(), 'the host gave no random bytes', 'said.refused.host_unrandom', {}],
    [explained.unrandom(), 'No random bytes could be drawn.', 'said.explained.unrandom', {}],
])('%s', (message, english, id, args) => {
    expect(message.english).toBe(english);
    expect(String(message)).toBe(english);
    expect(JSON.parse(JSON.stringify(message.said))).toEqual({ id, arguments: args });
});
