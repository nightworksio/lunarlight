// What the package hands a module and how it reads the answers, with a module of its own making that
// answers with the package's own code: every vector minted, read and checked through it, and the
// module's refusals read as the package's.
import { SharedKey } from '@nightworksio/lunarlight-crypto';
import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { SecretBytes } from '@nightworksio/lunarlight-secret';
import { afterEach, expect, test } from 'vitest';

import { counted, reaching } from '../../tools/module.ts';
import { failures } from '../../tools/vectors.ts';
import { Codes, Signing, Token, TokenError, useWasm, whyNot } from '../src/index.ts';
import { answer } from './answer.ts';
import { cases } from './cases.ts';
import { fake } from './fake.ts';

const KEY = SharedKey.of(new SecretBytes(new Uint8Array(32).fill(7), 'KEY'));
const NOW = new StoppedClock(new Date(1_800_000_000_000));

afterEach(async () => {
    await useWasm(undefined);
});

/** A module that throws `thrown` from every call. */
function throwing(thrown: unknown) {
    const fails = (): never => {
        throw thrown;
    };
    return {
        ...fake(),
        tokenMint: fails,
        tokenRead: fails,
        tokenRandom: fails,
        codeMint: fails,
        codeKept: fails,
        codeHolds: fails,
        totpCode: fails,
        totpCheck: fails,
    };
}

test('every vector is answered through the module, and each reaches it', async () => {
    const count = counted({ ...fake() });
    expect(await useWasm(count.module)).toBe(true);
    expect(whyNot()).toBeUndefined();
    const all = cases().filter((vector) => !String(vector.input['kind']).startsWith('hash'));
    expect(all.length).toBeGreaterThan(100);
    expect(await failures(all, reaching(count, answer))).toEqual([]);
});

test('a module of another version is refused, and the own code answers', async () => {
    expect(await useWasm(fake('0.0.0-other'))).toBe(false);
    expect(whyNot()).toContain('0.0.0-other');
    const minted = await Signing.hmac('k1', KEY).mint(NOW, { purpose: 'invite', lasts: 60 });
    expect(minted.token.expose()).toMatch(/^llt1\./u);
});

test('what no token lasts and no clock reads is handed as what the module refuses', async () => {
    const module = fake();
    expect(await useWasm(module)).toBe(true);
    const signing = Signing.hmac('k1', KEY);
    await expect(signing.mint(NOW, { purpose: 'invite', lasts: Number.NaN })).rejects.toThrow(
        new TokenError('bad_lasts'),
    );
    const never = new StoppedClock(new Date(Number.NaN));
    await expect(signing.mint(never, { purpose: 'invite', lasts: 60 })).rejects.toThrow(
        new TokenError('bad_time'),
    );
    const failing = () => {
        throw new Error('no random');
    };
    await expect(signing.mint(NOW, { purpose: 'invite', lasts: 60 }, failing)).rejects.toThrow(
        new TokenError('unrandom'),
    );
    expect(() => Token.random(failing)).toThrow(new TokenError('unrandom'));
    const codes = Codes.of(KEY);
    await expect(codes.mint('sign-in', 'ada', failing)).rejects.toThrow(new TokenError('unrandom'));
    expect(module.asked).toHaveLength(4);
});

test('a code minted through the module is kept and holds as the own code keeps it', async () => {
    expect(await useWasm(fake())).toBe(true);
    const codes = Codes.of(KEY);
    const { code, kept } = await codes.mint('sign-in', 'ada');
    expect((await codes.kept('sign-in', 'ada', code.expose())).equals(kept)).toBe(true);
    expect(await codes.holds(kept, 'sign-in', 'ada', code.expose())).toBe(true);
    expect(await codes.holds(kept, 'sign-in', 'bob', code.expose())).toBe(false);
});

test("the module's refusals are read as the package's, and what is none of its kinds is not", async () => {
    const codes = Codes.of(KEY);
    const kept = await codes.kept('sign-in', 'ada', '123456');
    expect(await useWasm(throwing({ kind: 'expired', message: 'expired' }))).toBe(true);
    await expect(codes.kept('sign-in', 'ada', '123456')).rejects.toThrow(new TokenError('expired'));
    expect(() => Token.random()).toThrow(new TokenError('expired'));
    expect(await useWasm(throwing({ kind: 'request', message: 'no JSON' }))).toBe(true);
    await expect(codes.holds(kept, 'sign-in', 'ada', '123456')).rejects.toThrow(TypeError);
    const other = { kind: 'other', message: 'what' };
    expect(await useWasm(throwing(other))).toBe(true);
    await expect(codes.mint('sign-in', 'ada')).rejects.toBe(other);
});
