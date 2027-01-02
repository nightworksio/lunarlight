// The sending side: a delivery signed under a vendor's scheme, as that vendor would sign it.

import { type Bytes, sha256 } from '@nightworksio/lunarlight-shared';
import { wholeSecond } from '@nightworksio/lunarlight-clock';
import { base64, hex } from '@nightworksio/lunarlight-encoding';
import { PrivateKey as Read } from '@nightworksio/lunarlight-crypto';
import { ed25519Signed, mac } from '@nightworksio/lunarlight-crypto-rustcrypto';
import { unwritable } from '@nightworksio/lunarlight-http';
import { instant } from '@nightworksio/lunarlight-openid/token';
import type { Message, Said, Says } from '@nightworksio/lunarlight-said';
import type { Secret } from '@nightworksio/lunarlight-secret';

import { type Carried, type Row, type Scheme, type Vendor, row } from './catalogue.ts';
import {
    type Key,
    type Sent,
    addressed,
    content,
    exposed,
    keyBytes,
    namesASignature,
} from './delivery.ts';
import * as messages from './messages.ts';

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
 * `-----BEGIN PRIVATE KEY-----` writes. It is read when it is made, as the Rust crate reads it, so
 * a key that cannot be read is refused there and not when a delivery is signed. It is held as a
 * `Secret`, so nothing that prints or logs it shows the key.
 */
export class PrivateKey {
    /** The key, as its PEM. */
    readonly pem: Secret;
    /**
     * The id the signature covers where the scheme signs one, such as the endpoint id of the
     * asymmetric Standard Webhooks.
     */
    readonly id: string | undefined;
    readonly #read: Read;

    /**
     * The key `pem` writes. It throws a `KeyError` of `@nightworksio/lunarlight-crypto`, which is a
     * `TypeError`, where `pem` is not one PEM block of a private key that can be read, named after
     * the secret and never showing it; and a `TypeError` where it is no `Secret`, as a key that can
     * be printed is not taken as one.
     */
    constructor(pem: Secret, id?: string) {
        if (
            typeof (pem as { readonly expose?: unknown } | null | undefined)?.expose !== 'function'
        ) {
            throw new TypeError('a private key is held as a Secret');
        }
        this.#read = Read.fromPem(pem);
        this.pem = pem;
        this.id = id;
    }

    /**
     * The key as `lunarlight-crypto` read it, which signs. A key of another kind than Ed25519 is
     * read, and refused when it signs, as the Rust crate refuses it.
     *
     * @internal
     */
    read(): Read {
        return this.#read;
    }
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

const SAID = {
    presented: (): Message => messages.unsignedPresented(),
    wrong_key: (): Message => messages.unsignedWrongKey(),
    unusable_key: (): Message => messages.unsignedUnusableKey(),
    unaddressed: (): Message => messages.unsignedUnaddressed(),
    no_id: (): Message => messages.unsignedNoId(),
    no_key_id: (): Message => messages.unsignedNoKeyId(),
    time: (): Message => messages.unsignedTime(),
    encoding: (): Message => messages.unsignedEncoding(),
    label: (): Message => messages.unsignedLabel(),
    unwritable: (): Message => messages.unsignedUnwritable(),
} as const;

/** The kind of a refusal to sign: the name it has in every language. */
export type UnsignedKind = keyof typeof SAID;

/** Every kind of refusal to sign. */
export const UNSIGNED_KINDS: readonly UnsignedKind[] = Object.keys(SAID) as UnsignedKind[];

/**
 * Why a delivery cannot be signed under a scheme. It names no key, and nothing the delivery
 * holds.
 */
export class Unsigned extends Error implements Says {
    override readonly name = 'Unsigned';
    readonly kind: UnsignedKind;
    /** What it says in no language. */
    readonly said: Said;

