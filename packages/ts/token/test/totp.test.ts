// TOTP as the crate works it out: RFC 6238's codes, the window, a code taken once, base32 in
// either spelling, and a secret that never prints.
import { inspect } from 'node:util';

import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { SharedKey } from '@nightworksio/lunarlight-crypto';
import { SecretBytes } from '@nightworksio/lunarlight-secret';
import { LATEST_TIMESTAMP_MILLIS } from '@nightworksio/lunarlight-shared';
import { expect, test, vi } from 'vitest';

import {
    MOST_SUBJECT_BYTES,
    TOTP_DIGITS,
    MOST_TOTP_STEP,
    TOTP_SECRET_BYTES,
    TokenError,
    Totp,
} from '../src/index.ts';

/** RFC 6238's secret for SHA-1, the ASCII of "12345678901234567890", in base32. */
const RFC = 'GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ';

const at = (second: number) => new StoppedClock(new Date(second * 1000));

test('the codes are RFC 6238’s, and six digits are the last six of eight', async () => {
    const eight = Totp.fromBase32(RFC).digits(8);
    const six = Totp.fromBase32(RFC);
    for (const [second, code] of [
        [59, '94287082'],
        [1_111_111_109, '07081804'],
        [1_111_111_111, '14050471'],
        [1_234_567_890, '89005924'],
        [2_000_000_000, '69279037'],
        [20_000_000_000, '65353130'],
    ] as const) {
        const step = Totp.stepOf(new Date(second * 1000));
        expect((await eight.code(step)).expose()).toBe(code);
        expect((await six.code(step)).expose()).toBe(code.slice(2));
        expect(await eight.check(at(second), code)).toBe(step);
    }
});

test('a code holds a step either side, once, and nothing else holds', async () => {
    const totp = Totp.fromBase32(RFC);
    const now = 1_800_000_000 / 30;
    for (const [step, holds] of [
        [now - 2, false],
        [now - 1, true],
        [now, true],
        [now + 1, true],
        [now + 2, false],
    ] as const) {
        const code = (await totp.code(step)).expose();
        expect(await totp.check(at(1_800_000_000), code, undefined)).toBe(holds ? step : undefined);
    }
    const code = (await totp.code(now)).expose();
    expect(await totp.check(at(1_800_000_000), code, now)).toBeUndefined();
    expect(await totp.check(at(1_800_000_000), code, now - 1)).toBe(now);
    for (const typed of ['', code.slice(1), `${code}0`, ` ${code.slice(1)}`, '１２３４５６']) {
        expect(await totp.check(at(1_800_000_000), typed)).toBeUndefined();
    }
    expect(await totp.check(at(-60), code)).toBeUndefined();
    expect(await totp.check({ now: () => new Date(Number.NaN) }, code)).toBeUndefined();
    // Nor at a moment no timestamp of the crate holds, whose own code it is.
    const past = LATEST_TIMESTAMP_MILLIS + 1;
    const own = (await totp.code(Math.floor(past / 30_000))).expose();
    expect(await totp.check({ now: () => new Date(past) }, own)).toBeUndefined();
    expect(await totp.check({ now: () => new Date(past - 1) }, own)).toBeDefined();
});

test('a step that is no whole number up to 2^53 - 1 is refused, and a code is taken once', async () => {
    const totp = Totp.fromBase32(RFC).digits(8);
    const odd = [-1, -0.5, 1.5, Number.NaN, Infinity, -Infinity, 2 ** 53, '12', null, {}];
    for (const after of odd) {
        await expect(totp.check(at(59), '94287082', after as number)).rejects.toThrow(
            new TokenError('bad_step'),
        );
        await expect(totp.code(after as number)).rejects.toThrow(new TokenError('bad_step'));
    }
    expect(await totp.check(at(59), '94287082', undefined)).toBe(1);
    expect(await totp.check(at(59), '94287082', 0)).toBe(1);
    expect(await totp.check(at(59), '94287082', 1)).toBeUndefined();
    expect(await totp.check(at(59), '94287082', MOST_TOTP_STEP)).toBeUndefined();
    expect((await totp.code(MOST_TOTP_STEP)).expose()).toHaveLength(8);
});

