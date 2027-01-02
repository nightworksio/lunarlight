// A signer or a verifier that fails is `crypto`, whatever it threw: what the host's means said is
// in the message, never the key.
import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { CryptoError, SharedKey, jwtHeader, signingInput } from '@nightworksio/lunarlight-crypto';
import { utf8 } from '@nightworksio/lunarlight-shared';
import { SecretBytes } from '@nightworksio/lunarlight-secret';
import { expect, test, vi } from 'vitest';

import { unsignable } from '../src/error.ts';
import { Keys, Signing, TokenError } from '../src/index.ts';

vi.mock('@nightworksio/lunarlight-crypto-rustcrypto', () => ({
    sign: () => Promise.reject(new Error('the signer is gone')),
    verify: () => Promise.reject(new Error('the verifier is gone')),
}));

const key = SharedKey.of(new SecretBytes(new Uint8Array(32).fill(7), 'TOKEN_KEY'));
const clock = new StoppedClock(new Date(1_800_000_000_000));
/** A token of `claims` whose signature is 32 bytes, signed by nothing. */
const forged = (claims: string): string =>
    `${signingInput(utf8(jwtHeader('HmacSha256', 'k1', 'invite+jwt')), utf8(claims))}.${'A'.repeat(43)}`;
/** An invite of the form, signed by nothing. */
const FORGED = forged('{"exp":1800086400,"iat":1800000000,"jti":"a"}');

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

test('what refuses a key says so by its id, and in the words it is thrown with', () => {
    const refused = new CryptoError('refused', 'TOKEN_KEY');
    const error = unsignable(refused);
    expect(error.kind).toBe('crypto');
    expect(error.message).toBe(`the key could not sign or check the token: ${String(refused)}`);
    expect(JSON.parse(JSON.stringify(error.said))).toEqual({
        id: 'token.thrown.crypto_named',
        arguments: { error: 'CryptoError', reason: null },
    });
    expect(error.said.given[1]?.argument).toMatchObject({
        value: { id: 'crypto.failure.refused' },
    });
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

test('what a token claims is not read before the verifier is asked', async () => {
    const reading = Keys.none().hmac('k1', key).read(clock, forged('{'), { purpose: 'invite' });
    await expect(reading).rejects.toMatchObject({ kind: 'crypto' });
});
