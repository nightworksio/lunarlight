// One-time codes as the crate's own tests hold them: the draw, the kept form, what holds and what
// never prints.
import { inspect } from 'node:util';

import { SharedKey } from '@nightworksio/lunarlight-crypto';
import { SecretBytes } from '@nightworksio/lunarlight-secret';
import { expect, test, vi } from 'vitest';

import { Codes, DIGITS, DRAWN_BYTES, KEPT_PREFIX, KeptCode, MOST_DRAWS } from '../src/index.ts';

const key = (byte: number, length = 32) =>
    SharedKey.of(new SecretBytes(new Uint8Array(length).fill(byte), 'CODE_KEY'));

/** A source that hands out `numbers`, each as eight big-endian bytes, and then fails. */
function numbers(...drawn: bigint[]): (bytes: Uint8Array<ArrayBuffer>) => void {
    const left = [...drawn];
    return (bytes) => {
        const next = left.shift();
        if (next === undefined || bytes.length !== DRAWN_BYTES) {
            throw new RangeError('no more bytes were drawn');
        }
        new DataView(bytes.buffer).setBigUint64(0, next);
    };
}

test('a code is the remainder of a draw, with its leading zeros', async () => {
    const codes = Codes.of(key(7));
    expect(codes.length()).toBe(DIGITS);
    const minted = await codes.mint('sign-in', 'ada@example.test', numbers(1_000_042n));
    expect(minted.code.expose()).toBe('000042');
    const ten = codes.digits(10);
    expect((await ten.mint('sign-in', 'a', numbers(12_345_678_901n))).code.expose()).toBe(
        '2345678901',
    );
});

test('a draw in the last run of the remainders is put back, four times at most', async () => {
    const codes = Codes.of(key(7));
    const most = 2n ** 64n - 1n;
    expect((await codes.mint('sign-in', 'a', numbers(most, 7n))).code.expose()).toBe('000007');
    const last = most - (most % 1_000_000n);
    expect((await codes.mint('sign-in', 'a', numbers(last, last - 1n))).code.expose()).toBe(
        '999999',
    );
    const repeated = numbers(...new Array<bigint>(MOST_DRAWS).fill(most));
    await expect(codes.mint('sign-in', 'a', repeated)).rejects.toMatchObject({ kind: 'unrandom' });
    // A draw past the last that may be tried is never read, however good it is.
    const late = numbers(...new Array<bigint>(MOST_DRAWS).fill(most), 7n);
    await expect(codes.mint('sign-in', 'a', late)).rejects.toMatchObject({ kind: 'unrandom' });
    await expect(codes.mint('sign-in', 'a', numbers())).rejects.toMatchObject({ kind: 'unrandom' });
});

test('a code holds for its purpose, its subject and its key alone', async () => {
    const codes = Codes.of(key(7));
    const { code, kept } = await codes.mint('sign-in', 'ada@example.test');
    expect(code.expose()).toMatch(/^[0-9]{6}$/);
    expect(await codes.holds(kept, 'sign-in', 'ada@example.test', code.expose())).toBe(true);
    expect(await codes.holds(kept, 'invite', 'ada@example.test', code.expose())).toBe(false);
    expect(await codes.holds(kept, 'sign-in', 'bob@example.test', code.expose())).toBe(false);
    expect(await Codes.of(key(8)).holds(kept, 'sign-in', 'ada@example.test', code.expose())).toBe(
        false,
    );
    for (const presented of ['12345', '1234567', '12345a', ' 23456', '１２３４５６', '']) {
        expect(await codes.holds(kept, 'sign-in', 'ada@example.test', presented)).toBe(false);
    }
    // A code of other digits than these codes have holds nothing, even where its HMAC is the one
    // kept: the length is part of what a code is.
    expect(await codes.digits(7).holds(kept, 'sign-in', 'ada@example.test', code.expose())).toBe(
        false,
    );
    for (const unfit of ['12345', '12345a', 'a23456', '１２３４５６']) {
        await expect(codes.kept('sign-in', 'a', unfit)).rejects.toMatchObject({ kind: 'bad_code' });
    }
});

