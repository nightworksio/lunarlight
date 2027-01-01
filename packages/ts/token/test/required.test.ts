// A module required: the package's own code never answers in its place. The requirement stays for as
// long as the package is loaded, so these run in a file of their own, in the order written.
import { SharedKey } from '@nightworksio/lunarlight-crypto';
import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { SecretBytes } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import {
    Codes,
    Hash,
    Keys,
    ModuleRequired,
    Signing,
    Token,
    TokenError,
    Totp,
    requireWasm,
    useWasm,
} from '../src/index.ts';
import { fake } from './fake.ts';

const KEY = SharedKey.of(new SecretBytes(new Uint8Array(32).fill(7), 'KEY'));
/** The hash of `t`, kept before a module is required. */
const KEPT = Hash.of('t');
const NOW = new StoppedClock(new Date(1_800_000_000_000));

test('a module that is refused where one is required is thrown at, and so is every call', async () => {
    await expect(useWasm(fake('0.0.0-other'), { required: true })).rejects.toThrow(ModuleRequired);
    await expect(requireWasm(fake('0.0.0-other'))).rejects.toThrow(ModuleRequired);
    await expect(
        Signing.hmac('k1', KEY).mint(NOW, { purpose: 'invite', lasts: 60 }),
    ).rejects.toThrow('the module is required for token');
    expect(() => Token.random()).toThrow(ModuleRequired);
    expect(() => Hash.of('t')).toThrow(ModuleRequired);
    expect(() => KEPT.holds('t')).toThrow(ModuleRequired);
    await expect(Codes.of(KEY).mint('sign-in', 'ada')).rejects.toThrow(ModuleRequired);
    const totp = Totp.fromBase32('GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ');
    await expect(totp.check(NOW, '123456')).rejects.toThrow(ModuleRequired);
    await expect(totp.code(1)).rejects.toThrow(ModuleRequired);
});

test('a module that is taken answers every call', async () => {
    const module = fake();
    expect(await useWasm(module, { required: true })).toBe(true);
    const minted = await Signing.hmac('k1', KEY).mint(NOW, { purpose: 'invite', lasts: 60 });
    const claims = await Keys.none()
        .hmac('k1', KEY)
        .read(NOW, minted.token.expose(), { purpose: 'invite' });
    expect(claims.hash().equals(minted.hash)).toBe(true);
    expect(module.asked).toHaveLength(2);
    const totp = Totp.fromBase32('GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ').digits(8);
    expect(await totp.check(new StoppedClock(new Date(59_000)), '94287082')).toBe(1);
    expect(module.asked).toHaveLength(3);
    // A step taken that is no step is refused before the module is asked, as the package's own
    // code refuses it: none is handed on as no step taken.
    for (const after of [-1, 1.5, Number.NaN, Infinity, 2 ** 53, '12', null]) {
        await expect(
            totp.check(new StoppedClock(new Date(59_000)), '94287082', after as number),
        ).rejects.toThrow(new TokenError('bad_step'));
        await expect(totp.code(after as number)).rejects.toThrow(new TokenError('bad_step'));
    }
    expect(module.asked).toHaveLength(3);
    expect(await totp.check(new StoppedClock(new Date(59_000)), '94287082', 1)).toBeUndefined();
    expect(module.asked).toHaveLength(4);
    expect(Hash.of('t').equals(KEPT)).toBe(true);
    expect([KEPT.holds('t'), KEPT.holds('u')]).toEqual([true, false]);
    expect(module.asked.slice(4)).toEqual([
        { token: { secret: 0 } },
        { token: { secret: 0 }, written: KEPT.toString() },
        { token: { secret: 0 }, written: KEPT.toString() },
    ]);
});

test('the requirement stays where no module is given after', async () => {
    expect(await useWasm(undefined)).toBe(false);
    const thrown = (() => {
        try {
            return Token.random();
        } catch (error) {
            return error;
        }
    })();
    expect(thrown).toBeInstanceOf(ModuleRequired);
    expect(thrown).not.toBeInstanceOf(TokenError);
});
