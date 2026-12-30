import { cut, lower, sha256 } from '@nightworksio/lunarlight-shared';
import { hex } from '@nightworksio/lunarlight-encoding';
import type { Clock } from '@nightworksio/lunarlight-clock';
import { instant } from '@nightworksio/lunarlight-openid/token';

import { type Algorithm, type Row, type Scheme, type Vendor, row } from './catalogue.ts';
import {
    type Claim,
    type Delivery,
    type Key,
    addressed,
    all,
    bodyHash,
    bounded,
    claimed,
    content,
    exposed,
    keyBytes,
    one,
    trimmed,
} from './delivery.ts';
import { Refused, outside } from './refused.ts';
import { holds } from './signature.ts';
import type { Verified } from './verified.ts';

/**
 * Verifies that `delivery` is from the vendor `scheme` names or describes.
 *
 * What was proven is in the answer, and it is not the same for every vendor: see
 * {@link Verified}.
 *
 * @throws {@link Refused}, which says why the delivery is refused.
 */
export async function verify(scheme: Vendor | Scheme, delivery: Delivery): Promise<Verified> {
    const [name, listed] = row(scheme);
    const vendor = bounded(listed, delivery);
    // Read once, because what a caller can be iterated over may be so only once.
    const headers = Array.from(delivery.headers);
    const received = { ...delivery, headers, body: bytes(delivery.body) };
    if (delivery.keys.length === 0) {
        throw new Refused('no_key');
    }
    if (!delivery.sent && addressed(vendor)) {
        throw new Refused('unaddressed');
    }
    const claim = claimed(vendor, received);
    const digest = vendor.content.includes('fields') ? bodyHash(delivery.sent) : undefined;
    if (digest !== undefined && lower(digest) !== hex(sha256(received.body))) {
        throw new Refused('wrong_signature');
    }
    const [algorithm, keys] = chosen(vendor, received);
    return proven(name, { ...vendor, algorithm }, received, claim, keys);
}

/** The body, which a framework may have made something else of than its types say. */
function bytes(body: unknown): Uint8Array<ArrayBuffer> {
    if (!ArrayBuffer.isView(body)) {
        throw new TypeError('the body of a delivery is verified as the bytes that were received');
    }
    // A copy, so that nothing can change it between one check and the next.
    return new Uint8Array(new Uint8Array(body.buffer, body.byteOffset, body.byteLength));
}

/**
 * The algorithm, and the keys that may have signed the delivery.
 *
 * A vendor that lets its customer choose them names both in a header. The header is not
 * signed, and it only narrows the choice: the key it names still has to have made the
 * signature.
 */
function chosen(
    { algorithm, settings: header }: Row,
    { headers, keys }: Delivery,
): [Algorithm, readonly Key[]] {
    if (header === undefined) {
        return [algorithm, keys];
    }
    const settings = all(headers, header).length === 0 ? undefined : trimmed(one(headers, header));
    const named = (wanted: string) =>
        settings?.map((entry) => cut(entry, '=')).find((pair) => pair?.[0] === wanted)?.[1];
    const id = named('key');
    const known = keys.filter((key) => key.id === id);
    const hash = settings === undefined ? algorithm : HASHES.get(named('algorithm'));
    if (hash === undefined) {
        throw new Refused('algorithm');
    }
    if (known.length === 0) {
        throw new Refused('unknown_key');
    }
    return [hash, known];
}

const HASHES: ReadonlyMap<string | undefined, Algorithm> = new Map([
    ['HMAC_SHA1', 'SHA-1'],
    ['HMAC_SHA256', 'SHA-256'],
]);

/** What the first of `keys` proves that made one of the signatures. */
async function proven(
    name: string,
    vendor: Row,
    delivery: Delivery,
    claim: Claim,
    keys: readonly Key[],
): Promise<Verified> {
    let usable = true;
    for (const key of keys) {
        const secret = keyBytes(vendor.key, exposed(key));
        const signed = content(vendor, delivery, claim, key);
        if (!secret || !signed) {
            usable = false;
            continue;
        }
        const made = await Promise.all(
            claim.signatures.map((signature) => holds(vendor.algorithm, secret, signed, signature)),
        );
        if (made.includes(true)) {
            const until = accepted(vendor, claim, delivery.clock);
            const proof = vendor.algorithm === 'token' ? 'presented' : 'signed';
            // Without an id, a delivery is known by what was signed and not by its signature:
            // one signed with two keys has two signatures, and sending the other would make
            // it a new delivery.
            const id = claim.id ?? (proof === 'signed' ? hex(sha256(signed)) : undefined);
            return {
                scheme: name,
                proof,
                id: id === undefined ? null : `${name}:${id}`,
                until,
                key: key.id ?? null,
                digest: hex(sha256(delivery.body)),
            };
        }
    }
    throw new Refused(usable ? 'wrong_signature' : 'unusable_key');
}

/**
 * When the signed time stops being accepted, if there is one.
 *
 * It is judged once it is known to be the vendor's, so a refusal for it always means a clock
 * or a replay.
 */
function accepted({ time }: Row, { at }: Claim, clock: Clock): Date | null {
    if (!time || at === undefined) {
        return null;
    }
    // A time that is no time is the earliest there is, and so outside of every tolerance, with
    // every signed time ahead of it.
    const since = instant(clock.now()) - at;
    if (since > time.tolerance) {
        throw outside('expired');
    }
    if (since < -time.tolerance) {
        throw outside('issued_ahead');
    }
    return new Date(at + time.tolerance);
}
