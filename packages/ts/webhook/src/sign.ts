// The sending side: a delivery signed under a vendor's scheme, as that vendor would sign it.

import { type Bytes, base64, fromBase64 } from '@nightworksio/lunarlight-bytes';
import type { Secret } from '@nightworksio/lunarlight-secret';

import { hex } from './bytes.ts';
import {
    type Algorithm,
    type Carried,
    type Row,
    type Scheme,
    type Vendor,
    row,
} from './catalogue.ts';
import { instant } from './clock.ts';
import { type Key, type Sent, content, exposed, keyBytes, namesASignature } from './delivery.ts';
import { sha256 } from './signature.ts';

/** What a delivery sends that its signature may cover. */
export interface Outgoing {
    readonly body: Uint8Array;
    /** When it is signed, which is when it is sent: a receiver refuses one signed too long before. */
    readonly at: Date;
    /**
     * The id a scheme that signs one signs, such as Standard Webhooks' `webhook-id`. A receiver
     * tells a delivery sent again by it, so it is the same each time one is sent again.
     */
    readonly id?: string | undefined;
    /** The method and the address it is sent to, for a scheme that signs them. */
    readonly sent?: Sent | undefined;
}

/**
 * A private key, for a scheme that signs with one: an Ed25519 key in PKCS#8, in the PEM block
 * `-----BEGIN PRIVATE KEY-----` writes. It is held as a `Secret`, so nothing that prints or
 * logs it shows the key.
 */
export interface PrivateKey {
    readonly pem: Secret;
    /**
     * The id the signature covers where the scheme signs one, such as the endpoint id of the
     * asymmetric Standard Webhooks.
     */
    readonly id?: string | undefined;
}

/**
 * The key a delivery is signed with: a secret both sides hold, written as the scheme writes its
 * keys, exactly as the receiver is handed it, or a private key.
 */
export type SendingKey = Key | PrivateKey;

/**
 * The headers that carry a delivery's signature, and the time and the id it covers, each as its
 * name and its value, in the order they are sent. They can be handed to `verify` as they are.
 */
export type SignedHeaders = readonly (readonly [string, string])[];

const MESSAGES = {
    presented: 'the scheme signs nothing',
    wrong_key: 'the key is not of the kind the scheme signs with',
    unusable_key: 'the key cannot be used',
    unaddressed: 'the scheme signs the address, and none was given',
    no_id: 'the scheme signs an id, and none that can be signed was given',
    no_key_id: 'the scheme signs the id of the key, and the key has none',
    time: 'the time is before 1970',
    encoding: 'the scheme writes its signature as text',
    label: 'the scheme names its signatures by a label no delivery can carry',
} as const;

/** The kind of a refusal to sign: the name it has in every language. */
export type UnsignedKind = keyof typeof MESSAGES;

/** Every kind of refusal to sign. */
export const UNSIGNED_KINDS: readonly UnsignedKind[] = Object.keys(MESSAGES) as UnsignedKind[];

/**
 * Why a delivery cannot be signed under a scheme. It names no key, and nothing the delivery
 * holds.
 */
export class Unsigned extends Error {
    override readonly name = 'Unsigned';
    readonly kind: UnsignedKind;

    constructor(kind: UnsignedKind) {
        super(MESSAGES[kind]);
        this.kind = kind;
    }
}

/** The PEM block a PKCS#8 private key is written in. */
const BEGIN = '-----BEGIN PRIVATE KEY-----';
const END = '-----END PRIVATE KEY-----';

/** The header of settings a key with an id writes, and the hash it signs with then. */
const NAMED_KEY = 'HMAC_SHA256';

/**
 * The headers that sign `outgoing` under `scheme` with `key`, as the vendor the scheme describes
 * would send them.
 *
 * It is the other side of `verify`: whatever this signs, that accepts with the same key, at the
 * same time. Where a vendor sends a signature in two headers, both are written: Forgejo writes
 * Gitea's beside its own. A Twilio key with an id is a shared key, which Twilio signs with
 * HMAC-SHA256 and names in a header of settings.
 *
 * @throws {@link Unsigned}, where the scheme signs nothing, the key does not fit it, or the
 * delivery lacks what it signs.
 */
export async function sign(
    scheme: Vendor | Scheme,
    key: SendingKey,
    outgoing: Outgoing,
): Promise<SignedHeaders> {
    const [, vendor] = row(scheme);
    const body = bodyOf(outgoing.body);
    if (vendor.algorithm === 'token') {
        throw new Unsigned('presented');
    }
    const time = timeOf(vendor, outgoing.at);
    const addressed = vendor.content.some(
        (part) => part === 'method' || part === 'url' || part === 'decoded url',
    );
    if (outgoing.sent === undefined && addressed) {
        throw new Unsigned('unaddressed');
    }
    const id = vendor.id === undefined ? undefined : idOf(outgoing.id);
    const [signature, settings] = await signed(vendor, key, { ...outgoing, body }, time, id);
    const written = encoded(vendor.encoding, signature);
    const headers: [string, string][] = carrying(vendor.carried, time, written);
    if (vendor.time?.header !== undefined) {
        headers.push([vendor.time.header, time]);
    }
    if (vendor.id !== undefined && id !== undefined) {
        headers.push([vendor.id, id]);
    }
    if (settings !== undefined) {
        headers.push(settings);
    }
    return headers;
}

/** The body, which a caller without types may have made something else of. */
export function bodyOf(body: unknown): Uint8Array<ArrayBuffer> {
    if (!ArrayBuffer.isView(body)) {
        throw new TypeError('a delivery is signed over the bytes of its body');
    }
    return new Uint8Array(new Uint8Array(body.buffer, body.byteOffset, body.byteLength));
}

