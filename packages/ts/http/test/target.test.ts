import { expect, test } from 'vitest';

import { QUERY_READINGS, Target, TargetError } from '../src/index.ts';

test('a target is kept as it arrived, and bound as the caller says', () => {
    expect(Target.read('/a?b=c').asStr()).toBe('/a?b=c');
    expect(() => Target.read('/abc', 3)).toThrow(new TargetError('too_long', 3));
    expect(() => Target.read('/é?a#b')).toThrow(new TargetError('not_origin', 5));
    expect(new TargetError('trimmed', 1).message).toBe(
        "a segment of the target's path ends in a dot or a space, encoded slashes included, at byte 1",
    );
});

test('what an encoded slash parts a segment into is held to the rules of a segment', () => {
    expect(Target.read('/Artists/AC%2FDC').segments()).toEqual(['Artists', 'AC/DC']);
    expect(() => Target.read('/public%2F..%2Fadmin')).toThrow(new TargetError('segment', 1));
    expect(() => Target.read('/a/b%2F')).toThrow(new TargetError('segment', 3));
    expect(() => Target.read('/b/a.%2Fc')).toThrow(new TargetError('trimmed', 3));
    expect(() => Target.read('/a%0D%0Ab')).toThrow(new TargetError('control', 2));
    expect(() => Target.read('/a%7F')).toThrow(new TargetError('control', 2));
    expect(Target.read('/a?b=%00').query()).toBe('b=%00');
});

/** The kind and the byte `raw` is refused for, or nothing where it is a target. */
function fault(raw: string): readonly [string, number] | undefined {
    try {
        Target.read(raw);
        return undefined;
    } catch (error) {
        return [(error as TargetError).kind, (error as TargetError).at];
    }
}

test('a fault says what is wrong in a sentence of its own', () => {
    const kinds = [
        'too_long',
        'not_origin',
        'segment',
        'character',
        'escape',
        'control',
        'needless_escape',
        'text',
        'encoded_name',
    ] as const;
    expect(kinds.map((kind) => new TargetError(kind, 0).message)).toEqual([
        'the target is longer than is read, at byte 0',
        'a target is a path from the root, without a fragment, at byte 0',
        "a target's path holds no dot segment, empty segment, `;` or encoded backslash, encoded slashes included, at byte 0",
        "a target holds only what a URL's path and query are made of, at byte 0",
        'a `%` is not followed by two hexadecimal digits, at byte 0',
        "a target's path escapes no control character, at byte 0",
        "a target's path escapes no unreserved character and no `%`, at byte 0",
        "a segment of the target's path decodes to no UTF-8, at byte 0",
        "a query parameter's name holds no escape, at byte 0",
    ]);
    expect(new TargetError('text', 0).name).toBe('TargetError');
});

test('a parameter with no name is one, and a `;` first in a segment is refused', () => {
    expect(Target.read('/a?=x').pairs()).toEqual([['', 'x']]);
    expect(fault('/;a')).toEqual(['segment', 1]);
    expect(fault('/a//b')).toEqual(['segment', 3]);
    expect(fault('/a/')).toBeUndefined();
});

test('a query read as it was written holds every seen byte of ASCII but a fragment', () => {
    expect([QUERY_READINGS, Object.isFrozen(QUERY_READINGS)]).toEqual([
        ['strict', 'as_written'],
        true,
    ]);
    const read = (raw: string): Target => Target.read(raw, Target.MOST_BYTES, 'as_written');
    for (let code = 0; code <= 0xff; code++) {
        const raw = `/a?b=${String.fromCodePoint(code)}`;
        if (code >= 0x21 && code <= 0x7e && code !== 0x23) {
            expect(read(raw).asStr()).toBe(raw);
        } else {
            const kind = code === 0x23 ? 'not_origin' : 'character';
            expect(() => read(raw)).toThrow(new TargetError(kind, 5));
        }
    }
    expect(read('/a?ids[]=1&p=100%').pairs()).toEqual([
        ['ids[]', '1'],
        ['p', '100%'],
    ]);
    expect(() => read('/a?100%')).toThrow(new TargetError('encoded_name', 3));
    expect(() => read('/a|b?c=d')).toThrow(new TargetError('character', 2));
    expect(() => read('/a%?c=d')).toThrow(new TargetError('escape', 2));
    expect(fault('/a?b=|')).toEqual(['character', 5]);
});

test('an escape is two hexadecimal digits, and the path’s alone are held to the path’s rules', () => {
    expect(fault('/a%20b?xy')).toBeUndefined();
    expect(fault('/a?b=%41%5c%01')).toBeUndefined();
    expect(fault('/a%4')).toEqual(['escape', 2]);
    expect(fault('/a%4?')).toEqual(['escape', 2]);
    expect(fault('/a?b%4')).toEqual(['escape', 4]);
    expect(fault('/a%41?%zz')).toEqual(['needless_escape', 2]);
});
