import { expect, test } from 'vitest';

import { HostName, HostNameError, type HostNameFault } from '../src/index.ts';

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
