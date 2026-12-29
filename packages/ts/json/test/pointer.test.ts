import { inspect } from 'node:util';

import { joined } from '@nightworksio/lunarlight-said';
import { expect, test } from 'vitest';

import { Limits, Pointer, PointerError, parse, pointed, pointerOf } from '../src/index.ts';
import * as messages from '../src/messages.ts';

test('every value has the pointer that names it', () => {
    const document = parse('{"a/b": [1, {"~": null}], "": true}');
    for (const node of document.values) {
        const pointer = pointerOf(node);
        expect(pointed(document, pointer)).toBe(node);
        expect(Pointer.parse(pointer.toString()).tokens()).toEqual(pointer.tokens());
    }
    expect(pointerOf(document.root()).isRoot()).toBe(true);
    expect(Pointer.root().child('a/b').child('1').child('~').toString()).toBe('/a~1b/1/~0');
    expect(pointed(document, Pointer.parse('/a~1b/0/x'))).toBeUndefined();
    expect(pointed(document, Pointer.parse('/nope/x'))).toBeUndefined();
    expect(pointed(document, Pointer.parse('/a~1b/9/x'))).toBeUndefined();
    expect(pointed(document, Pointer.parse('/a~1b/01'))).toBeUndefined();
    expect(Pointer.parse('/ab', new Limits().bytes(3)).toString()).toBe('/ab');
    expect(() => Pointer.parse('/ab', new Limits().bytes(2))).toThrow(
        new PointerError('too_long', 2),
    );
});

test('an error says where and never what, and the pointer shows its tokens by their count', () => {
    expect(() => Pointer.parse('/token~s3cr3t')).toThrow(new PointerError('escape', 6));
    expect(new PointerError('escape', 6).message).not.toContain('s3cr3t');
    const pointer = Pointer.parse('/s3cr3t/b');
    expect(JSON.stringify(pointer)).toBe('{"tokens":2}');
    expect(inspect(pointer, { customInspect: false })).not.toContain('s3cr3t');
});

test('a refusal is named and says why in the words every language says it in', () => {
    const says = (text: string): [string, string] => {
        try {
            Pointer.parse(text, new Limits().bytes(8).depth(1));
        } catch (wrong) {
            return [(wrong as PointerError).name, (wrong as PointerError).message];
        }
        throw new Error(`${text} was read`);
    };
    expect(says('/abcdefgh')).toEqual([
        'PointerError',
        'the pointer is longer than is read, at byte 8',
    ]);
    expect(says('/a/b')).toEqual(['PointerError', 'the pointer is deeper than is read, at byte 2']);
    expect(says('a')).toEqual(['PointerError', 'a pointer is empty or starts with `/`, at byte 0']);
    expect(says('/~2')).toEqual([
        'PointerError',
        'a `~` in a pointer is written `~0`, and a `/` in a token `~1`, at byte 1',
    ]);
});

test('a refusal says in no language what it says in English', () => {
    for (const [kind, fault] of [
        ['too_long', messages.pointerTooLong()],
        ['too_deep', messages.pointerTooDeep()],
        ['rooted', messages.pointerRooted()],
        ['escape', messages.pointerEscape()],
    ] as const) {
        const refused = new PointerError(kind, 7);
        const placed = joined.atByte(fault, 7);
        expect(refused.message).toBe(placed.english);
        expect(JSON.stringify(refused.said)).toBe(JSON.stringify(placed.said));
    }
});

test('a pointer of a token names no root, and an index of more than one digit is read', () => {
    expect(Pointer.parse('/a').isRoot()).toBe(false);
    const document = parse(`[${'0,'.repeat(10)}10]`);
    expect(pointed(document, Pointer.parse('/10'))?.span).toEqual([21, 23]);
});
