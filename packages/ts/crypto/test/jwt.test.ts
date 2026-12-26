import { inspect } from 'node:util';

import { expect, test } from 'vitest';

import { JwtClaims, jwtHeader } from '../src/index.ts';

test('the claims are written in the order they are added', () => {
    const claims = new JwtClaims()
        .number('iat', 1_300_819_380)
        .text('iss', 'joe')
        .number('exp', -1)
        .text('aud', '');
    expect(claims.written()).toBe('{"iat":1300819380,"iss":"joe","exp":-1,"aud":""}');
    expect(new JwtClaims().written()).toBe('{}');
});

test('a claim named twice is refused when it is added', () => {
    for (const twice of [
        () => new JwtClaims().text('a', '1').text('a', '1'),
        () => new JwtClaims().text('a', '1').number('b', 2).number('a', 3),
        () => new JwtClaims().text('', '1').text('', '2'),
    ]) {
        expect(twice).toThrow(new RangeError('a claim is named once'));
    }
});

test('a number is a whole one a JSON number holds as it is', () => {
    for (const number of [1.5, Number.NaN, Infinity, 2 ** 53]) {
        expect(() => new JwtClaims().number('n', number)).toThrow(
            new RangeError('a claim of a number is a whole one, written as it is'),
        );
    }
});

test('a claim comes in through text and number alone, each checked as it is added', () => {
    expect(new JwtClaims().written()).toBe('{}');
    const twice = [
        ['sub', 'a'],
        ['sub', 'b'],
    ];
    // @ts-expect-error: no claims are given to the constructor
    const given = new JwtClaims(twice);
    expect(given.written()).toBe('{}');
    const anything = JwtClaims.prototype as unknown as {
        text(name: unknown, value: unknown): JwtClaims;
        number(name: unknown, value: unknown): JwtClaims;
    };
    for (const [refused, said] of [
        [
            () => anything.text.call(new JwtClaims(), 'x', undefined),
            'a claim of a text is a string',
        ],
        [() => anything.text.call(new JwtClaims(), 'x', 1), 'a claim of a text is a string'],
        [
            () => anything.number.call(new JwtClaims(), 'x', '1'),
            'a claim of a number is a whole one, written as it is',
        ],
        [
            () => anything.number.call(new JwtClaims(), 'x', 1n),
            'a claim of a number is a whole one, written as it is',
        ],
        [() => anything.text.call(new JwtClaims(), 1, 'a'), 'a claim is named by a string'],
        [() => anything.number.call(new JwtClaims(), undefined, 1), 'a claim is named by a string'],
    ] as const) {
        expect(refused).toThrow(new RangeError(said));
    }
});

test('a text is escaped as JSON.stringify escapes it', () => {
    const claims = new JwtClaims().text('s"\u0001', 'a"b\\c/d\b\t\n\f\r\u0001\u001f é😀\u007f ');
    expect(claims.written()).toBe(
        '{"s\\"\\u0001":"a\\"b\\\\c/d\\b\\t\\n\\f\\r\\u0001\\u001f é😀\u007f "}',
    );
});

test('the header names the algorithm, the type and the key', () => {
    expect(jwtHeader('RsaPkcs1Sha256')).toBe('{"alg":"RS256","typ":"JWT"}');
    expect(jwtHeader('Ed25519', '2026-01"')).toBe('{"alg":"EdDSA","typ":"JWT","kid":"2026-01\\""}');
    expect(() => jwtHeader('MlDsa44')).toThrow(new RangeError('JWS gives the algorithm no name'));
    expect(() => jwtHeader('Ed25519', 1 as unknown as string)).toThrow(
        new RangeError('a key is named by a string'),
    );
});

test('a header names a type of its own where one is given', () => {
    expect(jwtHeader('HmacSha256', 'k1', 'invite+jwt')).toBe(
        '{"alg":"HS256","typ":"invite+jwt","kid":"k1"}',
    );
    expect(jwtHeader('Ed25519', undefined, 'a"b')).toBe('{"alg":"EdDSA","typ":"a\\"b"}');
    expect(() => jwtHeader('Ed25519', 'k1', 1 as unknown as string)).toThrow(
        new RangeError('a type is a string'),
    );
});

test('claims show their names and nothing they say', () => {
    const claims = new JwtClaims().text('sub', 'joe@example.com');
    for (const shown of [String(claims), JSON.stringify(claims), inspect(claims)]) {
        expect(shown).toContain('sub');
        expect(shown).not.toContain('joe');
    }
    const two = claims.number('exp', 1);
    expect(String(two)).toBe('JwtClaims { "sub", "exp" }');
    expect(inspect(two)).toBe(`JwtClaims ${inspect(two.toJSON())}`);
});