/** The time `at` as the scheme writes it, or nothing where it signs none. */
function timeOf({ time }: Row, at: Date): string {
    if (time === undefined) {
        return '';
    }
    const millis = instant(at);
    const count = time.unit === 'seconds' ? Math.trunc(millis / 1000) : millis;
    if (count < 0) {
        throw new Unsigned('time');
    }
    // Half a second before 1970 is second 0, as the Rust crate's clock counts: `String(-0)` is `0`.
    return String(count);
}

/** The id a scheme signs. One that is empty, or holds a full stop, would cover another time. */
function idOf(id: string | undefined): string {
    if (typeof id !== 'string' || id === '' || id.includes('.')) {
        throw new Unsigned('no_id');
    }
    return id;
}

/** The signature, and the header of settings that names the key, where the scheme has one. */
async function signed(
    vendor: Row,
    key: SendingKey,
    { body, sent }: Outgoing,
    time: string,
    id: string | undefined,
): Promise<[Bytes, [string, string] | undefined]> {
    const claim = { signatures: [], time, ...(id === undefined ? {} : { id }) };
    const delivery = { headers: [], body, keys: [], now: new Date(0), sent };
    const hmac = vendor.algorithm === 'SHA-1' || vendor.algorithm === 'SHA-256';
    if ('pem' in key) {
        if (hmac) {
            throw new Unsigned('wrong_key');
        }
        const covered = content(vendor, delivery, claim, { secret: key.pem, id: key.id });
        if (covered === undefined) {
            throw new Unsigned('no_key_id');
        }
        const message = vendor.algorithm === 'Ed25519' ? covered : await sha256(covered);
        return [await ed25519(key.pem, message), undefined];
    }
    if (!hmac) {
        throw new Unsigned('wrong_key');
    }
    const secret = keyBytes(vendor.key, exposed(key));
    if (secret === undefined) {
        throw new Unsigned('unusable_key');
    }
    // A key with an id is named in the header of settings, where the scheme has one, and signs
    // with the hash that names.
    const settings: [string, string] | undefined =
        vendor.settings !== undefined && key.id !== undefined
            ? [vendor.settings, `key=${key.id},algorithm=${NAMED_KEY}`]
            : undefined;
    const hash: Algorithm = settings === undefined ? vendor.algorithm : 'SHA-256';
    const covered = content(vendor, delivery, claim, key);
    if (covered === undefined) {
        throw new Unsigned('no_key_id');
    }
    return [await mac(hash, secret, covered), settings];
}

/** The HMAC of `covered` under `secret`. */
async function mac(hash: Algorithm, secret: Bytes, covered: Bytes): Promise<Bytes> {
    const imported = await crypto.subtle.importKey('raw', secret, { name: 'HMAC', hash }, false, [
        'sign',
    ]);
    return new Uint8Array(await crypto.subtle.sign('HMAC', imported, covered));
}

/** The Ed25519 signature of `message` by the key `pem` holds. */
async function ed25519(pem: Secret, message: Bytes): Promise<Bytes> {
    const der = unarmoured(exposed({ secret: pem }));
    if (der === undefined) {
        throw new Unsigned('unusable_key');
    }
    let imported: CryptoKey;
    try {
        imported = await crypto.subtle.importKey('pkcs8', der, 'Ed25519', false, ['sign']);
    } catch {
        // Another kind of key, or bytes that are no key: either signs nothing here.
        throw new Unsigned('unusable_key');
    }
    return new Uint8Array(await crypto.subtle.sign('Ed25519', imported, message));
}

/**
 * The DER of the one `PRIVATE KEY` block that is the whole of `text`, with only whitespace
 * around it. Text before or after the block, or a second block, would let a file hold another
 * key than the one that is read; a block with headers, which is how an encrypted key is
 * written, is refused for its colon.
 */
function unarmoured(text: string): Bytes | undefined {
    const trimmed = text.trim();
    if (!trimmed.startsWith(BEGIN) || !trimmed.endsWith(END)) {
        return undefined;
    }
    const inner = trimmed.slice(BEGIN.length, trimmed.length - END.length);
    if (inner.includes('-----')) {
        return undefined;
    }
    const der = fromBase64(inner.replace(/[\t\n\f\r ]/g, ''));
    return der?.length === 0 ? undefined : der;
}

/** `signature` as the scheme writes it. */
function encoded(encoding: Row['encoding'], signature: Bytes): string {
    switch (encoding) {
        case 'hex':
            return hex(signature);
        case 'base64':
            return base64(signature);
        case 'text':
            throw new Unsigned('encoding');
    }
}

/** The headers `carried` writes `signature`, made at `time`, in. */
function carrying(carried: Carried, time: string, signature: string): [string, string][] {
    switch (carried.as) {
        case 'whole':
        case 'several':
            return [[carried.header, `${carried.prefix}${signature}`]];
        case 'either':
            return [
                [carried.header, `${carried.prefix}${signature}`],
                [carried.or, `${carried.prefix}${signature}`],
            ];
        case 'labelled':
            return [[carried.header, `${carried.prefix}${signature}`]];
        case 'stamped':
            if (!namesASignature(carried.label)) {
                throw new Unsigned('label');
            }
            return [[carried.header, `t=${time},${carried.label}=${signature}`]];
        case 'paired':
            return [[carried.header, `${time};${signature}`]];
        case 'field':
            throw new Unsigned('presented');
    }
}
