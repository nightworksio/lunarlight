// A module required: the package's own code never answers in its place. The requirement stays for as
// long as the package is loaded, so these run in a file of their own, in the order written.
import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { Secret } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import {
    ModuleRequired,
    checkIdToken,
    requireWasm,
    screenIdToken,
    useWasm,
    whyNot,
} from '../src/index.ts';
import { VERSION } from '../src/wasm.ts';

const screen = {
    token: Secret.of('t'),
    clock: new StoppedClock(new Date('2026-01-01T00:00:00Z')),
    issuers: ['i'],
    audiences: ['a'],
};

/** A module that carries openid, and answers every call it is asked. */
const module = {
    versions: () => JSON.stringify({ openid: VERSION }),
    openidCheck: () => ({
        said: () => JSON.stringify({ issuer: 'i', subject: 's' }),
        claim: () => undefined,
        id: () => 'openid:ab',
        until: () => '2026-01-01T00:06:00Z',
    }),
    openidScreen: () => JSON.stringify({ issuer: 'i', key_id: null }),
};

test('a module that is refused where one is required is thrown at, and so is every call', async () => {
    await expect(requireWasm({ versions: () => '{}' })).rejects.toThrow(ModuleRequired);
    await expect(checkIdToken({ ...screen, jwks: null })).rejects.toThrow(
        'the module is required for openid, and the module exports no openidCheck',
    );
    expect(() => screenIdToken(screen)).toThrow(ModuleRequired);
});

test('a module that carries openid is taken, and answers', async () => {
    expect(await useWasm(module, { required: true })).toBe(true);
    expect(whyNot()).toBeUndefined();
    expect((await checkIdToken({ ...screen, jwks: null })).id).toBe('openid:ab');
    expect(screenIdToken(screen)).toEqual({ issuer: 'i', keyId: undefined });
});

test('the requirement stays where no module is given after', async () => {
    expect(await useWasm(undefined)).toBe(false);
    await expect(checkIdToken({ ...screen, jwks: null })).rejects.toThrow(ModuleRequired);
    expect(() => screenIdToken(screen)).toThrow(ModuleRequired);
});
