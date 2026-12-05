import { expect, test } from 'vitest';

import { Code, codes, explained, uri } from '../src/index.ts';

const acme = codes('https://acme.example/errors', {
    ACME_E0001: {
        status: 409,
        title: 'The order has already shipped',
        docs: 'Return it instead.',
    },
    ACME_E0002: {
        status: 503,
        title: 'The warehouse is closed',
        docs: 'It opens at eight.',
        retired: '2.0',
    },
    EMPTY_CART: { code: 'CART-1', status: 400, title: 'The cart is empty', docs: 'Add something.' },
});

test('a code shows as it is spelled and carries what is published about it', () => {
    expect(acme.ACME_E0001.toString()).toBe('ACME_E0001');
    expect(String(acme.EMPTY_CART)).toBe('CART-1');
    expect(acme.ACME_E0001.declaration).toEqual({
        code: 'ACME_E0001',
        status: 409,
        title: 'The order has already shipped',
        docs: 'Return it instead.',
        index: 'https://acme.example/errors',
        retired: undefined,
    });
    expect(Object.isFrozen(acme.ACME_E0001.declaration)).toBe(true);
});

test('every code is listed in the order it is declared, the retired among them', () => {
    expect(acme.CODES.map(({ code, status, retired }) => [code, status, retired])).toEqual([
        ['ACME_E0001', 409, undefined],
        ['ACME_E0002', 503, '2.0'],
        ['CART-1', 400, undefined],
    ]);
    expect(acme.CODES[0]).toBe(acme.ACME_E0001.declaration);
    expect(Object.keys(acme).sort()).toEqual(['ACME_E0001', 'CODES', 'EMPTY_CART']);
    expect(Object.isFrozen(acme) && Object.isFrozen(acme.CODES)).toBe(true);
});

test('a code is made from the declaration it is handed', () => {
    const made = Code.declared(acme.EMPTY_CART.declaration);
    expect(made.declaration).toEqual(acme.EMPTY_CART.declaration);
    expect(made.declaration).not.toBe(acme.EMPTY_CART.declaration);
});

test("a code's uri is its place in the index", () => {
    expect(uri(acme.ACME_E0001.declaration)).toBe('https://acme.example/errors#acme_e0001');
    expect(uri(acme.EMPTY_CART.declaration)).toBe('https://acme.example/errors#cart-1');
});

test('a code that explains nothing is no declaration', () => {
    expect(explained('A-1_b', 400, 'title', 'docs')).toBe(true);
    expect(explained('7', 599, 'title', 'docs')).toBe(true);
    for (const code of ['', ' ', 'A 1', 'A#1', 'é', 'A-1 ', 'A\n']) {
        expect(explained(code, 400, 'title', 'docs'), code).toBe(false);
    }
    for (const status of [0, 200, 399, 600, 400.5, Number.NaN]) {
        expect(explained('A', status, 'title', 'docs'), String(status)).toBe(false);
    }
    expect(explained('A', 400, ' \n\t\f\r', 'docs')).toBe(false);
    expect(explained('A', 400, 'title', '')).toBe(false);
    expect(explained('A', 400, '\u00a0', 'docs')).toBe(true);
    expect(explained('A', 400, ' t ', ' d ')).toBe(true);
});

test('a code that explains nothing, or that is taken, is not declared', () => {
    const index = 'https://acme.example/errors';
    expect(() => codes(index, { OK: { status: 200, title: 'a', docs: 'b' } })).toThrow(
        'OK explains nothing',
    );
    expect(() =>
        codes(index, {
            ONE: { code: 'X', status: 400, title: 'a', docs: 'b' },
            TWO: { code: 'X', status: 400, title: 'a', docs: 'b' },
        }),
    ).toThrow('TWO cannot be declared');
    expect(() => codes(index, { CODES: { status: 400, title: 'a', docs: 'b' } })).toThrow(
        'CODES cannot be declared',
    );
});
