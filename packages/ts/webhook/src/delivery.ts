// What a delivery carries, read by its vendor's row and not yet believed.

import {
    type Bytes,
    byUnits,
    cut,
    joined,
    LATEST_TIMESTAMP_MILLIS,
    lower,
    trimmedWhite,
    utf8,
} from '@nightworksio/lunarlight-bytes';
import { fromBase64, fromHex, hex } from '@nightworksio/lunarlight-encoding';
import type { Clock } from '@nightworksio/lunarlight-clock';
import { Authorization, formFields } from '@nightworksio/lunarlight-http';
import type { Secret } from '@nightworksio/lunarlight-secret';

import type { Carried, KeyForm, Row } from './catalogue.ts';
import { Refused } from './refused.ts';
import { uniqueTree } from './unique.ts';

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
export const MOST_SIGNATURES = 16;

/**
 * The most seconds a caller may let a signed time differ from now, to either side: twenty minutes.
 * A captured delivery is good for as long as its time is accepted, and is refused only by being
 * remembered for that long; no vendor documents a window wider than a few minutes.
 */
export const MOST_TOLERANCE = 1200;

/** What HubSpot decodes in the query before it signs it, and nothing else. */
const DECODED = /%(?:3A|2F|3F|40|21|24|27|28|29|2A|2C|3B)/g;

export function all(headers: Received, name: string): string[] {
    return Array.from(headers)
        .filter(([held]) => lower(held) === lower(name))
        .map(([, value]) => value);
}

/** The one value of the header `name`. */
export function one(headers: Received, name: string): string {
    const [value, second] = all(headers, name);
    if (value === undefined) {
        throw new Refused('missing', name);
    }
    if (second !== undefined) {
        throw new Refused('repeated', name);
    }
    return value;
}

/**
 * `row` with the tolerance and the bound on its signatures `delivery` sets, each where it sets one.
 *
 * @throws `TypeError` where either is no number it can be.
 */
export function bounded(
    row: Row,
    { tolerance, mostSignatures }: Pick<Delivery, 'tolerance' | 'mostSignatures'>,
): Row {
    const time =
        row.time && tolerance !== undefined
            ? { ...row.time, tolerance: toleranceOf(tolerance) * 1000 }
            : row.time;
    const most = mostSignatures === undefined ? row.mostSignatures : mostOf(mostSignatures);
    return { ...row, ...(time && { time }), ...(most !== undefined && { mostSignatures: most }) };
}

/**
 * The tolerance `given` sets, in whole seconds from none to {@link MOST_TOLERANCE}: a number taken
 * whole with its fraction dropped, and one outside the bounds, however far, as the nearer end, as
 * the engine takes one in every language.
 *
 * @throws `TypeError` where it is no finite number.
 */
export function toleranceOf(given: unknown): number {
    if (typeof given !== 'number' || !Number.isFinite(given)) {
        throw new TypeError('a tolerance is a number of seconds, and this is none');
    }
    return Math.min(Math.max(Math.trunc(given), 0), MOST_TOLERANCE);
}

/**
 * The bound on the signatures `given` sets, from one to {@link MOST_SIGNATURES}: a number taken
 * whole with its fraction dropped, and one outside the bounds, however far, as the nearer end, as
 * the engine takes one in every language.
 *
 * @throws `TypeError` where it is no finite number.
 */
export function mostOf(given: unknown): number {
    if (typeof given !== 'number' || !Number.isFinite(given)) {
        throw new TypeError('the most signatures is a number, and this is none');
    }
    return Math.min(Math.max(Math.trunc(given), 1), MOST_SIGNATURES);
}

/** What `delivery` claims under `row`. */
export function claimed(row: Row, { headers, body }: Delivery): Claim {
    const [header, text] = carried(row.carried, headers, body);
    const { time, written } = split(row.carried, text) ?? malformed(header);
    // More than the caller's senders would send is refused before any is decoded or tried.
    if (row.mostSignatures !== undefined && written.length > row.mostSignatures) {
        malformed(header);
    }
    const signatures = written
        .slice(0, MOST_SIGNATURES)
        .map((signature) => decoded(row.encoding, signature))
        .filter((signature) => signature !== undefined)
        .filter((signature) => signature.length > 0);
    if (signatures.length === 0) {
        malformed(header);
    }
    return { signatures, ...signedTime(row, headers, time), ...signedId(row, headers) };
}

