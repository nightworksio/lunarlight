// Certificates of a name, dates and extensions of the caller's, for chains no vector holds: each
// signed by the fake of the crypto package's tests, so that any key signs with no private half.
import { x509 } from '@nightworksio/lunarlight-crypto';
import type { PublicKey } from '@nightworksio/lunarlight-crypto';
import { type Bytes, utf8 } from '@nightworksio/lunarlight-shared';

import { ED25519, extension, fake, oid } from '../../crypto/test/certificates.ts';
import {
    BIT_STRING,
    BOOLEAN,
    INTEGER,
    SEQUENCE,
    SET,
    UTC_TIME,
    UTF8_STRING,
    explicit,
    write,
} from '../../crypto/src/der.ts';

/** The type of a common name, and that of a serial number. */
export const COMMON = '2.5.4.3';
export const SERIAL = '2.5.4.5';

/** A name of one attribute, as its type and its text. */
export type Name = readonly [type: string, text: string];

/** A certificate to write. */
export interface Made {
    readonly subject: Name;
    readonly key: PublicKey;
    readonly issuer: Name;
    /** The key that signs it. */
    readonly by: PublicKey;
    /** The last year it holds: each holds from 2025 on. */
    readonly until: number;
    /** Whether it is an authority: it is unless it says otherwise. */
    readonly authority?: boolean;
    readonly extensions?: readonly Bytes[];
}

const named = ([type, text]: Name): Bytes =>
    write(SEQUENCE, write(SET, write(SEQUENCE, oid(type), write(UTF8_STRING, utf8(text)))));

/** The certificate `made` says, read. */
export function made({
    subject,
    key,
    issuer,
    by,
    until,
    authority = true,
    extensions = [],
}: Made): x509.Certificate {
    const constraints = extension(
        '2.5.29.19',
        authority ? write(SEQUENCE, write(BOOLEAN, Uint8Array.of(0xff))) : write(SEQUENCE),
    );
    const tbs = write(
        SEQUENCE,
        write(explicit(0), write(INTEGER, Uint8Array.of(2))),
        write(INTEGER, Uint8Array.of(1)),
        ED25519,
        named(issuer),
        write(
            SEQUENCE,
            write(UTC_TIME, utf8('250101000000Z')),
            write(UTC_TIME, utf8(`${String(until % 100)}0101000000Z`)),
        ),
        named(subject),
        key.toSpki(),
        write(explicit(3), write(SEQUENCE, constraints, ...extensions)),
    );
    return x509.Certificate.read(
        write(
            SEQUENCE,
            tbs,
            ED25519,
            write(BIT_STRING, Uint8Array.of(0), fake(by, tbs).subarray(0, 32)),
        ),
    );
}
