import { PrivateKey as Read } from '../../crypto/src/index.ts';
import type { Secret } from '../../secret/src/index.ts';
import { type Scheme, type Vendor } from './catalogue.ts';
import { type Key, type Sent } from './delivery.ts';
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
export declare class PrivateKey {
    #private;
    /** The key, as its PEM. */
    readonly pem: Secret;
    /**
     * The id the signature covers where the scheme signs one, such as the endpoint id of the
     * asymmetric Standard Webhooks.
     */
    readonly id: string | undefined;
    /**
     * The key `pem` writes. It throws a `KeyError` of `@nightworksio/lunarlight-crypto`, which is a
     * `TypeError`, where `pem` is not one PEM block of a private key that can be read, named after
     * the secret and never showing it; and a `TypeError` where it is no `Secret`, as a key that can
     * be printed is not taken as one.
     */
    constructor(pem: Secret, id?: string);
    /**
     * The key as `lunarlight-crypto` read it, which signs. A key of another kind than Ed25519 is
     * read, and refused when it signs, as the Rust crate refuses it.
     *
     * @internal
     */
    read(): Read;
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
declare const MESSAGES: {
    readonly presented: "the scheme signs nothing";
    readonly wrong_key: "the key is not of the kind the scheme signs with";
    readonly unusable_key: "the key cannot be used";
    readonly unaddressed: "the scheme signs the address, and none was given";
    readonly no_id: "the scheme signs an id, and none that can be signed was given";
    readonly no_key_id: "the scheme signs the id of the key, and the key has none";
    readonly time: "the time is before 1970";
    readonly encoding: "the scheme writes its signature as text";
    readonly label: "the scheme names its signatures by a label no delivery can carry";
    readonly unwritable: "a header it would write cannot be written as one header";
};
/** The kind of a refusal to sign: the name it has in every language. */
export type UnsignedKind = keyof typeof MESSAGES;
/** Every kind of refusal to sign. */
export declare const UNSIGNED_KINDS: readonly UnsignedKind[];
/**
 * Why a delivery cannot be signed under a scheme. It names no key, and nothing the delivery
 * holds.
 */
export declare class Unsigned extends Error {
    readonly name = "Unsigned";
    readonly kind: UnsignedKind;
    constructor(kind: UnsignedKind);
}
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
export declare function sign(scheme: Vendor | Scheme, key: SendingKey, outgoing: Outgoing): Promise<SignedHeaders>;
/** The body, which a caller without types may have made something else of. */
export declare function bodyOf(body: unknown): Uint8Array<ArrayBuffer>;
export {};
