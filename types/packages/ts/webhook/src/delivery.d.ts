import { type Bytes } from '../../bytes/src/index.ts';
import type { Clock } from '../../clock/src/index.ts';
import type { Secret } from '../../secret/src/index.ts';
import type { KeyForm, Row } from './catalogue.ts';
/** The headers of a delivery, such as a `Headers`. Names may be in any case. */
export type Received = Iterable<readonly [string, string]>;
/** One key of a vendor. */
export interface Key {
    /**
     * A signing secret, a public key, or a token both sides know, exactly as it was copied
     * from the vendor: nobody has to remember which of them is base64 after a prefix. It is held
     * as a `Secret`, so a delivery that is logged, thrown or written as JSON shows no key.
     */
    readonly secret: Secret;
    /**
     * The id the vendor tells the key apart by. Two have one: a shared key of Twilio, and the
     * endpoint id of the asymmetric Standard Webhooks, which its signature covers.
     */
    readonly id?: string | undefined;
}
/** A delivery, as it was received, and what it is checked with. */
export interface Delivery {
    readonly headers: Received;
    /**
     * The body as it was received, byte for byte. One that a framework parsed and wrote out
     * again is another body, and is refused.
     */
    readonly body: Uint8Array;
    /**
     * The keys that are active now. A key is replaced without refusing a delivery only when
     * the old and the new one are both accepted for a while.
     */
    readonly keys: readonly Key[];
    /**
     * What tells the time a signed time is judged against, read once a signature holds and only
     * where the vendor signs a time. A delivery a queue gets to later is judged by a clock that
     * tells when it was received, such as one stopped at that time.
     */
    readonly clock: Clock;
    /** How it was sent, for a vendor that signs that: HubSpot and Twilio. */
    readonly sent?: Sent | undefined;
    /**
     * How far, in seconds, a signed time is accepted from now to either side, in place of the
     * vendor's own: for a caller that takes a delivery late, from a queue, or holds its senders to
     * less. It is taken in whole seconds, its fraction dropped, from none to
     * {@link MOST_TOLERANCE}: one below none is none, and one past the bound is the bound. A scheme
     * that signs no time is the same with any.
     */
    readonly tolerance?: number | undefined;
    /**
     * The most signatures the delivery may carry: one that carries more of those its scheme reads,
     * those of another version passed over, is `malformed` before any is read. It is taken whole,
     * its fraction dropped, from one to {@link MOST_SIGNATURES}. Without it, the first {@link MOST_SIGNATURES} are tried and the
     * rest passed over, as a receiver that does not know how many its senders send is asked to.
     */
    readonly mostSignatures?: number | undefined;
}
/**
 * How a delivery was sent.
 *
 * The scheme, the host and the path are the ones the vendor was given, and not put together
 * from the request: behind a proxy the two differ, and a `Host` header is written by whoever
 * sends the request. The query is the request's own, as it came, because a vendor may add to
 * it.
 */
export interface Sent {
    /** In capitals. */
    readonly method: string;
    readonly url: string;
}
/** What a delivery claims. */
export interface Claim {
    /** The signatures, or the tokens, any one of which is enough. */
    readonly signatures: readonly Bytes[];
    /** The signed time, in milliseconds, and as it was written, which is what was signed. */
    readonly at?: number;
    readonly time?: string;
    readonly id?: string;
}
/**
 * The most signatures of one delivery that are tried, and the most a caller may let one carry. A
 * vendor sends one for each key it is replacing, and everything past that only costs time.
 */
export declare const MOST_SIGNATURES = 16;
/**
 * The most seconds a caller may let a signed time differ from now, to either side: twenty minutes.
 * A captured delivery is good for as long as its time is accepted, and is refused only by being
 * remembered for that long; no vendor documents a window wider than a few minutes.
 */
export declare const MOST_TOLERANCE = 1200;
export declare function all(headers: Received, name: string): string[];
/** The one value of the header `name`. */
export declare function one(headers: Received, name: string): string;
/**
 * `row` with the tolerance and the bound on its signatures `delivery` sets, each where it sets one.
 *
 * @throws `TypeError` where either is no number it can be.
 */
export declare function bounded(row: Row, { tolerance, mostSignatures }: Pick<Delivery, 'tolerance' | 'mostSignatures'>): Row;
/**
 * The tolerance `given` sets, in whole seconds from none to {@link MOST_TOLERANCE}: a number taken
 * whole with its fraction dropped, and one outside the bounds, however far, as the nearer end, as
 * the engine takes one in every language.
 *
 * @throws `TypeError` where it is no finite number.
 */
export declare function toleranceOf(given: unknown): number;
/**
 * The bound on the signatures `given` sets, from one to {@link MOST_SIGNATURES}: a number taken
 * whole with its fraction dropped, and one outside the bounds, however far, as the nearer end, as
 * the engine takes one in every language.
 *
 * @throws `TypeError` where it is no finite number.
 */
export declare function mostOf(given: unknown): number;
/** What `delivery` claims under `row`. */
export declare function claimed(row: Row, { headers, body }: Delivery): Claim;
/** What the JSON `value` has in its field `name`, if it is an object. */
export declare function held(value: unknown, name: string): unknown;
/** The text that is there. */
export declare function field(value: unknown, name: string): string | undefined;
/**
 * Whether `label` can name the signatures of a stamped delivery. An empty one would take an entry
 * with no name for a signature, `t` would take the time, and one holding a `,` or a `=` is split
 * apart before it is read.
 */
export declare function namesASignature(label: string): boolean;
/**
 * The entries of a list in a header, each without Unicode's white space around it, as the crate
 * trims them: JavaScript's `trim` takes the byte order mark too and leaves U+0085, and a header
 * that one language reads as signed and another does not is a bug.
 */
export declare function trimmed(list: string): string[];
/**
 * What the secret of `key` holds, or the empty text where it holds none. The one place a key
 * leaves its `Secret`, for the check that needs its bytes.
 *
 * A caller without types may hand over anything. What is no `Secret` is no key, a plain string
 * included: a key that can be printed is not taken as one.
 */
export declare function exposed(key: Key): string;
/**
 * The bytes of a key written as `form` says, where it is and is not empty: anyone can sign
 * with an empty key. A setting that is missing is no key either, and `null` is not the key
 * "null".
 */
export declare function keyBytes(form: KeyForm, written: string): Bytes | undefined;
/**
 * Whether `row` signs the address a delivery is sent to, which has then to be given. Every scheme
 * that signs the method signs the address with it.
 */
export declare function addressed(row: Row): boolean;
/** The hash the address names for a body that is no form. */
export declare function bodyHash(sent: Sent | undefined): string | undefined;
/**
 * The bytes that were signed, if `key` signed them. Nothing where the signature covers the
 * id of a key that has none. Of a delivery, only its body and how it was sent are signed.
 */
export declare function content(row: Row, { body, sent }: Pick<Delivery, 'body' | 'sent'>, claim: Claim, key: Key): Bytes | undefined;
