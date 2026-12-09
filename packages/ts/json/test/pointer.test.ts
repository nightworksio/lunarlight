import { inspect } from 'node:util';

import { expect, test } from 'vitest';

import { Limits, Pointer, PointerError, parse, pointed, pointerOf } from '../src/index.ts';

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