function malformed(what: string): never {
    throw new Refused('malformed', what);
}

/** The text the proof is in, and the name of where that is. */
function carried(carried: Carried, headers: Received, body: Uint8Array): [string, string] {
    const { as, header } = carried;
    if (as === 'several') {
        const copies = all(headers, header);
        return [header, copies.length > 0 ? copies.join(',') : one(headers, header)];
    }
    if (as === 'either') {
        const name = [header, carried.or].find((name) => all(headers, name).length > 0);
        return name === undefined
            ? [header, one([], `${header} or ${carried.or}`)]
            : [name, one(headers, name)];
    }
    if (as === 'auth_scheme') {
        const token = Authorization.parse(one(headers, header));
        return [
            header,
            (token?.is(carried.name) === true ? token.token68()?.expose() : undefined) ??
                malformed(header),
        ];
    }
    if (as !== 'field') {
        return [header, one(headers, header)];
    }
    // A body that names a key twice says two things to two readers.
    const read = uniqueTree(body);
    if (read === 'repeated') {
        malformed(header);
    }
    return [header, field(read?.[0], header) ?? one([], header)];
}

/** What the JSON `value` has in its field `name`, if it is an object. */
export function held(value: unknown, name: string): unknown {
    return (value as Record<string, unknown> | null | undefined)?.[name];
}

/** The text that is there. */
export function field(value: unknown, name: string): string | undefined {
    const text = held(value, name);
    return typeof text === 'string' ? text : undefined;
}

/** The signatures in `text`, and the time, where that is in it too. */
function split(carried: Carried, text: string): { time?: string; written: string[] } | undefined {
    const after = (prefix: string, entries: string[]) =>
        entries
            .filter((entry) => entry.startsWith(prefix))
            .map((entry) => entry.slice(prefix.length));
    switch (carried.as) {
        // The credentials were read where they were found.
        case 'field':
        case 'auth_scheme':
            return { written: [text] };
        case 'whole':
        case 'either':
            return { written: after(carried.prefix, [text]) };
        case 'several':
            return { written: after(carried.prefix, trimmed(text)) };
        case 'labelled':
            return { written: after(carried.prefix, text.split(' ')) };
        case 'paired': {
            const pair = cut(text, ';');
            return pair && { time: pair[0], written: [pair[1]] };
        }
        case 'stamped': {
            const [time, second] = after('t=', trimmed(text));
            // Two times would let the one that is signed and the one that is judged be
            // different.
            return time === undefined || second !== undefined || !namesASignature(carried.label)
                ? undefined
                : { time, written: after(`${carried.label}=`, trimmed(text)) };
        }
    }
}

/**
 * Whether `label` can name the signatures of a stamped delivery. An empty one would take an entry
 * with no name for a signature, `t` would take the time, and one holding a `,` or a `=` is split
 * apart before it is read.
 */
export function namesASignature(label: string): boolean {
    return label !== '' && label !== 't' && !/[,=]/.test(label);
}

/**
 * The entries of a list in a header, each without Unicode's white space around it, as the crate
 * trims them: JavaScript's `trim` takes the byte order mark too and leaves U+0085, and a header
 * that one language reads as signed and another does not is a bug.
 */
export function trimmed(list: string): string[] {
    return list.split(',').map(trimmedWhite);
}

function signedTime(
    { carried, time }: Row,
    headers: Received,
    stamp: string | undefined,
): Pick<Claim, 'at' | 'time'> {
    if (!time) {
        return {};
    }
    const written = String(time.header === undefined ? stamp : one(headers, time.header));
    const at = Number(written) * (time.unit === 'seconds' ? 1000 : 1);
    // Digits alone: a sign or a space is read by some parsers and not by others.
    return /^\d+$/.test(written) && at <= LATEST_TIMESTAMP_MILLIS
        ? { time: written, at }
        : malformed(time.header ?? carried.header);
}

