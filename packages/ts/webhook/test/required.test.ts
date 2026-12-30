// A module required: the package's own code never answers in its place. The requirement stays for as
// long as the package is loaded, so these run in a file of their own, in the order written.
import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { Secret } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import {
    ModuleRequired,
    botFrameworkEndorsement,
    requireWasm,
    sign,
    useWasm,
    verify,
    verifyBotFramework,
    whyNotCheckingIdTokens,
    whyNotSigning,
} from '../src/index.ts';
import { VERSION } from '../src/wasm.ts';

const NOW = new Date('2026-01-01T00:00:00Z');
const body = Uint8Array.of(0x61);
const shared = { secret: Secret.of('k'), id: 'k1' };
const delivery = {
    headers: [['x', 'y']] as [string, string][],
    body,
    keys: [{ secret: Secret.of('s'), id: 'k' }],
    clock: new StoppedClock(NOW),
};

/** A module that verifies, carrying `parts` beside, and answers every call it is asked. */
function module(...parts: string[]) {
    const versions = Object.fromEntries(['webhook', ...parts].map((part) => [part, VERSION]));
    const handle = { proven: () => JSON.stringify({ proof: 'signed', id: 'acme:1', until: null }) };
    return {
        versions: () => JSON.stringify(versions),
        verify: () => handle,
        verifyToken: () => handle,
        once: () => Promise.resolve(handle),
        release: () => Promise.resolve(),
        sign: () => JSON.stringify([['x-signature', 'v1=00']]),
    };
}

test('a module whose verifier is refused where one is required is thrown at, and so is every call', async () => {
    await expect(requireWasm({ versions: () => '{}' })).rejects.toThrow(ModuleRequired);
    await expect(verify('stripe', delivery)).rejects.toThrow(
        'the module is required for webhook, and the module exports no verify',
    );
    await expect(sign('stripe', shared, { body, at: NOW })).rejects.toThrow(ModuleRequired);
});

test('a module that verifies and signs is taken, and what it leaves out throws where it is called', async () => {
    expect(await useWasm(module('webhook-sign'), { required: true })).toBe(true);
    expect(await sign('stripe', shared, { body, at: NOW })).toEqual([['x-signature', 'v1=00']]);
    expect(whyNotSigning()).toBeUndefined();
    expect(whyNotCheckingIdTokens()).toContain('webhook-id-token');
    await expect(
        verifyBotFramework({
            headers: [['authorization', 'Bearer t']],
            clock: new StoppedClock(NOW),
            jwks: { keys: [] },
            channel: 'msteams',
            appId: 'bot',
        }),
    ).rejects.toThrow(ModuleRequired);
    expect(() => botFrameworkEndorsement({ keys: [] }, 'msteams')).toThrow(ModuleRequired);
});

test('the requirement stays where no module is given after', async () => {
    expect(await useWasm(undefined)).toBe(false);
    await expect(verify('stripe', delivery)).rejects.toThrow(ModuleRequired);
    await requireWasm(module());
    await expect(sign('stripe', shared, { body, at: NOW })).rejects.toThrow(
        'the module is required for webhook-sign',
    );
});
