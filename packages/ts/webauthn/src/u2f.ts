// `fido-u2f` (Web Authentication, section 8.6): a security key of the FIDO U2F protocol signs what
// it registers, as U2F has it sign a registration, with a key on P-256 its maker certified.

import { joined } from '@nightworksio/lunarlight-shared';
import { type Verify, digestBy } from '@nightworksio/lunarlight-crypto';

import {
    type Signed,
    type Statement,
    type Trust,
    certificates,
    rooted,
    signedBy,
} from './attestation.ts';
import { refuse } from './error.ts';
import type { Attestation } from './record.ts';

/** What U2F's registration starts what it signs with, a byte kept for later versions. */
const RESERVED = 0x00;

/** Checks a `fido-u2f` statement over `signed`, and its chain to `trust`. */
export async function checkedU2f(
    verify: Verify,
    statement: Statement,
    signed: Signed,
    trust: Trust,
): Promise<Attestation> {
    const { x5c, sig } = statement;
    // U2F hands over the attestation's certificate alone.
    if (x5c === undefined || sig === undefined || x5c.above.length > 0) {
        return refuse('attestation_statement');
    }
    const [own, chain] = certificates(x5c);
    const attesting = own.key().material();
    if (attesting.kind !== 'ec' || own.key().kind() !== 'ec_p256') {
        return refuse('attestation_certificate');
    }
    // U2F registers only a key of ECDSA on P-256, which it writes as its point.
    const material = signed.key.key().material();
    if (material.kind !== 'ec' || signed.key.algorithm() !== 'EcdsaP256Sha256') {
        return refuse('attestation_algorithm');
    }
    const bytes = joined([
        Uint8Array.of(RESERVED),
        signed.rpIdHash,
        signed.clientHash,
        signed.id,
        material.point,
    ]);
    await signedBy(verify, 'EcdsaP256Sha256', own.key(), bytes, sig);
    // The protocol has no AAGUID, so a model is found by the attesting key, and its signature covers
    // none: one the authenticator data names all the same is the word of whoever handed it over, of
    // a model nobody vouches for, which would be kept beside an attestation that is.
    const key = await digestBy('SHA-1', attesting.point);
    const [models] = trust.models ?? [];
    const attested = await rooted(
        verify,
        { ...trust, models: models === undefined ? undefined : [models, { key }] },
        chain,
    );
    if (models !== undefined && signed.aaguid.some((byte) => byte !== 0)) {
        return refuse('model');
    }
    return attested;
}
