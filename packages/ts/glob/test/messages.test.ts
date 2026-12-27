// Each message this package says, its English, its id and what of it leaves as JSON: the text of a
// failure is held where it fails, and the id and the arguments are what a client reads instead.
import { expect, test } from 'vitest';

import * as messages from '../src/messages.ts';

test.each([
    [
        messages.kindTooLong(1, 1),
        'the glob is 1 byte long, and at most 1 is read',
        'glob.kind.too_long',
        { length: 1, most: 1 },
    ],
    [
        messages.kindTooLong(1, 3),
        'the glob is 1 byte long, and at most 3 are read',
        'glob.kind.too_long',
        { length: 1, most: 3 },
    ],
    [
        messages.kindTooLong(2, 1),
        'the glob is 2 bytes long, and at most 1 is read',
        'glob.kind.too_long',
        { length: 2, most: 1 },
    ],
    [
        messages.kindTooLong(2, 3),
        'the glob is 2 bytes long, and at most 3 are read',
        'glob.kind.too_long',
        { length: 2, most: 3 },
    ],
    [
        messages.kindAbsolute(),
        'it starts at the root of a file system, not below it',
        'glob.kind.absolute',
        {},
    ],
    [
        messages.kindParent(),
        'a segment of it is `..`, which climbs out of its root',
        'glob.kind.parent',
        {},
    ],
    [
        messages.kindBackslash(),
        'it holds a `\\`, which one file system reads as a separator and another does not',
        'glob.kind.backslash',
        {},
    ],
    [
        messages.kindUnclosed(),
        'a class of it opens with `[` and never closes',
        'glob.kind.unclosed',
        {},
    ],
    [
        messages.kindBackward(),
        'a range of a class of it ends below where it starts, and holds nothing',
        'glob.kind.backward',
        {},
    ],
    [
        messages.kindUnknownForm(2),
        'a slot of it at byte 2 is written with a form other than `word`',
        'glob.kind.unknown_form',
        { at: 2 },
    ],
    [
        messages.kindUnfilled(),
        'a `?`, a class or a word of the glob has no text to be written back with',
        'glob.kind.unfilled',
        {},
    ],
    [
        messages.kindSlash(),
        'a text given a wildcard within a segment holds a `/`',
        'glob.kind.slash',
        {},
    ],
    [
        messages.kindSlotTooLong(1, 3),
        'a text given a slot is 1 byte long, and a slot takes at most 3',
        'glob.kind.slot_too_long',
        { length: 1, most: 3 },
    ],
    [
        messages.kindSlotTooLong(2, 3),
        'a text given a slot is 2 bytes long, and a slot takes at most 3',
        'glob.kind.slot_too_long',
        { length: 2, most: 3 },
    ],
    [
        messages.kindUntaken(),
        'a text given a wildcard of the glob is not one it takes',
        'glob.kind.untaken',
        {},
    ],
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});
