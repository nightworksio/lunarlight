// The sending side, held by the vectors that verify: every delivery a vector accepts as signed is
// signed again, with each of its keys, at the time it carries, and the headers that come out are
// verified as the vector's own were, to the same answer. For the two schemes signed with Ed25519,
// whose vectors hold public keys alone, it is signed with the key of the first example of RFC
// 8032, and verified with its public half.

import { base64, fromHex } from '@nightworksio/lunarlight-encoding';
import { Secret } from '@nightworksio/lunarlight-secret';

import {
    type Fields,
    type Vector,
    fields,
    list,
    optional,
    sorted,
    text,
} from '../../tools/vectors.ts';
import { PrivateKey, type SignedHeaders, Unsigned, sign, vendors } from '../src/index.ts';
import { answer, body, headers, scheme } from './answer.ts';

/** The secret key and the public key of RFC 8032's first example. */
const SEED = '9d61b19deffd5a60ba844af492ec2cc44449c5697b326919703bac031cae7f60';
const PUBLIC = 'd75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a';

/** The schemes signed with Ed25519, whose vectors hold public keys. */
const ED25519: readonly string[] = ['discord', 'standard_webhooks_asymmetric'];

/** The bytes `hex` writes, as the package reads a key written in hexadecimal. */
function bytesOf(hex: string): Uint8Array {
    return fromHex(hex) ?? new Uint8Array();
}

/** RFC 8032's first key, as the PEM of its PKCS#8. */
export const PRIVATE_PEM: string = [
    '-----BEGIN PRIVATE KEY-----',
    base64(bytesOf(`302e020100300506032b657004220420${SEED}`)),
    '-----END PRIVATE KEY-----',
].join('\n');

/**
 * The time a delivery's headers carry, as Unix seconds or, where it is too large to be seconds,
 * milliseconds: in a header of its own, as a `t=` entry, or before a `;`.
 */
function signedAt(carried: readonly (readonly [string, string])[]): Date | undefined {
    const digits = (written: string | undefined) =>
        written !== undefined && /^\d+$/.test(written) ? Number(written) : undefined;
    for (const [name, value] of carried) {
        const found = name.toLowerCase().includes('timestamp')
            ? digits(value)
            : (value
                  .split(',')
                  .map((entry) => entry.trim())
                  .filter((entry) => entry.startsWith('t='))
                  .map((entry) => digits(entry.slice(2)))
                  .find((one) => one !== undefined) ??
              (value.includes(';') ? digits(value.slice(0, value.indexOf(';'))) : undefined));
        if (found !== undefined) {
            return new Date(found > 100_000_000_000 ? found : found * 1000);
        }
    }
    return undefined;
}

/** The name a vector's scheme has: its vendor's, or the header of one it describes. */
function nameOf(input: Fields): string {
    const described = scheme(input);
    return typeof described === 'string' ? described : described.header;
}

/** The delivery of `input` signed again, each time with the keys it is to be verified with. */
async function signedAgain(input: Fields): Promise<[SignedHeaders, unknown][]> {
    const carried = headers(input);
    const now = new Date(text(input['now']));
    const id = carried.find(([name]) => name.toLowerCase() === 'webhook-id')?.[1];
    const [method, url] = [optional(input['method']), optional(input['url'])];
    const outgoing = {
        body: body(input),
        at: signedAt(carried) ?? now,
        id,
        sent: method === undefined || url === undefined ? undefined : { method, url },
    };
    const name = nameOf(input);
    if (ED25519.includes(name)) {
        const keyId = list(input['keys'])
            .map((key) => optional(fields(key)['id']))
            .find((one) => one !== undefined);
        const shown = name === 'discord' ? PUBLIC : `whpk_${base64(bytesOf(PUBLIC))}`;
        const written = await sign(
            scheme(input),
            new PrivateKey(Secret.of(PRIVATE_PEM), keyId),
            outgoing,
        );
        return [[written, [{ secret: shown, id: keyId }]]];
    }
    const again: [SignedHeaders, unknown][] = [];
    for (const given of list(input['keys'])) {
        const { secret, id: keyId } = fields(given, ['secret', 'id']);
        const key = { secret: Secret.of(text(secret)), id: optional(keyId) };
        try {
            again.push([await sign(scheme(input), key, outgoing), input['keys']]);
        } catch (error) {
            if (!(error instanceof Unsigned) || error.kind !== 'unusable_key') {
                throw error;
            }
        }
    }
    return again;
}

/** `answer` with no key named in what it accepts. */
function keyless(answer: unknown): unknown {
    const ok = (answer as { readonly ok?: unknown }).ok;
    if (typeof ok !== 'object' || ok === null) {
        return answer;
    }
    const rest = Object.entries(ok).filter(([name]) => name !== 'key');
    return { ...(answer as object), ok: Object.fromEntries(rest) };
}

/** What went wrong in signing every signed delivery of `vectors` again, as sentences. */
export async function signingFailures(vectors: readonly Vector[]): Promise<string[]> {
    const failed: string[] = [];
    const signed = new Set<string>();
    const reproduced = new Set<string>();
    for (const { path, input, expect } of vectors) {
        const ok = (expect as { readonly ok?: { readonly proof?: unknown } }).ok;
        const byKey = input['openid'] === undefined && input['id_token'] === undefined;
        if (ok?.proof !== 'signed' || !byKey) {
            continue;
        }
        const name = nameOf(input);
        const carried = headers(input);
        let again: [SignedHeaders, unknown][];
        try {
            again = await signedAgain(input);
        } catch (error) {
            failed.push(`${path}: ${String(error)}`);
            continue;
        }
        if (again.length === 0) {
            failed.push(`${path}: no key signs it`);
        }
        for (const [written, keys] of again) {
            let answered: unknown;
            try {
                answered = { ok: await answer({ ...input, headers: written, keys }) };
            } catch (error) {
                answered = { error: String(error) };
            }
            // The keys it is signed again with are this test's own, so the key that held is not
            // the vector's to say.
            if (sorted(keyless(answered)) !== sorted(keyless(expect))) {
                failed.push(`${path}: signed again, it answered ${JSON.stringify(answered)}`);
            }
            signed.add(name);
            const same = written.every(([header, value]) =>
                carried.some(
                    ([own, its]) => own.toLowerCase() === header.toLowerCase() && its === value,
                ),
            );
            if (same) {
                reproduced.add(name);
            }
        }
    }
    for (const vendor of vendors) {
        try {
            await sign(
                vendor,
                { secret: Secret.of('x') },
                { body: new Uint8Array(), at: new Date(0) },
            );
        } catch (error) {
            if (error instanceof Unsigned && error.kind === 'presented') {
                continue;
            }
        }
        if (!signed.has(vendor)) {
            failed.push(`${vendor} is signed by no vector`);
        } else if (!ED25519.includes(vendor) && !reproduced.has(vendor)) {
            failed.push(`${vendor} is signed as no vector carries it`);
        }
    }
    return failed;
}
