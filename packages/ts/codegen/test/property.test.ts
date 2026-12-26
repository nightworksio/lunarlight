import ts from 'typescript';
import { expect, test } from 'vitest';

import { HalfCharacter, property, reserved } from '../src/index.ts';

/** The names of the properties TypeScript reads in an object whose members are named `names`. */
function read(names: readonly string[]): string[] {
    const members = names.map((name) => `${property(name)}: 1`).join(', ');
    const source = ts.createSourceFile('a.ts', `({ ${members} });`, ts.ScriptTarget.ESNext, true);
    const found: string[] = [];
    const visit = (node: ts.Node): void => {
        if (ts.isPropertyAssignment(node)) {
            const { name } = node;
            const computed = ts.isComputedPropertyName(name) ? name.expression : name;
            found.push(
                ts.isStringLiteral(computed) || ts.isIdentifier(computed)
                    ? computed.text
                    : `not a name: ${computed.getText()}`,
            );
        }
        ts.forEachChild(node, visit);
    };
    visit(source);
    return found;
}

test('a name of letters, digits and marks is bare', () => {
    const bare = [
        'a',
        'A',
        'z',
        'Z',
        '_',
        '$',
        'userId',
        'user_id',
        '$ref',
        '_id',
        'a1',
        'a_',
        'a$',
        'A0z9_$',
        '__proto',
        '__proto__x',
        'proto__',
        'Constructor',
        '__PROTO__',
        'prototypes',
    ];
    for (const name of bare) {
        expect(property(name)).toBe(name);
    }
});

test('a word the language keeps is a name here', () => {
    const words = ['class', 'default', 'delete', 'new', 'null', 'true', 'in', 'typeof'];
    for (const word of [...reserved('typescript', 'variable'), ...words]) {
        expect(property(word)).toBe(word);
    }
});

test('a name a digit starts is quoted', () => {
    const numbered = ['0', '1', '9', '10', '01', '1.0', '1.5', '1e3', '0x10', '1_000', '1a', '9z'];
    for (const name of [...numbered, '9007199254740993', '-1']) {
        expect(property(name)).toBe(`"${name}"`);
    }
});

test('a name of anything else is quoted', () => {
    const quoted = ['', ' ', 'user-id', 'user.name', 'a b', 'a-', '-a', 'a.b', 'a:b', 'a/b', '@a'];
    for (const name of [...quoted, 'a@', '#a', 'a#', 'a[', 'a`', 'a{}', 'a~', '[a]', 'a+b', 'a?']) {
        expect(property(name)).toBe(`"${name}"`);
    }
    // The characters beside the letters, the digits, `_` and `$` in ASCII.
    for (const mark of ['@', '[', '`', '{', '/', ':', '#', '%', '^']) {
        expect(property(`a${mark}`)).toBe(`"a${mark}"`);
        expect(property(`${mark}a`)).toBe(`"${mark}a"`);
    }
    // A line that ends is no end of a name.
    expect(property('a\n')).toBe(String.raw`"a\n"`);
    expect(property('\na')).toBe(String.raw`"\na"`);
});

test('a name beyond ASCII is quoted', () => {
    expect(property('größe')).toBe('"größe"');
    expect(property('é')).toBe('"é"');
    expect(property('aé')).toBe('"aé"');
    expect(property('名前')).toBe('"名前"');
    expect(property('a\u200db')).toBe(String.raw`"a\u200db"`);
    expect(property('\u202ea')).toBe(String.raw`"\u202ea"`);
    expect(property('a١')).toBe('"a١"');
    expect(property('١')).toBe('"١"');
});

test('a name ECMAScript gives a meaning is computed', () => {
    expect(property('__proto__')).toBe('["__proto__"]');
    expect(property('constructor')).toBe('["constructor"]');
    expect(property('prototype')).toBe('["prototype"]');
    expect(property('__proto__', { quote: 'single' })).toBe("['__proto__']");
    for (const word of reserved('typescript', 'member')) {
        expect(property(word)).toBe(`["${word}"]`);
    }
});

test('a quoted name is a literal in the style', () => {
    expect(property('user-id', { quote: 'single' })).toBe("'user-id'");
    expect(property('userId', { quote: 'single' })).toBe('userId');
    expect(property('a"b')).toBe(`'a"b'`);
    expect(property('a\\b\n')).toBe(String.raw`"a\\b\n"`);
    expect(property('café', { ascii: true })).toBe(String.raw`"caf\xe9"`);
    expect(property('cafe', { ascii: true })).toBe('cafe');
    expect(() => property('a\ud800')).toThrow(HalfCharacter);
});

test('typescript reads each name back as the property it names', () => {
    const names = ['userId', 'class', 'user-id', '1', '1.0', '0x10', 'größe', 'a"b', '', 'a\n'];
    expect(read(names)).toEqual(names);
    expect(read(['__proto__', 'constructor', 'prototype'])).toEqual([
        '__proto__',
        'constructor',
        'prototype',
    ]);
});