test('the callers own mistakes are refused by name', async () => {
    expect(() => Codes.of(key(7, 31))).toThrow(expect.objectContaining({ kind: 'weak_key' }));
    for (const digits of [0, 5, 11, 6.5, Number.NaN]) {
        expect(() => Codes.of(key(7)).digits(digits)).toThrow(
            expect.objectContaining({ kind: 'bad_digits' }),
        );
    }
    expect(Codes.of(key(7)).digits(6).length()).toBe(6);
    const codes = Codes.of(key(7));
    const kept = await codes.kept('sign-in', 'a', '123456');
    for (const [purpose, subject, kind] of [
        ['', 'a', 'bad_purpose'],
        ['sign in', 'a', 'bad_purpose'],
        ['sign-in', '', 'bad_subject'],
        ['sign-in', 's'.repeat(129), 'bad_subject'],
        ['sign-in', '\ud800', 'bad_subject'],
    ] as const) {
        // What is asked is refused before a byte is drawn for it.
        const random = vi.fn();
        await expect(codes.mint(purpose, subject, random)).rejects.toMatchObject({ kind });
        expect(random).not.toHaveBeenCalled();
        await expect(codes.kept(purpose, subject, '123456')).rejects.toMatchObject({ kind });
        await expect(codes.holds(kept, purpose, subject, '123456')).rejects.toMatchObject({
            kind,
        });
    }
});

test('a kept code of zeros holds no code', async () => {
    // A tag that fell back to zeros would hold whatever was typed against it: the HMAC is checked
    // as such, and no zeros stand in for it.
    const zeros = KeptCode.read(`${KEPT_PREFIX}${'0'.repeat(64)}`);
    for (const presented of ['000000', '123456', '999999']) {
        expect(await Codes.of(key(7)).holds(zeros, 'sign-in', 'a', presented)).toBe(false);
    }
});

test('a kept code is written one way and read back so', async () => {
    const kept = await Codes.of(key(7)).kept('sign-in', 'a', '123456');
    const written = kept.toString();
    expect(written.startsWith(KEPT_PREFIX)).toBe(true);
    expect(written).toHaveLength(KEPT_PREFIX.length + 64);
    expect(KeptCode.read(written).equals(kept)).toBe(true);
    expect(JSON.stringify({ kept })).toBe(JSON.stringify({ kept: written }));
    expect(inspect(kept, { breakLength: Infinity })).toBe(`KeptCode { kept: '${written}' }`);
    for (const unread of [
        written.toUpperCase(),
        KEPT_PREFIX + written.slice(KEPT_PREFIX.length).toUpperCase(),
        written.replace(KEPT_PREFIX, 'sha256:'),
        written.replace(KEPT_PREFIX, 'hmac-sha512:'),
        written.slice(0, -1),
        written.slice(0, -2),
        `${written}0`,
        `${written}00`,
    ]) {
        expect(() => KeptCode.read(unread)).toThrow(expect.objectContaining({ kind: 'bad_kept' }));
    }
});

test('neither a code nor its key prints', async () => {
    const codes = Codes.of(key(7));
    const { code } = await codes.mint('sign-in', 'a', numbers(42n));
    expect(String(code)).toBe('[REDACTED]');
    expect(JSON.stringify({ code })).toBe('{"code":"[REDACTED]"}');
    expect(inspect(code)).toBe('[REDACTED]');
    expect(code.redacted()).toBe('[REDACTED]');
    expect(JSON.stringify(codes)).toBe('{"digits":6}');
    expect(inspect(codes)).toBe('Codes { digits: 6 }');
});

test('the bytes a code was drawn from are wiped once it is made', async () => {
    const handed: Uint8Array[] = [];
    await Codes.of(key(7)).mint('sign-in', 'a', (bytes) => {
        handed.push(bytes);
        new DataView(bytes.buffer).setBigUint64(0, 42n);
    });
    expect(handed).toHaveLength(1);
    expect([...(handed[0] ?? [])]).toEqual(new Array<number>(DRAWN_BYTES).fill(0));
});
