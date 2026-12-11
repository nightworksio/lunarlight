// What the tests of this package make their cases of: bytes written in hex, the CBOR an
// authenticator writes, the vectors' inputs, and the kind a promise is refused with.
import { utf8 } from '@nightworksio/lunarlight-bytes';
import { Document } from '@nightworksio/lunarlight-cbor';
import { base64url, fromBase64url } from '@nightworksio/lunarlight-crypto';

import { type Fields, fields, text } from '../../tools/vectors.ts';
import { RelyingParty, WebAuthnError } from '../src/index.ts';
import { cases } from './cases.ts';

/** A passkey's key of ES256, in its COSE form. */
export const KEY = fromBase64url(
    'pQECAyYgASFYIK_voW-XypstI-uGzLZAmNINuQhWBi6yScM6m2cvJt9hIlggkwpWuHovymYzSwNFir-HlxfBLMaO1zKQry4mZHlrkiA',
) as Uint8Array<ArrayBuffer>;

/** The bytes `written` writes in hex, spaces passed over. */
export function fromHex(written: string): Uint8Array<ArrayBuffer> {
    const digits = written.replaceAll(' ', '');
    return Uint8Array.from({ length: digits.length / 2 }, (_, at) =>
        Number.parseInt(digits.slice(at * 2, at * 2 + 2), 16),
    );
}

/** The input of the vector at `path`. */
export function input(path: string): Fields {
    const found = cases().find((vector) => vector.path === `${path}.json`);
    if (found === undefined) {
        throw new Error(`no vector ${path}`);
    }
    return fields(found.input);
}

/** The kind `promise` is refused with, or `taken`. */
export async function refusal(promise: Promise<unknown>): Promise<string> {
    try {
        await promise;
    } catch (error) {
        return error instanceof WebAuthnError ? error.kind : String(error);
    }
    return 'taken';
}

/** The head of a CBOR item of the major type `major` and the length or value `length`. */
function head(major: number, length: number): number[] {
    if (length < 24) {
        return [(major << 5) | length];
    }
    return length < 256
        ? [(major << 5) | 24, length]
        : [(major << 5) | 25, length >> 8, length & 0xff];
}

/** CBOR's bytes of the text `written`. */
export function cborText(written: string): number[] {
    const bytes = utf8(written);
    return [...head(3, bytes.length), ...bytes];
}

/** CBOR's bytes of the byte string `bytes`. */
export function cborBytes(bytes: Uint8Array): number[] {
    return [...head(2, bytes.length), ...bytes];
}

/** CBOR's bytes of a map of `pairs`, each written as it is given. */
export function cborMap(
    pairs: readonly (readonly [readonly number[], readonly number[]])[],
): number[] {
    return [...head(5, pairs.length), ...pairs.flatMap(([name, value]) => [...name, ...value])];
}

/** The pairs of the CBOR map `bytes` holds, each as it is written. */
export function pairsOf(bytes: Uint8Array): [number[], number[]][] {
    return (Document.read(bytes).root().map()?.pairs() ?? []).map(([name, value]) => [
        [...name.raw()],
        [...value.raw()],
    ]);
}

/** A registration of a vector, to change a part of and check again. */
export interface Registering {
    readonly party: RelyingParty;
    readonly ceremony: string;
    /** The response's JSON, read. */
    readonly response: Record<string, unknown>;
    /** The attestation object's pairs, each as it is written. */
    readonly object: [number[], number[]][];
    readonly now: Date;
}

/** The registration of the vector at `path`, taken apart. */
export function registering(path: string): Registering {
    const given = input(path);
    const response = JSON.parse(text(given['response'])) as Record<string, unknown>;
    const parts = response['response'] as Record<string, unknown>;
    return {
        party: RelyingParty.fromJson(text(given['configuration'])),
        ceremony: text(given['ceremony']),
        response,
        object: pairsOf(fromBase64url(text(parts['attestationObject'])) ?? new Uint8Array()),
        now: new Date(Number(given['now']) * 1000),
    };
}

/** `registration`'s response, with the attestation object of `object`, as its JSON. */
export function withObject(
    registration: Registering,
    object: readonly (readonly [readonly number[], readonly number[]])[],
): string {
    const parts = registration.response['response'] as Record<string, unknown>;
    return JSON.stringify({
        ...registration.response,
        response: { ...parts, attestationObject: base64url(Uint8Array.from(cborMap(object))) },
    });
}
