// Each message this package says, its English, its id and what of it leaves as JSON: the text of a
// failure is held where it fails, and the id and the arguments are what a client reads instead.
import { expect, test } from 'vitest';

import * as messages from '../src/messages.ts';

test.each([
    [messages.kindEnd(), 'the text ends before the value does', 'json.kind.end', {}],
    [
        messages.kindUnexpected(),
        'a character stands where JSON allows none',
        'json.kind.unexpected',
        {},
    ],
    [messages.kindNumber(), 'a number is not written as JSON writes one', 'json.kind.number', {}],
    [
        messages.kindEscape(),
        'a string holds a backslash that starts no escape',
        'json.kind.escape',
        {},
    ],
    [messages.kindSurrogate(), 'an escape names half of a character', 'json.kind.surrogate', {}],
    [
        messages.kindControl(),
        'a string holds a control character unescaped',
        'json.kind.control',
        {},
    ],
    [messages.kindTrailing(), 'something follows the value', 'json.kind.trailing', {}],
    [
        messages.kindTooLarge(1),
        'the text is longer than 1 byte',
        'json.kind.too_large',
        { limit: 1 },
    ],
    [
        messages.kindTooLarge(2),
        'the text is longer than 2 bytes',
        'json.kind.too_large',
        { limit: 2 },
    ],
    [messages.kindTooDeep(2), 'the text nests deeper than 2', 'json.kind.too_deep', { limit: 2 }],
    [
        messages.kindTooWide(16),
        'an indent is wider than 16 spaces',
        'json.kind.too_wide',
        { limit: 16 },
    ],
    [messages.kindNoPath(), 'the path names no value', 'json.kind.no_path', {}],
    [
        messages.kindMismatch(),
        'the path steps into a value of another kind',
        'json.kind.mismatch',
        {},
    ],
    [messages.kindKeyExists(), 'the object has that key already', 'json.kind.key_exists', {}],
    [
        messages.kindDuplicateKey(),
        'the object has that key more than once',
        'json.kind.duplicate_key',
        {},
    ],
    [
        messages.kindSpelling(),
        'the new value is not spelled as JSON spells one',
        'json.kind.spelling',
        {},
    ],
    [messages.kindRange(), 'a replacement does not fit the text', 'json.kind.range', {}],
    [messages.kindRepeated(), 'an object has a key more than once', 'json.kind.repeated', {}],
    [messages.kindOverflow(), 'a number is past the largest double', 'json.kind.overflow', {}],
    [
        messages.kindInexact(),
        'an integer reads as a double written otherwise',
        'json.kind.inexact',
        {},
    ],
    [messages.kindNotAnObject(), 'the value is no object', 'json.kind.not_an_object', {}],
    [messages.pointerTooLong(), 'the pointer is longer than is read', 'json.pointer.too_long', {}],
    [messages.pointerTooDeep(), 'the pointer is deeper than is read', 'json.pointer.too_deep', {}],
    [messages.pointerRooted(), 'a pointer is empty or starts with `/`', 'json.pointer.rooted', {}],
    [
        messages.pointerEscape(),
        'a `~` in a pointer is written `~0`, and a `/` in a token `~1`',
        'json.pointer.escape',
        {},
    ],
    [
        messages.placedPointer(messages.pointerRooted(), 3),
        'a pointer is empty or starts with `/`, at byte 3',
        'json.placed.pointer',
        { fault: { id: 'json.pointer.rooted', arguments: {} }, at: 3 },
    ],
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});