test('a secret is read in either spelling and written in one', () => {
    for (const typed of [RFC.toLowerCase(), `${RFC}====`, RFC.replace(/(.{4})/gu, '$1 ')]) {
        expect(Totp.fromBase32(typed).base32().expose()).toBe(RFC);
    }
    for (const bad of [
        '',
        `${RFC.slice(0, -1)}1`,
        `${RFC}G`,
        // Five bits past the last byte, each of them zero: a letter no spelling of the bytes has.
        `${RFC}A`,
        '7'.repeat(26),
        `${RFC.slice(0, 16)}=${RFC.slice(16)}`,
        `${RFC.slice(0, -1)}é`,
    ]) {
        expect(() => Totp.fromBase32(bad)).toThrow(new TokenError('bad_secret'));
    }
    expect(() => Totp.of(new SecretBytes(new Uint8Array(15)))).toThrow(
        new TokenError('bad_secret'),
    );
    expect(() => Totp.of(new SecretBytes(new Uint8Array(65)))).toThrow(
        new TokenError('bad_secret'),
    );
    expect(
        Totp.of(new SecretBytes(new Uint8Array(16).fill(0xff)))
            .base32()
            .expose(),
    ).toBe('77777777777777777777777774');
});

test('a drawn secret is twenty bytes, and digits are six to eight', () => {
    const totp = Totp.draw((bytes) => bytes.fill(9));
    expect(totp.base32().expose()).toHaveLength(Math.ceil((TOTP_SECRET_BYTES * 8) / 5));
    expect(totp.length()).toBe(TOTP_DIGITS);
    expect(() =>
        Totp.draw(() => {
            throw new Error('none');
        }),
    ).toThrow(expect.objectContaining({ kind: 'unrandom' }));
    for (const digits of [5, 9, 6.5]) {
        expect(() => totp.digits(digits)).toThrow(new TokenError('bad_digits'));
    }
    expect(() => Totp.stepOf(new Date(-1000))).toThrow(new TokenError('bad_time'));
    expect(() => Totp.stepOf(new Date(Number.NaN))).toThrow(new TokenError('bad_time'));
    expect(Totp.stepOf(new Date(-500))).toBe(0);
    expect(Totp.stepOf(new Date(LATEST_TIMESTAMP_MILLIS))).toBe(8_446_740_240);
    expect(() => Totp.stepOf(new Date(LATEST_TIMESTAMP_MILLIS + 1))).toThrow(
        new TokenError('bad_time'),
    );
});

test('an app reads the secret from an address that names whose it is', () => {
    const six = Totp.fromBase32(RFC);
    expect(six.uri('Notes', 'ada@example.test').expose()).toBe(
        `otpauth://totp/Notes:ada%40example.test?secret=${RFC}&issuer=Notes&algorithm=SHA1&digits=6&period=30`,
    );
    expect(six.digits(8).uri('Big Co', 'é+&').expose()).toBe(
        `otpauth://totp/Big%20Co:%C3%A9%2B%26?secret=${RFC}&issuer=Big%20Co&algorithm=SHA1&digits=8&period=30`,
    );
});

test('an address names an issuer and an account within their bounds', () => {
    const totp = Totp.fromBase32(RFC);
    const most = 'é'.repeat(MOST_SUBJECT_BYTES / 2);
    expect(totp.uri(most, most).expose()).toContain('otpauth://totp/%C3%A9');
    for (const bad of ['', 'a:b', `${most}a`]) {
        expect(() => totp.uri(bad, 'ada')).toThrow(new TokenError('bad_label'));
        expect(() => totp.uri('Notes', bad)).toThrow(new TokenError('bad_label'));
    }
});

test('nothing prints the secret', async () => {
    const totp = Totp.fromBase32(RFC).digits(8);
    expect(String(totp.uri('Notes', 'ada'))).not.toContain('GEZD');
    expect(JSON.stringify(totp)).toBe('{"digits":8}');
    expect(inspect(totp)).toBe('Totp { digits: 8 }');
    expect(String(totp.base32())).not.toContain('GEZD');
    expect(JSON.stringify(await totp.code(1))).not.toContain('9428');
});

test('the bytes of the secret are held for no longer than they are written in base32', () => {
    const totp = Totp.fromBase32(RFC);
    const exposed = vi.spyOn(SharedKey.prototype, 'exposeBytes');
    expect(totp.base32().expose()).toBe(RFC);
    expect(exposed).toHaveBeenCalledTimes(1);
    for (const { value } of exposed.mock.results) {
        expect([...(value as Uint8Array)]).toEqual(new Array<number>(20).fill(0));
    }
    exposed.mockRestore();
});