function signedId({ id: header }: Row, headers: Received): Pick<Claim, 'id'> {
    if (header === undefined) {
        return {};
    }
    const id = one(headers, header);
    // The id is signed with a full stop after it. One that holds a full stop itself could be
    // cut in two places, and the same signature would then cover another time and body.
    return id === '' || id.includes('.') ? malformed(header) : { id };
}

function decoded(encoding: Row['encoding'], written: string): Bytes | undefined {
    switch (encoding) {
        case 'text':
            return utf8(written);
        case 'hex':
            return fromHex(written);
        case 'base64':
            return fromBase64(written);
    }
}

/**
 * What the secret of `key` holds, or the empty text where it holds none. The one place a key
 * leaves its `Secret`, for the check that needs its bytes.
 *
 * A caller without types may hand over anything. What is no `Secret` is no key, a plain string
 * included: a key that can be printed is not taken as one.
 */
export function exposed(key: Key): string {
    const secret = key.secret as { readonly expose?: unknown } | null | undefined;
    const value: unknown = typeof secret?.expose === 'function' ? key.secret.expose() : '';
    return typeof value === 'string' ? value : '';
}

/**
 * The bytes of a key written as `form` says, where it is and is not empty: anyone can sign
 * with an empty key. A setting that is missing is no key either, and `null` is not the key
 * "null".
 */
export function keyBytes(form: KeyForm, written: string): Bytes | undefined {
    if (written === '') {
        return undefined;
    }
    if (form === 'text') {
        return utf8(written);
    }
    let key: Bytes | undefined;
    if (form === 'hex') {
        key = fromHex(written);
    } else {
        const unprefixed = written.startsWith(form.prefix)
            ? written.slice(form.prefix.length)
            : written;
        key = fromBase64(unprefixed);
    }
    return key?.length === 0 ? undefined : key;
}

/**
 * Whether `row` signs the address a delivery is sent to, which has then to be given. Every scheme
 * that signs the method signs the address with it.
 */
export function addressed(row: Row): boolean {
    return row.content.some((part) => part === 'url' || part === 'decoded url');
}

/** The hash the address names for a body that is no form. */
export function bodyHash(sent: Sent | undefined): string | undefined {
    const parts = sent && cut(sent.url, '?');
    return parts && formFields(parts[1]).find(([name]) => name === 'bodySHA256')?.[1];
}

/**
 * The bytes that were signed, if `key` signed them. Nothing where the signature covers the
 * id of a key that has none. Of a delivery, only its body and how it was sent are signed.
 */
export function content(
    row: Row,
    { body, sent }: Pick<Delivery, 'body' | 'sent'>,
    claim: Claim,
    key: Key,
): Bytes | undefined {
    const parts = row.content.map((part) => {
        switch (part) {
            case 'body':
                return body;
            case 'time':
                return claim.time;
            case 'id':
                return claim.id;
            case 'key id':
                return key.id;
            case 'method':
                return sent?.method;
            case 'url':
                return sent?.url;
            case 'decoded url':
                return sent && decodedUrl(sent.url);
            case 'fields':
                return bodyHash(sent) === undefined ? fields(body) : '';
            default:
                return part.text;
        }
    });
    const known = parts.filter((part) => part !== undefined);
    return known.length === parts.length
        ? joined(known.map((part) => (typeof part === 'string' ? utf8(part) : part)))
        : undefined;
}

/** `url` as HubSpot signs it: without its fragment, and with its query decoded. */
function decodedUrl(url: string): string {
    const [address] = cut(url, '#') ?? [url];
    const parts = cut(address, '?');
    return parts ? `${parts[0]}?${parts[1].replace(DECODED, decodeURIComponent)}` : address;
}

/** The names and values of a form, sorted by their bytes, each pair once. */
function fields(body: Uint8Array): Bytes | undefined {
    // A string sorts by its UTF-16 units, which is another order than its bytes'. Written in
    // hex, with a space between name and value, a pair is ASCII, whose units sort as its bytes
    // do, and the space before every digit puts a name before the names it begins.
    const pairs = formFields(body).map(([name, value]) => `${hex(utf8(name))} ${hex(utf8(value))}`);
    const sorted = Array.from(new Set(pairs)).sort(byUnits);
    return fromHex(sorted.join('').replaceAll(' ', ''));
}
