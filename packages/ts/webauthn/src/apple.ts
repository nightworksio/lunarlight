// `apple` (Web Authentication, section 8.8): Apple's anonymization authority certifies the
// passkey's key, and the certificate names the ceremony by a nonce, the SHA-256 of the
// authenticator data and of the client data's hash. Nothing is signed beside the certificate: the
// nonce is what binds it to this ceremony.

import { same, sha256 } from '@nightworksio/lunarlight-shared';
import { type Verify, der } from '@nightworksio/lunarlight-crypto';

import {
    type Signed,
    type Statement,
    type Trust,
    certificates,
    message,
    rooted,
} from './attestation.ts';
import { refuse } from './error.ts';
import type { Attestation } from './record.ts';

/** The extension the nonce is written in, in this format and in App Attest's. @internal */
export const NONCE = '1.2.840.113635.100.8.2';

/** Checks an `apple` statement over `signed`, and its chain to `trust`. */
export async function checkedApple(
    verify: Verify,
    statement: Statement,
    signed: Signed,
    trust: Trust,
): Promise<Attestation> {
    const { x5c } = statement;
    if (x5c === undefined) {
        return refuse('attestation_statement');
    }
    const [own, chain] = certificates(x5c);
    if (!own.key().equals(signed.key.key())) {
        return refuse('attested_key');
    }
    const extension = own.extension(NONCE);
    const named = extension === undefined ? undefined : nonce(extension.value());
    if (named === undefined || !same(named, sha256(message(signed)))) {
        return refuse('nonce');
    }
    return rooted(verify, trust, chain);
}

/**
 * The nonce the extension's `value` names: a `SEQUENCE` holding an `OCTET STRING` written inside
 * the tag `[1]`, and nothing else. @internal
 */
export function nonce(value: Uint8Array<ArrayBuffer>): Uint8Array<ArrayBuffer> | undefined {
    const fields = new der.Reader(der.whole(value, der.SEQUENCE));
    const named = der.whole(fields.element(der.explicit(1)), der.OCTET_STRING);
    return fields.empty() ? named : undefined;
}
