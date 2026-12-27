// The rule of a header, which `http` answers `vectors/http/` through: these hold it where no error of
// a package's own is made of it.
import { expect, test } from 'vitest';

import { headerFault, receivedHeaderFault } from '../src/index.ts';

test('a header that can be written has no fault, sent or received', () => {
    for (const [name, value] of [
        ['X-Note', 'a b\tc'],
        ["!#$%&'*+-.^_`|~09azAZ", '~'],
        ['a', ''],
    ] as const) {
        expect(headerFault(name, value), value).toBeUndefined();
        expect(receivedHeaderFault(name, value), value).toBeUndefined();
    }
});

test('a fault is named with the byte it is at, the name first', () => {
    for (const [name, value, kind, at] of [
        ['', 'a\n', 'name', 0],
        ['X Note', 'a\n', 'name', 1],
        ['Not\u{e9}', 'a', 'name', 3],
        ['X', ' a', 'value', 0],
        ['X', '\ta', 'value', 0],
        ['X', 'a\r\nb', 'value', 1],
        ['X', 'a\0', 'value', 1],
        ['X', 'a\x7f', 'value', 1],
        ['X', 'ab ', 'value', 2],
        ['X', 'ab\t', 'value', 2],
    ] as const) {
        expect(headerFault(name, value), `${name}: ${value}`).toEqual({ kind, at });
        expect(receivedHeaderFault(name, value), `${name}: ${value}`).toEqual({ kind, at });
    }
});

test('a character past ASCII is received and not sent, and its place is counted in bytes', () => {
    expect(headerFault('X', 'a\u{e9}')).toEqual({ kind: 'value', at: 1 });
    expect(receivedHeaderFault('X', 'a\u{e9}')).toBeUndefined();
    expect(receivedHeaderFault('X', '\u{e9}\u{1d11e}\n')).toEqual({ kind: 'value', at: 6 });
});
