// Certificates written part by part for the tests, as the vectors' are, and signed by a fake whose
// signature is a digest of the key and the message, so that any key signs with no private half.

import { type Bytes, joined, same, sha256, utf8 } from '@nightworksio/lunarlight-shared';

import {
    BIT_STRING,
    BOOLEAN,
    INTEGER,
    OCTET_STRING,
    OID,
    SEQUENCE,
    SET,
    UTC_TIME,
    UTF8_STRING,
    explicit,
    write,
} from '../src/der.ts';
import { signatureToDer } from '../src/ecdsa.ts';
import { type Algorithm, PublicKey, type SharedKey } from '../src/index.ts';

/** The object identifier `dotted` writes, as DER. */
export function oid(dotted: string): Bytes {
    const [top = 0, second = 0, ...rest] = dotted.split('.').map(Number);
    const bytes = [top * 40 + second, ...rest].flatMap((arc) => {
        const groups = [arc % 128];
        for (let left = Math.floor(arc / 128); left > 0; left = Math.floor(left / 128)) {
            groups.unshift((left % 128) | 0x80);
        }
        return groups;
    });
    return write(OID, Uint8Array.from(bytes));
}

/** The extension of the type `typed` that holds `value`. */
export function extension(typed: string, value: Bytes): Bytes {
    return write(SEQUENCE, oid(typed), write(OCTET_STRING, value));
}

export const ED25519: Bytes = write(SEQUENCE, oid('1.3.101.112'));
const ECDSA_SHA256 = write(SEQUENCE, oid('1.2.840.10045.4.3.2'));
export const COMMON_NAME = '2.5.4.3';

/** A name of one common name, unless it is empty. */
export function name(common: string): Bytes {
    return common === ''
        ? write(SEQUENCE)
        : write(
              SEQUENCE,
              write(SET, write(SEQUENCE, oid(COMMON_NAME), write(UTF8_STRING, utf8(common)))),
          );
}

/** The signature the fake verifier holds for `key`'s of `message`: a digest of the two. */
export function fake(key: PublicKey, message: Bytes): Bytes {
    const digest = sha256(joined([key.toSpki(), message]));
    return joined([digest, digest]);
}

/** What the fake verifier was handed, the last time it was asked. */
export const handed: {
    last?: { readonly algorithm: Algorithm; readonly signature: Bytes } | undefined;
} = {};

/** A verifier that holds the signatures `fake` makes, and those alone. */
export async function verify(
    algorithm: Algorithm,
    key: SharedKey | PublicKey,
    message: Uint8Array<ArrayBuffer>,
    signature: Uint8Array<ArrayBuffer>,
): Promise<boolean> {
    handed.last = { algorithm, signature };
    const signer = key as PublicKey;
    const expected = fake(signer, message);
    return Promise.resolve(
        same(signature, signer.kind().startsWith('ec') ? expected : expected.subarray(0, 32)),
    );
}

/** A key of its own for each `byte`. */
export function key(byte: number): PublicKey {
    return PublicKey.ed25519(new Uint8Array(32).fill(byte));
}

export const P256: PublicKey = PublicKey.ec(
    'P-256',
    Uint8Array.of(0x04, ...new Uint8Array(64).fill(7)),
);

/** The constraints of an authority, and its right to sign certificates. */
export const AUTHORITY: Bytes = write(
    SEQUENCE,
    oid('2.5.29.19'),
    write(OCTET_STRING, write(SEQUENCE, write(BOOLEAN, Uint8Array.of(0xff)))),
);

/**
 * The certificate of `subject`'s `own` key, issued under `issuer` and signed by `by`, of the serial
 * number `serial` as it is written, and named as signed under `named` where it is given.
 */
export function certificate(
    subject: string,
    own: PublicKey,
    issuer: string,
    by: PublicKey,
    extensions: readonly Bytes[] = [],
    serial: Bytes = Uint8Array.of(1),
    named?: Bytes,
): Bytes {
    const algorithm = named ?? (by.kind() === 'ed25519' ? ED25519 : ECDSA_SHA256);
    const tbs = write(
        SEQUENCE,
        write(explicit(0), write(INTEGER, Uint8Array.of(2))),
        write(INTEGER, serial),
        algorithm,
        name(issuer),
        write(
            SEQUENCE,
            write(UTC_TIME, utf8('250101000000Z')),
            write(UTC_TIME, utf8('350101000000Z')),
        ),
        name(subject),
        own.toSpki(),
        ...(extensions.length === 0 ? [] : [write(explicit(3), write(SEQUENCE, ...extensions))]),
    );
    const signature =
        by.kind() === 'ed25519'
            ? fake(by, tbs).subarray(0, 32)
            : (signatureToDer('P-256', fake(by, tbs)) ?? new Uint8Array());
    return write(SEQUENCE, tbs, algorithm, write(BIT_STRING, Uint8Array.of(0), signature));
}
