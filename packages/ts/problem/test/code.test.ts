import { expect, test } from 'vitest';

import { Code, FAILURE, codes, exitsWith, explained, meansSomething, uri } from '../src/index.ts';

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
        severity: 'error',
        exit: 1,
        titleId: undefined,
        docsId: undefined,
        means: undefined,
        retired: undefined,
    });
    expect(Object.isFrozen(acme.ACME_E0001.declaration)).toBe(true);
});

test('a code is an error that exits with 1 unless it says otherwise', () => {
    expect([acme.ACME_E0001.severity, acme.ACME_E0001.exit]).toEqual(['error', FAILURE]);
    const { LATE } = codes('https://acme.example/errors', {
        LATE: { status: 504, title: 'Late', docs: 'Wait.', severity: 'warning', exit: 125 },
    });
    expect([LATE.severity, LATE.exit]).toEqual(['warning', 125]);
    const bare = Code.declared({ code: 'A', status: 400, title: 't', docs: 'd', index: 'i' });
    expect([bare.severity, bare.exit]).toEqual(['error', 1]);
    const loose = Object.create(Code.prototype, {
        declaration: { value: { code: 'A', status: 400, title: 't', docs: 'd', index: 'i' } },
    }) as Code;
    expect([loose.severity, loose.exit]).toEqual(['error', 1]);
});

test('a code names the ids its title and its docs have in the catalog', () => {
    const { TOLD } = codes('https://acme.example/errors', {
        TOLD: {
            code: 'ACME-5',
            status: 409,
            title: 'Shipped',
            titleId: 'acme.shipped.title',
            docs: 'Return it.',
            docsId: 'acme.shipped.docs',
        },
    });
    const { titleId, docsId } = TOLD.declaration;
    expect([titleId, docsId]).toEqual(['acme.shipped.title', 'acme.shipped.docs']);
    const untold = acme.ACME_E0001.declaration;
    expect([untold.titleId, untold.docsId]).toEqual([undefined, undefined]);
});

test('an exit code is from 1 to 125, which a shell reads as nothing else', () => {
    expect([1, 3, 125].map(exitsWith)).toEqual([true, true, true]);
    expect([0, 126, 127, 130, 255, 1.5, -1, Number.NaN].map(exitsWith)).toEqual(
        Array(8).fill(false),
    );
    const declared = { code: 'A', status: 400, title: 't', docs: 'd', index: 'i' };
    expect(() => Code.declared({ ...declared, exit: 126 })).toThrow(
        new TypeError(
            `"A" explains nothing; a code is letters, digits, - and _, its status is from 400 to 599, its exit code from 1 to 125, and its title and docs are not blank`,
        ),
    );
    expect(() => Code.declared({ ...declared, severity: 'fatal' as never })).toThrow(
        new TypeError(
            'A has no severity there is: it is one of advisory, warning, error, critical',
        ),
    );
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
        new TypeError(
            `"OK" explains nothing; a code is letters, digits, - and _, its status is from 400 to 599, its exit code from 1 to 125, and its title and docs are not blank`,
        ),
    );
    for (const [code, quoted] of [
        ['', '""'],
        ['A\n', '"A\\n"'],
        ['é', '"é"'],
        ['A\u0001', '"A\\u{1}"'],
        ['A\u00a0', '"A\\u{a0}"'],
    ] as const) {
        expect(() => Code.declared({ code, status: 400, title: 't', docs: 'd', index })).toThrow(
            new TypeError(
                `${quoted} explains nothing; a code is letters, digits, - and _, its status is from 400 to 599, its exit code from 1 to 125, and its title and docs are not blank`,
            ),
        );
    }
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

test('a code means what it is declared to, and its docs where it says nothing', () => {
    const { MEANT, SILENT } = codes('https://acme.example/errors', {
        MEANT: { status: 504, title: 'Late', docs: 'Wait.', means: 'It is on its way.' },
        SILENT: { status: 504, title: 'Late', docs: 'Wait.' },
    });
    expect([MEANT.means, SILENT.means]).toEqual(['It is on its way.', 'Wait.']);
    expect(() =>
        codes('https://acme.example/errors', {
            BLANK: { status: 504, title: 'Late', docs: 'Wait.', means: ' \t' },
        }),
    ).toThrow(new TypeError('BLANK is declared to mean something, and a blank says nothing'));
    expect([undefined, 'a', '', ' '].map((means) => meansSomething(means))).toEqual([
        true,
        true,
        false,
        false,
    ]);
});
