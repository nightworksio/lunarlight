import { type PublicKey, type Verify, x509 } from '../../crypto/src/index.ts';
import { StatusList } from './status.ts';
/**
 * Google's roots of Android's key attestation, as Google publishes them at
 * https://android.googleapis.com/attestation/root: its RSA root, which holds until 15 March 2042,
 * and its ECDSA root on P-384, Key Attestation CA1, which holds until 15 July 2035. Each is DER in
 * base64 with padding, as a configuration writes a root. A chain may end in an earlier certificate
 * of the RSA root, of the same name and key, which reaches this one.
 */
export declare const ANDROID_ATTESTATION_ROOTS: readonly string[];
/**
 * Where a key is kept and its attestation made, from the least to the most guarded, as a key's
 * description numbers them: in software, in the phone's trusted execution environment, or in a
 * secure chip of its own, StrongBox.
 */
export type SecurityLevel = 'software' | 'trusted_environment' | 'strong_box';
/** Every security level, from the least to the most guarded. */
export declare const SECURITY_LEVELS: readonly SecurityLevel[];
/** An app a check takes: its package name, and the SHA-256 of each certificate it may be signed with. */
export interface AndroidApp {
    readonly package: string;
    readonly signatures: readonly Uint8Array[];
}
/** What an Android key attestation check is configured with. */
export interface AndroidAttestConfiguration {
    /** The apps taken. */
    readonly apps: readonly AndroidApp[];
    /** The least security level taken, the trusted environment by default. */
    readonly securityLevel?: SecurityLevel;
    /**
     * Whether a key from a phone whose bootloader is unlocked or that did not boot verified is
     * taken, which it is not by default. Such a phone's operating system can name any app in a key's
     * description, so a key from it does not show that the app is the one it names: set it only
     * where a key of a genuine phone, whatever app holds it, is enough.
     */
    readonly trustUnlockedOrUnverifiedDevices?: boolean;
    /** The roots a chain is checked to, Google's by default. */
    readonly roots?: readonly x509.Certificate[];
    /** Google's status list, none by default. */
    readonly statusList?: StatusList | undefined;
}
/** A key attested: the key, for the caller to keep, and what the attestation said of it. */
export interface AndroidAttested {
    /** The key, which checks what the app signs with it afterwards. */
    readonly key: PublicKey;
    /** The package name of the app it was made for, one the check takes. */
    readonly package: string;
    /** The version code of that app when the key was made. */
    readonly version: bigint;
    /** The lower of where the key is kept and where its attestation was made. */
    readonly securityLevel: SecurityLevel;
}
/**
 * How Android's key attestations are checked: the apps taken, the least security level taken,
 * whether a phone that is unlocked or did not boot verified is trusted, which it is not by default,
 * the roots a chain must reach, Google's by default, and Google's status list, where the caller
 * hands it over. It is built once, by {@link AndroidAttest.of} or {@link AndroidAttest.fromJson}, and a
 * configuration that could not hold is refused then.
 *
 * Its signatures are checked by `@nightworksio/lunarlight-crypto-rustcrypto`'s `verify` unless the
 * caller hands over another.
 */
export declare class AndroidAttest {
    #private;
    private constructor();
    /**
     * The check `configuration` describes, with the trusted environment or above, a phone locked and
     * booted verified alone, Google's roots and no status list where it names none. Each value is read as what it is, since a caller in
     * JavaScript may hand over any: one not of its type, or a security level not one there is, is
     * refused as `configuration`. It then throws a `WebAuthnError` of the first that does not hold:
     * `android_apps`, no app, or one whose package name is not one, with no signature, a signature
     * not of 32 bytes or one twice, or two of one package; and `roots`, roots given and none, or one
     * given twice. Every list is copied and frozen.
     */
    static of(configuration: AndroidAttestConfiguration): AndroidAttest;
    /**
     * The check a configuration's JSON describes, as the Rust crate reads it: an object with `apps`,
     * a list of objects of a `package` and its `signatures`, each the SHA-256 of a certificate in
     * base64url, and, each where the default is not wanted, `security_level`, its name,
     * `trust_unlocked_or_unverified_devices`, `true` or `false`, `roots`, a list of certificates in
     * DER, each in base64 with its padding, and `status_list`, Google's status list as it serves it. It throws a `WebAuthnError` of `configuration` where the JSON is
     * longer than {@link MOST_CONFIGURATION_BYTES} or is not such an object, a member is not of its
     * type or the security level is not one there is; of `android_apps` where a signature is not 32
     * bytes in base64url; of `roots` where a root is not a certificate in base64; of `status_list`
     * where the status list is not one; and as {@link AndroidAttest.of} refuses.
     */
    static fromJson(json: string | Uint8Array): AndroidAttest;
    /** The apps it takes. */
    apps(): readonly AndroidApp[];
    /** The least security level it takes. */
    securityLevel(): SecurityLevel;
    /** Whether it trusts a phone whose bootloader is unlocked or that did not boot verified. */
    trustsUnlockedOrUnverifiedDevices(): boolean;
    /** The roots a chain is checked to. */
    roots(): readonly x509.Certificate[];
    /** Google's status list, where it was given one. */
    statusList(): StatusList | undefined;
    /**
     * Checks `chain`, the certificates' DER the keystore answered for a key made with `challenge`,
     * the key's own first, at `now`, and answers the key and what was said of it. It is refused by
     * the first check it fails, in this order: the chain holds 1 to `MOST_CHAIN` certificates
     * (`chain`), each read (`certificate`); the first carries a description, which names the app
     * once at the most, names `challenge`, lets no other app use the key and says the keystore made
     * it (`key_description`); the key is kept at the security level taken or above
     * (`security_level`); above software, unless the check trusts an unlocked or unverified phone,
     * the secure hardware says the phone's bootloader is locked and it booted verified
     * (`root_of_trust`); the app is one taken (`android_app`); no certificate is on the status list
     * (`revoked`); and the chain reaches a root (`chain`, `no_root`). It rejects with a
     * `WebAuthnError` of that check.
     */
    attest(chain: readonly Uint8Array[], challenge: Uint8Array, now: Date, verify?: Verify): Promise<AndroidAttested>;
}
/**
 * The app a key's description names, its `AttestationApplicationId`: the packages that share the
 * app's user, each with its version code, and the SHA-256 of each certificate they are signed with.
 * @internal
 */
export interface Application {
    readonly packages: readonly (readonly [Uint8Array<ArrayBuffer>, bigint])[];
    readonly digests: readonly Uint8Array<ArrayBuffer>[];
}
/**
 * The app `field`, a field's content, names: an `OCTET STRING` holding a `SEQUENCE` of a `SET` of
 * packages, each a `SEQUENCE` of its name, an `OCTET STRING`, and its version, an `INTEGER`, and a
 * `SET` of digests, each an `OCTET STRING`, and nothing else. @internal
 */
export declare function readApplication(field: Uint8Array<ArrayBuffer>): Application | undefined;
/** The version code an `INTEGER`'s content writes, of 1 to 8 bytes, in two's complement. @internal */
export declare function versionCode(content: Uint8Array | undefined): bigint | undefined;
