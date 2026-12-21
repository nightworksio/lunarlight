import { type Algorithm, type Curve, type DigestHash, PublicKey, type Verify } from '../../crypto/src/index.ts';
import { type Signed, type Statement, type Trust } from './attestation.ts';
import type { Attestation } from './record.ts';
/**
 * The attributes a TPM's certificate names it by in its subject's other names (TPM 2.0's EK
 * profile, section 3.2.9): its maker, its model and its version, by their object identifiers'
 * bytes (2.23.133.2.1, .2 and .3). @internal
 */
export declare const TPM_ATTRIBUTES: readonly Uint8Array<ArrayBuffer>[];
/** The hash TPM 2.0 numbers `number`. @internal */
export declare function numbered(number: number): DigestHash | undefined;
/** The hash `algorithm` signs over: none for a signature a TPM does not make. @internal */
export declare function signedOver(algorithm: Algorithm): DigestHash | undefined;
/** Checks a `tpm` statement over `signed`, and its chain to `trust`. */
export declare function checkedTpm(verify: Verify, statement: Statement, signed: Signed, trust: Trust): Promise<Attestation>;
/**
 * Whether the subject's other names `value` writes hold a directory name with each of the TPM's
 * attributes. Some TPMs write each attribute in a set of its own and some all three in one, so the
 * attributes are looked for across the name's sets. @internal
 */
export declare function namesTheTpm(value: Uint8Array<ArrayBuffer>): boolean;
/** The object identifiers' bytes of the attributes the `Name` `bytes` holds. @internal */
export declare function attributes(bytes: Uint8Array<ArrayBuffer>): Uint8Array<ArrayBuffer>[] | undefined;
/** What a `pubArea` describes: the key, and the hash its name is made with. @internal */
export interface Public {
    readonly key: PublicKey;
    readonly nameAlg: number;
    readonly name: DigestHash;
}
/**
 * The key a `TPMT_PUBLIC` describes: an RSA key or an elliptic curve key on P-256 or P-384, with no
 * symmetric algorithm, and nothing after it. It throws a `WebAuthnError` of `pub_area` where it
 * describes none. @internal
 */
export declare function readPublic(area: Uint8Array<ArrayBuffer>): Public;
/** A coordinate of a point on `curve`, at the curve's full length: a TPM may leave out the zero bytes it starts with. @internal */
export declare function coordinate(written: Uint8Array<ArrayBuffer>, curve: Curve): Uint8Array<ArrayBuffer> | undefined;
/** What a `certInfo` attests: the data the ceremony gave the TPM to sign, and the name of the key it holds. @internal */
export interface Attest {
    readonly extraData: Uint8Array<ArrayBuffer>;
    readonly name: Uint8Array<ArrayBuffer>;
}
/**
 * What a `TPMS_ATTEST` of a key the TPM holds says, where it is one the TPM generated, and nothing
 * follows it. It throws a `WebAuthnError` of `cert_info` where it is not. @internal
 */
export declare function readAttest(info: Uint8Array<ArrayBuffer>): Attest;
