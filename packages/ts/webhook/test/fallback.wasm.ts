// A module that does not match the package is refused, and the package's own code answers every
// vector without calling into it. A module that verifies and does not check an ID token or sign is
// used for the one, and the package's own code, and openid's, answer every vector of an ID token and
// of signing.
import { expect, test } from 'vitest';

import { vectorsOf } from '../../tools/files.ts';
import { built, counted, passing, versioned, without } from '../../tools/module.ts';
import { failures } from '../../tools/vectors.ts';
import { useWasm, whyNot, whyNotCheckingIdTokens, whyNotSigning } from '../src/index.ts';
import { answer, places } from './answer.ts';

const module = await built('webhook');

test('a module of another version is refused, and every vector is answered without it', async () => {
    const count = counted(versioned(module, '0.0.0-other'));
    expect(await useWasm(count.module)).toBe(false);
    expect(await failures(vectorsOf('webhook'), passing(count, answer), places)).toEqual([]);
});

test('a module without the verifier is refused', async () => {
    for (const name of ['verify', 'verifyToken', 'once', 'versions']) {
        expect(await useWasm(without(module, name))).toBe(false);
    }
    expect(await useWasm(await built('redact'))).toBe(false);
    expect(await useWasm(module)).toBe(true);
});

test('a module built without webhook-id-token verifies, and the package checks an ID token', async () => {
    const count = counted(module);
    expect(await useWasm(count.module)).toBe(true);
    expect(whyNot()).toBeUndefined();
    expect(whyNotCheckingIdTokens()).toBe(
        'the module exports no checkBotFramework: it is not started, or was built without webhook-id-token',
    );
    const tokens = vectorsOf('webhook').filter(
        ({ path }) => path.startsWith('id-token/') || path.startsWith('bot-framework/'),
    );
    expect(tokens).not.toEqual([]);
    expect(await failures(tokens, passing(count, answer), places)).toEqual([]);
    expect(await useWasm(await built('webhook-id-token'))).toBe(true);
    expect(whyNotCheckingIdTokens()).toBeUndefined();
});

test('a module built without webhook-sign verifies, and the package signs', async () => {
    const count = counted(module);
    expect(await useWasm(count.module)).toBe(true);
    expect(whyNot()).toBeUndefined();
    expect(whyNotSigning()).toBe(
        'the module exports no sign: it is not started, or was built without webhook-sign',
    );
    const signing = vectorsOf('webhook').filter(({ path }) => path.startsWith('sign/'));
    expect(signing).not.toEqual([]);
    expect(await failures(signing, passing(count, answer), places)).toEqual([]);
    expect(await useWasm(await built('webhook-sign'))).toBe(true);
    expect(whyNotSigning()).toBeUndefined();
});
