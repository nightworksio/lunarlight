// `packed` (Web Authentication, section 8.2): signed by the passkey itself, or by a key the
// attestation's own certificate is for.

import type { Verify, x509 } from '@nightworksio/lunarlight-crypto';

import {
    type Signed,
    type Statement,
    type Trust,
    aaguidNotCritical,
    certificates,
    holds,
    message,
    rooted,
    sameModel,
    signedBy,
    signingAlgorithm,
} from './attestation.ts';
import { refuse } from './error.ts';
import type { Attestation } from './record.ts';

/** The unit a packed attestation's certificate must name (section 8.2.1). */
const UNIT = 'Authenticator Attestation';

/** The attributes of a name, by their object identifiers. */
const COUNTRY = '2.5.4.6';
const ORGANISATION = '2.5.4.10';
const UNIT_NAME = '2.5.4.11';
const COMMON_NAME = '2.5.4.3';

/** Checks a `packed` statement over `signed`, and its chain to `trust`. */
export async function checkedPacked(
    verify: Verify,
    statement: Statement,
    signed: Signed,
    trust: Trust,
): Promise<Attestation> {
    const { alg, sig, x5c } = statement;
    if (alg === undefined || sig === undefined) {
        return refuse('attestation_statement');
    }
    const bytes = message(signed);
    if (x5c === undefined) {
        // Self-attestation: the passkey signed the statement itself, under its own algorithm.
        if (alg !== BigInt(signed.algorithm)) {
            return refuse('attestation_algorithm');
        }
        return (await holds(verify, signed.key.algorithm(), signed.key.key(), bytes, sig))
            ? 'self'
            : refuse('attestation_signature');
    }
    const [own, chain] = certificates(x5c);
    if (!fits(own)) {
        return refuse('attestation_certificate');
    }
    sameModel(own, signed.aaguid);
    const algorithm = signingAlgorithm(alg, own.key(), false);
    await signedBy(verify, algorithm, own.key(), bytes, sig);
    return rooted(verify, trust, chain, true);
}

/**
 * Whether `own` is a certificate section 8.2.1 lets a packed attestation be made with: for a
 * subject that names its country, its vendor, the unit `Authenticator Attestation` and itself, no
 * authority by its basic constraints, which only a certificate of version 3 has, and naming its
 * model, where it does, in an extension that is not critical.
 */
function fits(own: x509.Certificate): boolean {
    const subject = own.subject();
    return (
        subject.text(COUNTRY) !== undefined &&
        subject.text(ORGANISATION) !== undefined &&
        subject.text(UNIT_NAME) === UNIT &&
        subject.text(COMMON_NAME) !== undefined &&
        own.basicConstraints()?.authority() === false &&
        aaguidNotCritical(own)
    );
}
