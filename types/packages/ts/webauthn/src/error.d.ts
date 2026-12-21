import { CryptoError, KeyError, x509 } from '../../crypto/src/index.ts';
import { type Code, type Explain, Problem } from '../../problem/src/index.ts';
/** What each kind means, word for word what the crate says, in the order a ceremony is checked in. */
declare const SAYS: {
    readonly configuration: "the configuration is not a JSON object of the names a configuration has, each of its type";
    readonly rp_id: "the relying party's id is not a domain written in lower case";
    readonly app_id: "the App IDs are none, or one is not a Team ID, a dot and a bundle ID, or is given twice";
    readonly android_apps: "the Android apps are none, or one is not a package name with its signing certificates' SHA-256, or is given twice";
    readonly origins: "the origins are none, or one is not an https origin, http on localhost or an Android app's, or is given twice";
    readonly top_origins: "a top origin is not an https origin or http on localhost, or is given twice";
    readonly algorithms: "the algorithms are none, or one is given twice or is not one a passkey signs with here";
    readonly formats: "the formats are none but compound, or one is given twice or is not an attestation format read here";
    readonly roots: "a root is not a certificate or is given twice, is given for a format not allowed or with no chain, or a format of chains alone has none";
    readonly status_list: "the status list is not an object of entries named by serial numbers, or is given where android-key is not allowed";
    readonly lifetime: "a challenge stands for 30 seconds at the least and 10 minutes at most";
    readonly user: "a name is empty or longer than 1024 bytes, or the user's handle is not 1 to 64 bytes";
    readonly listed: "more than 64 passkeys are listed";
    readonly random: "the host gave no random bytes for the challenge";
    readonly record: "the passkey's stored record cannot be read";
    readonly app_key: "the app's stored key cannot be read";
    readonly response: "the response is not the JSON of a passkey's response to this ceremony";
    readonly ceremony: "the pending ceremony cannot be read, or is of the other ceremony";
    readonly expired: "the challenge was issued longer ago than it stands for, or ahead of the time it is checked at";
    readonly not_allowed: "the passkey is not one this ceremony allowed";
    readonly user_handle: "the user handle is missing, or is not the passkey's user's";
    readonly client_data: "the client data is not a JSON object with each member of its type";
    readonly type: "the client data is of another ceremony";
    readonly challenge: "the client data's challenge is not the ceremony's";
    readonly origin: "the page or the app is not one of the configured origins";
    readonly cross_origin: "the ceremony ran in a frame of another origin";
    readonly top_origin: "the page the frame ran in is not one of the configured top origins";
    readonly attestation_object: "the attestation object is not a CBOR map of fmt, attStmt and authData alone";
    readonly assertion: "the assertion is not a CBOR map of signature and authenticatorData alone";
    readonly authenticator_data: "the authenticator data is not written as its flags say";
    readonly rp_id_hash: "the authenticator data is for another relying party";
    readonly user_present: "the authenticator did not see the user present";
    readonly user_verified: "the authenticator did not verify the user";
    readonly backup_state: "the passkey says it is backed up and cannot be";
    readonly backup_eligible: "the passkey can be backed up where that is refused, or says otherwise of it than it did";
    readonly id: "the passkey's id is longer than 1023 bytes or not the one the response names";
    readonly algorithm: "the passkey's algorithm is not one the relying party takes";
    readonly public_key: "the passkey's public key cannot be read or is too short to trust";
    readonly unsupported_format: "the attestation's format is not one read here";
    readonly format_not_allowed: "the attestation's format is not one the relying party allows";
    readonly attestation_statement: "the attestation statement is not written as its format writes one";
    readonly certificate: "a certificate of the attestation cannot be read";
    readonly attestation_certificate: "the attestation's certificate is not what its format requires";
    readonly aaguid: "the attestation's certificate names another model than the authenticator data";
    readonly environment: "the app's key is of an App Attest environment not taken";
    readonly attestation_algorithm: "the attestation statement's algorithm is not the passkey's, its key's or its format's";
    readonly pub_area: "the TPM's description of the key cannot be read";
    readonly attested_key: "the key the attestation vouches for is not the passkey's";
    readonly key_id: "the key Apple certified is not the one the app named";
    readonly cert_info: "what the TPM signed is not of this key and this ceremony";
    readonly nonce: "the certificate Apple made for the passkey is of another ceremony";
    readonly key_description: "the Android key's description is unreadable, of another challenge, or of a key not made as it must be";
    readonly software: "the Android key is kept in software";
    readonly security_level: "the Android key is kept below the security level taken";
    readonly root_of_trust: "the Android key's phone is unlocked or did not boot verified";
    readonly android_app: "the Android key was made for no app taken";
    readonly attestation_signature: "the attestation's signature does not hold";
    readonly revoked: "a certificate of the Android key's chain is one Google's status list names";
    readonly chain: "the attestation's certificates are not a chain";
    readonly no_root: "the attestation's chain reaches none of the relying party's roots";
    readonly signature: "the signature does not hold";
    readonly counter: "the signature counter did not go up, or an attested key has signed before";
    readonly unverifiable: "the verifier would not check the signature";
};
/** What went wrong, by the name it has in every language. */
export type Kind = keyof typeof SAYS;
/** Every kind, in the order a ceremony is checked in, as Rust declares them. */
export declare const KINDS: readonly Kind[];
/** What `kind` means, as the crate says it. */
export declare function says(kind: Kind): string;
/** Whose refusal a `WebAuthnError` passes on. */
type Cause = KeyError | CryptoError | x509.X509Error | x509.ChainError;
/**
 * Why a relying party was not built, a ceremony not begun, or a response refused: its kind, with
 * the key's, the verifier's, a certificate's or a chain's own refusal where one of them refused. It
 * holds nothing of what was handed over.
 *
 * The kinds are for the caller's logs: a person is shown one refusal whatever the kind, since one
 * that tells a wrong origin from a wrong challenge from a wrong signature answers whoever probes it.
 */
export declare class WebAuthnError extends Error implements Explain {
    readonly name = "WebAuthnError";
    /** What went wrong, the same in every language. */
    readonly kind: Kind;
    /** The refusal of the passkey's key, where that is why. */
    readonly key: KeyError | undefined;
    /** The refusal of the verifier, where that is why. */
    readonly crypto: CryptoError | undefined;
    /** Why a certificate of the attestation could not be read, where that is why. */
    readonly certificate: x509.X509Error | undefined;
    /**
     * The rule of a chain the attestation's certificates broke, where that is why. A chain that
     * reaches no root is `no_root`, which a relying party may allow.
     */
    readonly chain: x509.ChainError | undefined;
    /** @internal */
    constructor(kind: Kind, cause?: Cause);
    explain(code: Code): Problem;
}
/** Throws a refusal of `kind`. */
export declare function refuse(kind: Kind): never;
/**
 * What `read` answers, or a refusal of `kind` where it throws: for a reader of another package,
 * such as CBOR's, whose refusal is this package's `kind` where it reads what a browser handed over.
 */
export declare function readOr<T>(kind: Kind, read: () => T): T;
export {};
