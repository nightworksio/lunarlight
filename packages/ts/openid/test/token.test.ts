// What the entry for packages holds, as a package that checks a token of its own kind reads it.
import { JwsError, x509 } from '@nightworksio/lunarlight-crypto';
import { expect, test } from 'vitest';

import { Refused } from '../src/index.ts';
import {
    asked,
    field,
    held,
    instant,
    nearest,
    secondAt,
    setOf,
    time,
    writtenAt,
} from '../src/token.ts';

/** What `call` throws. */
function thrown(call: () => unknown): unknown {
    try {
        call();
    } catch (error) {
        return error;
    }
    throw new Error('nothing was thrown');
}

test('each refusal of crypto is one of the package, and one it does not name is of the form', () => {
    const refusal = (error: JwsError) =>
        thrown(() =>
            asked(() => {
                throw error;
            }, 'authorization'),
        );
    for (const kind of [
        'algorithm',
        'critical',
        'unknown_key',
        'unfit_key',
        'unusable_key',
        'wrong_signature',
    ] as const) {
        expect(refusal(new JwsError(kind))).toEqual(new Refused(kind));
    }
    // A chain crypto finds vouches for no key is a key that cannot be used.
    const chained = refusal(new JwsError(new x509.ChainError('empty')));
    expect(chained).toBeInstanceOf(Refused);
    expect(chained).toMatchObject({ kind: 'unusable_key', what: undefined });
    const malformed = refusal(new JwsError('malformed'));
    expect(malformed).toMatchObject({ kind: 'malformed', what: 'authorization' });
    expect((malformed as Error).message).toBe('the authorization is not in its form');
    expect(asked(() => 7, 'authorization')).toBe(7);
});

test('a set of keys that is none cannot be used', () => {
    for (const jwks of [undefined, null, 'keys', { keys: {} }, []]) {
        expect(
            thrown(() => setOf(jwks)),
            JSON.stringify(jwks),
        ).toEqual(new Refused('unusable_key'));
    }
    expect(setOf({ keys: [] }).keys()).toEqual([]);
});

test('a claim is read where it is there, and a text where it is one', () => {
    const claims = { iss: 'i', exp: 1, none: null };
    expect(held(claims, 'exp')).toBe(1);
    expect(held(claims, 'nbf')).toBeUndefined();
    expect(held(null, 'iss')).toBeUndefined();
    expect(held(undefined, 'iss')).toBeUndefined();
    expect(field(claims, 'iss')).toBe('i');
    expect(field(claims, 'exp')).toBeUndefined();
    expect(field(claims, 'none')).toBeUndefined();
});

test('a time a token says is a whole number of seconds from 1970', () => {
    const at = (claims: unknown): unknown => {
        try {
            return time(claims, 'exp', 'no_expiry');
        } catch (error) {
            return error;
        }
    };
    expect(at({ exp: 1_800_000_000 })).toBe(1_800_000_000);
    expect(at({ exp: 0 })).toBe(0);
    expect(at({ exp: 2 ** 53 - 1 })).toBe(2 ** 53 - 1);
    for (const claims of [{}, null, 'exp', { nbf: 1 }]) {
        const refused = at(claims);
        expect(refused, JSON.stringify(claims)).toBeInstanceOf(Refused);
        expect(refused).toMatchObject({ kind: 'outside_tolerance', timing: 'no_expiry' });
    }
    for (const exp of [-1, 1.5, '1', null, 2 ** 53, Number.NaN]) {
        expect(at({ exp }), String(exp)).toMatchObject({
            kind: 'outside_tolerance',
            timing: 'not_whole',
        });
    }
    // An own member alone is a claim: one an object inherits is none.
    expect(at(Object.create({ exp: 1 }) as object)).toMatchObject({ timing: 'no_expiry' });
});

test('a time is read within the years the Rust crate names, and written as the module reads it', () => {
    const earliest = Date.parse('-009999-01-02T01:59:59Z');
    const latest = Date.parse('9999-12-30T22:00:00.999Z');
    expect(instant(new Date(0))).toBe(0);
    expect(instant(new Date(latest))).toBe(latest);
    for (const at of [latest + 1, earliest - 1, Number.NaN, -8.64e15, 8.64e15]) {
        expect(instant(new Date(at)), String(at)).toBe(earliest);
    }
    expect(secondAt(new Date(-500))).toBe(-1);
    expect(secondAt(new Date(1999))).toBe(1);
    expect(nearest(latest + 1)).toBe(latest);
    expect(nearest(earliest - 1)).toBe(earliest);
    expect(nearest(5)).toBe(5);
    expect(writtenAt(new Date(0))).toBe('1970-01-01T00:00:00.000Z');
    expect(writtenAt(new Date(Number.NaN))).toBe('-009999-01-02T01:59:59.000Z');
    expect(writtenAt(new Date(latest + 1))).toBe('-009999-01-02T01:59:59.000Z');
});
