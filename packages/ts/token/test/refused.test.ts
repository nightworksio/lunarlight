// A signer or a verifier that fails is `crypto`, whatever it threw: what the host's means said is
// in the message, never the key.
import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { SharedKey } from '@nightworksio/lunarlight-crypto';
import { SecretBytes } from '@nightworksio/lunarlight-secret';
import { expect, test, vi } from 'vitest';

import { Keys, Signing, TokenError } from '../src/index.ts';

vi.mock('@nightworksio/lunarlight-crypto-rustcrypto', () => ({
    sign: () => Promise.reject(new Error('the signer is gone')),
    verify: () => Promise.reject(new Error('the verifier is gone')),
}));

const key = SharedKey.of(new SecretBytes(new Uint8Array(32).fill(7), 'TOKEN_KEY'));
const clock = new StoppedClock(new Date(1_800_000_000_000));
/** A token of the form, its signature 32 bytes, signed by nothing. */
const FORGED = `llt1.k1.invite.1800000000.1800086400.AAAAAAAAAAAAAAAAAAAAAA..${'A'.repeat(43)}`;

test('a signer that fails mints nothing, as crypto', async () => {
    const minting = Signing.hmac('k1', key).mint(
        clock,
        { purpose: 'invite', lasts: 60 },
        (into) => {
            into.fill(1);
        },
    );
    await expect(minting).rejects.toThrow(new TokenError('crypto', 'Error: the signer is gone'));
});

test('a verifier that fails reads nothing, as crypto', async () => {
    const reading = Keys.none().hmac('k1', key).read(clock, FORGED, { purpose: 'invite' });
    await expect(reading).rejects.toMatchObject({ kind: 'crypto' });
});