    constructor(kind: UnsignedKind) {
        const message = SAID[kind]();
        super(message.english);
        this.said = message.said;
        this.kind = kind;
    }
}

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
 * Every header it writes is held to `http`'s rule of a header, `unwritable`: the id, the key's id
 * and a scheme of one's own are the caller's words, written as they are, and one with a line break
 * would write a second header. A key's id with a `,` or a `=` is `unwritable` too: the header of
 * settings it is written into would read it as a setting of its own.
 *
 * @throws {@link Unsigned}, where the scheme signs nothing, the key does not fit it, the delivery
 * lacks what it signs, or a header it would write cannot be written as one header.
 */
export async function sign(
    scheme: Vendor | Scheme,
    key: SendingKey,
    outgoing: Outgoing,
): Promise<SignedHeaders> {
    const [, vendor] = row(scheme);
    const body = bodyOf(outgoing.body);
    // A token, a key sent in a field of the body and credentials are shown as they are, and sign
    // nothing.
    if (
        vendor.algorithm === 'token' ||
        vendor.carried.as === 'field' ||
        vendor.carried.as === 'auth_scheme'
    ) {
        throw new Unsigned('presented');
    }
    const time = timeOf(vendor, outgoing.at);
    if (outgoing.sent === undefined && addressed(vendor)) {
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
    if (headers.some(([name, value]) => unwritable(name, value) !== undefined)) {
        throw new Unsigned('unwritable');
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

/**
 * The time `at` as the scheme writes it: in its unit where it signs one, and where it signs none,
 * in milliseconds, which it writes nowhere.
 */
function timeOf({ time }: Row, at: Date): string {
    const millis = instant(at);
    // Before 1970 the count is below zero, which no scheme writes, however little of a second it
    // is short by.
    if (time !== undefined && millis < 0) {
        throw new Unsigned('time');
    }
    return String(time?.unit === 'seconds' ? wholeSecond(millis) : millis);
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
    const hmac = vendor.algorithm === 'SHA-1' || vendor.algorithm === 'SHA-256';
    // A shared key makes an HMAC, and a private key every other signature.
    if (key instanceof PrivateKey === hmac) {
        throw new Unsigned('wrong_key');
    }
    const named = key instanceof PrivateKey ? { secret: key.pem, id: key.id } : key;
    const covered = content(vendor, { body, sent }, claim, named);
    if (covered === undefined) {
        throw new Unsigned('no_key_id');
    }
    if (key instanceof PrivateKey) {
        const message = vendor.algorithm === 'Ed25519' ? covered : sha256(covered);
        return [await ed25519(key.read(), message), undefined];
    }
    const secret = keyBytes(vendor.key, exposed(key));
    if (secret === undefined) {
        throw new Unsigned('unusable_key');
    }
    // The id is one setting of `key=<id>,algorithm=…`, so a `,` in it would start another and a `=`
    // name one, and the header would read as settings the key does not have.
    if (vendor.settings !== undefined && key.id !== undefined && /[,=]/u.test(key.id)) {
        throw new Unsigned('unwritable');
    }
    // A key with an id is named in the header of settings, where the scheme has one, and signs
    // with the hash that names.
    const settings: [string, string] | undefined =
        vendor.settings !== undefined && key.id !== undefined
            ? [vendor.settings, `key=${key.id},algorithm=${NAMED_KEY}`]
            : undefined;
    // A shared key signs an HMAC, over SHA-1 only where the vendor names it.
    const hash = settings === undefined && vendor.algorithm === 'SHA-1' ? 'SHA-1' : 'SHA-256';
    return [await mac(hash, secret, covered), settings];
}

/**
 * The Ed25519 signature of `message` by `key`, as `lunarlight-crypto` signs it, and `unusable_key`
 * where it is a key of another kind, as the Rust crate refuses it.
 */
async function ed25519(key: Read, message: Bytes): Promise<Bytes> {
    try {
        const signature = await ed25519Signed(key, message);
        if (signature !== undefined) {
            return signature;
        }
    } catch {
        // A key the platform cannot sign with is refused as one of another kind is, below.
    }
    throw new Unsigned('unusable_key');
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
function carrying(
    carried: Exclude<Carried, { readonly as: 'field' | 'auth_scheme' }>,
    time: string,
    signature: string,
): [string, string][] {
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
    }
}
