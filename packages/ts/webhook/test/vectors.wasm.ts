// Every vector, answered through the wasm module, and each of them reaching it, through a module
// without the check of an ID token too, and every signed delivery signed again through it. The
// vectors of signing are answered by the module that signs. The package's own verifiers and signer,
// and openid's own check of an ID token, are replaced by ones that throw, so no case can be answered
// by them.
import { useWasm as openidUses } from '@nightworksio/lunarlight-openid';
import { expect, test, vi } from 'vitest';

import { vectorsOf } from '../../tools/files.ts';
import { built, counted, reaching } from '../../tools/module.ts';
import { failures } from '../../tools/vectors.ts';
import { useWasm, whyNotCheckingIdTokens, whyNotSigning } from '../src/index.ts';
import { answer, places } from './answer.ts';
import { signingFailures } from './signed.ts';

vi.mock('../src/verify.ts', () => ({
    verify: () => Promise.reject(new Error("the package's own verifier answered")),
}));
vi.mock('../src/openid.ts', async (original) => ({
    ...(await original<typeof import('../src/openid.ts')>()),
    verifyToken: () => Promise.reject(new Error("the package's own token verifier answered")),
}));
vi.mock('../../openid/src/rules.ts', async (original) => ({
    ...(await original<typeof import('../../openid/src/rules.ts')>()),
    checkIdToken: () => Promise.reject(new Error("openid's own ID token check answered")),
    screenIdToken: () => {
        throw new Error("openid's own ID token screen answered");
    },
}));
vi.mock('../src/sign.ts', async (original) => ({
    ...(await original<typeof import('../src/sign.ts')>()),
    sign: () => Promise.reject(new Error("the package's own signer answered")),
}));
// An ID token's delivery is one openid checked and the module did not make, so the package's own
// `once` takes it, as it does in every build: its check reached the module. No other delivery is
// taken by it.
vi.mock('../src/verified.ts', async (original) => {
    const own = await original<typeof import('../src/verified.ts')>();
    return {
        ...own,
        once: (...asked: Parameters<typeof own.once>) =>
            asked[0].id?.startsWith('openid:') === true
                ? own.once(...asked)
                : Promise.reject(new Error("the package's own once answered")),
    };
});
vi.mock('../src/bot-framework.ts', async (original) => ({
    ...(await original<typeof import('../src/bot-framework.ts')>()),
    endorsement: () => {
        throw new Error("the package's own endorsement answered");
    },
}));

/**
 * Whether a vector is of an ID token or of the Bot Framework's, which only a module that checks an
 * ID token answers.
 */
const tokens = ({ path }: { readonly path: string }) =>
    path.startsWith('id-token/') || path.startsWith('bot-framework/');

/** Whether a vector is of signing, which only a module that signs answers. */
const signing = ({ path }: { readonly path: string }) => path.startsWith('sign/');

test('every vector is answered through the module, and each reaches it', async () => {
    const count = counted(await built('webhook-id-token'));
    expect(await useWasm(count.module)).toBe(true);
    // A build with webhook-id-token carries openid, which checks an ID token.
    expect(await openidUses(count.module)).toBe(true);
    expect(whyNotCheckingIdTokens()).toBeUndefined();
    const checked = vectorsOf('webhook').filter((vector) => !signing(vector));
    expect(await failures(checked, reaching(count, answer), places)).toEqual([]);
});

test('every vector of a delivery reaches a module built without webhook-id-token', async () => {
    const count = counted(await built('webhook'));
    expect(await useWasm(count.module)).toBe(true);
    const deliveries = vectorsOf('webhook').filter((vector) => !tokens(vector) && !signing(vector));
    expect(await failures(deliveries, reaching(count, answer), places)).toEqual([]);
});

test('every vector of signing is signed through the module, and each reaches it', async () => {
    const count = counted(await built('webhook-sign'));
    expect(await useWasm(count.module)).toBe(true);
    expect(whyNotSigning()).toBeUndefined();
    const signed = vectorsOf('webhook').filter(signing);
    expect(signed).not.toHaveLength(0);
    expect(await failures(signed, reaching(count, answer), places)).toEqual([]);
});

test('every delivery a vector accepts as signed is signed again through the module', async () => {
    const count = counted(await built('webhook-sign'));
    expect(await useWasm(count.module)).toBe(true);
    expect(whyNotSigning()).toBeUndefined();
    expect(await signingFailures(vectorsOf('webhook'))).toEqual([]);
});
