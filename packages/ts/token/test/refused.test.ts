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

test('a signature of another length than its key makes is refused without asking the verifier', async () => {
    const short = `${FORGED.slice(0, FORGED.lastIndexOf('.'))}.${'A'.repeat(42)}`;
    const reading = Keys.none().hmac('k1', key).read(clock, short, { purpose: 'invite' });
    await expect(reading).rejects.toMatchObject({ kind: 'bad_signature' });
});

test('a key is held for no longer than it is checked', () => {
    const exposed = vi.spyOn(SharedKey.prototype, 'exposeBytes');
    Signing.hmac('k1', key);
    expect(exposed).toHaveBeenCalled();
    for (const { value } of exposed.mock.results) {
        expect([...(value as Uint8Array)]).toEqual(new Array<number>(32).fill(0));
    }
    exposed.mockRestore();
});

test('a verifier that fails reads nothing, as crypto', async () => {
    const reading = Keys.none().hmac('k1', key).read(clock, FORGED, { purpose: 'invite' });
    await expect(reading).rejects.toMatchObject({ kind: 'crypto' });
});

test('a subject that is no base64url, no UTF-8 or too long is malformed before the verifier is asked', async () => {
    const [head, tail] = FORGED.split('..') as [string, string];
    for (const subject of ['!!', '_w', 'A'.repeat(172)]) {
        const written = `${head}.${subject}.${tail}`;
        const reading = Keys.none().hmac('k1', key).read(clock, written, { purpose: 'invite' });
        await expect(reading, subject).rejects.toMatchObject({ kind: 'malformed' });
    }
    // A subject of the most bytes is read, and the verifier is asked.
    const most = `${head}.${'A'.repeat(171)}.${tail}`;
    const reading = Keys.none().hmac('k1', key).read(clock, most, { purpose: 'invite' });
    await expect(reading).rejects.toMatchObject({ kind: 'crypto' });
});
