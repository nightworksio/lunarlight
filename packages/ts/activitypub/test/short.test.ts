// A signer that answers an ECDSA signature of another length than its curve's is refused as the
// implementation's fault, never answered as a signature of nothing.
import { Secret } from '@nightworksio/lunarlight-secret';
import { expect, test, vi } from 'vitest';

import { ActivityPubError, signing } from '../src/index.ts';
import { sign } from '../src/keys.ts';

vi.mock('@nightworksio/lunarlight-crypto-rustcrypto', async (original) => ({
    ...(await original<object>()),
    sign: () => Promise.resolve(new Uint8Array(63)),
}));

/** The PKCS #8 PEM of a new P-256 key. */
async function p256(): Promise<string> {
    const keys = (await crypto.subtle.generateKey({ name: 'ECDSA', namedCurve: 'P-256' }, true, [
        'sign',
        'verify',
    ])) as CryptoKeyPair;
    const der = new Uint8Array(await crypto.subtle.exportKey('pkcs8', keys.privateKey));
    const lines = btoa(String.fromCharCode(...der)).match(/.{1,64}/g) ?? [];
    return `-----BEGIN PRIVATE KEY-----\n${lines.join('\n')}\n-----END PRIVATE KEY-----\n`;
}

test('an ECDSA signature short of its curve is refused as crypto', async () => {
    const key = await signing(Secret.of(await p256()));
    const signed = sign(key, 'date: Fri, 15 Jan 2027 08:00:00 GMT');
    await expect(signed).rejects.toBeInstanceOf(ActivityPubError);
    await expect(signed).rejects.toMatchObject({ reason: 'signature', kind: 'crypto' });
});
