import { expect, test } from 'vitest';

import { source } from '../../tools/files.ts';
import { listed, namesOf } from '../src/special.ts';
import {
    HostName,
    HostNameError,
    type HostNameFault,
    SPECIAL_USE,
    customary,
    specialUse,
} from '../src/index.ts';

test('a name is kept as written and compared folded', () => {
    const name = HostName.of('API.Example.');
    expect([String(name), name.rooted(), name.labels(), name.folded()]).toEqual([
        'API.Example.',
        true,
        ['API', 'Example'],
        'api.example',
    ]);
    expect(name.same(HostName.of('api.example'))).toBe(true);
    expect(name.same(HostName.of('api.example.org'))).toBe(false);
    expect(HostName.of('localhost').rooted()).toBe(false);
    expect(HostName.is(`${'a.'.repeat(126)}a.`)).toBe(true);
    expect(HostName.is('10.1')).toBe(false);
});

test('a fault is named where it is', () => {
    for (const [text, kind, at] of [
        ['', 'empty', 0],
        ['.', 'empty', 0],
        [`${'a.'.repeat(126)}ab`, 'too_long', 253],
        ['é'.repeat(127), 'too_long', 253],
        ['a..b', 'empty_label', 2],
        ['a.-b', 'hyphen', 2],
        ['a.b-', 'hyphen', 3],
        ['a.b_c', 'character', 3],
        ['a.bé', 'character', 3],
        ['a'.repeat(64), 'label_too_long', 63],
        [`${'a'.repeat(63)}_`, 'label_too_long', 63],
        [`${'a'.repeat(62)}_`, 'character', 62],
        [`a.${'a'.repeat(63)}-`, 'label_too_long', 65],
        ['api.0x7f', 'numeric', 4],
        ['api.0X', 'numeric', 4],
    ] as const satisfies readonly (readonly [string, HostNameFault, number])[]) {
        expect(() => HostName.of(text), text).toThrow(new HostNameError(kind, at));
        try {
            HostName.of(text);
        } catch (refused) {
            expect(refused).toMatchObject({ kind, at });
        }
    }
    expect(new HostNameError('numeric', 4).message).toBe(
        'the host name ends in a number, which is read as an address, at byte 4',
    );
    expect(JSON.stringify(HostName.of('secret.example'))).toBe('{}');
});

test('the special-use names are the ones every implementation reads', () => {
    expect(SPECIAL_USE).toBe(source('crates/lunarlight-http/data/special-use.txt'));
});

test('a host says which special-use name it is under', () => {
    const name = HostName.of('API.Example.');
    expect([name.specialUse(), name.customary()]).toEqual(['example', undefined]);
    expect([HostName.of('nas.lan').specialUse(), HostName.of('nas.lan').customary()]).toEqual([
        undefined,
        'lan',
    ]);
    expect(specialUse('www.EXAMPLE.com')).toBe('example.com');
    expect(specialUse('1.0.0.10.in-addr.arpa')).toBe('10.in-addr.arpa');
    expect(specialUse('myexample')).toBeUndefined();
    expect(specialUse('')).toBeUndefined();
    expect(specialUse('İ.example')).toBe('example');
    expect(specialUse('EXAMPLİ')).toBeUndefined();
    expect(customary('box.localdomain.')).toBe('localdomain');
    expect(customary('plan')).toBeUndefined();
});

test('a fault says what is wrong in a sentence of its own', () => {
    expect(
        (
            ['empty', 'too_long', 'empty_label', 'label_too_long', 'character', 'hyphen'] as const
        ).map((kind) => new HostNameError(kind, 1).message),
    ).toEqual([
        'the host name is empty, at byte 1',
        'the host name is longer than a name is, at byte 1',
        'the host name has an empty label, at byte 1',
        'the host name has a label longer than a label is, at byte 1',
        'the host name holds a character other than a letter, digit, hyphen or dot, at byte 1',
        'the host name has a label that begins or ends with a hyphen, at byte 1',
    ]);
    expect(new HostNameError('empty', 0).name).toBe('HostNameError');
});

test('the longest name a host is under is the one named, in whatever order the sets list them', () => {
    expect(listed('a.b.c', namesOf(['s'], 's c b.c\n'))).toBe('b.c');
    expect(listed('a.b.c', namesOf(['s'], 's b.c c\n'))).toBe('b.c');
    expect(listed('a.b.c', namesOf(['s'], 't b.c\ns c\n'))).toBe('c');
    expect(listed('B.C.', namesOf(['s'], 's b.c'))).toBe('b.c');
});
