import { type Algorithm, x509 } from '../../crypto/src/index.ts';
import { StatusList } from './status.ts';
/** Whether the authenticator is to verify the user, beside seeing that someone is there. */
export type UserVerification = 'required' | 'preferred' | 'discouraged';
/** Whether the authenticator keeps the passkey where it can find it with no id named. */
export type Discoverable = 'required' | 'preferred' | 'discouraged';
/**
 * What a signature counter that did not go up means: the assertion is refused (`increasing`), or
 * taken and said so (`unchecked`). A passkey that is synced counts nothing and writes 0 each time,
 * which is no sign of anything.
 */
export type Counter = 'increasing' | 'unchecked';
/** Whether a passkey that can be backed up, as a synced one is, is taken. */
export type Backup = 'allowed' | 'refused';
/**
 * An attestation format. Each but `none` and `compound` vouches for the passkey by a chain of
 * certificates to a root the relying party gives for that format, and `packed` may also be signed
 * by the passkey itself. `compound` carries two or more statements of the other formats, each of
 * which must hold, and each of a format the relying party allows. `android-safetynet` is not read:
 * Google does not issue it, and it is refused as a format not read here.
 */
export type Format = 'none' | 'packed' | 'tpm' | 'android-key' | 'fido-u2f' | 'apple' | 'compound';
/**
 * Whether an attestation whose chain reaches none of the relying party's roots is refused, or
 * taken and recorded as uncertified.
 */
export type Unrooted = 'refused' | 'allowed';
/**
 * Where an Android key may be kept for its attestation to be taken: in the phone's secure hardware
 * alone, or in software too.
 */
export type Keystore = 'hardware' | 'software';
/** The roots of each format a chain of that format is checked to. */
export type Roots = Readonly<Partial<Record<Format, readonly x509.Certificate[]>>>;
/** Every format read here, in the order the Rust crate names them. */
export declare const FORMATS: readonly Format[];
/** Whether `format` vouches by a chain alone, which a root must be given for. */
export declare function chained(format: Format): boolean;
/** What a relying party is configured with, each setting but the first three optional. */
export interface Configuration {
    /** Its id, the domain its passkeys are for, in lower case. */
    readonly id: string;
    /** Its name, which a browser shows. */
    readonly name: string;
    /** The exact origins of its pages and apps. */
    readonly origins: readonly string[];
    /** The pages a ceremony may run in a frame of, none by default. */
    readonly topOrigins?: readonly string[];
    readonly userVerification?: UserVerification;
    readonly discoverable?: Discoverable;
    /** The COSE numbers of the algorithms it takes, preferred first. */
    readonly algorithms?: readonly number[];
    readonly formats?: readonly Format[];
    /** The roots each format's chain is checked to, none by default. */
    readonly roots?: Roots;
    /** Google's status list, which an Android key's chain is checked against, none by default. */
    readonly statusList?: StatusList | undefined;
    readonly unrooted?: Unrooted;
    readonly keystore?: Keystore;
    readonly counter?: Counter;
    readonly backup?: Backup;
    /** The seconds a challenge stands for. */
    readonly lifetime?: number;
}
/** A configuration with every setting given. */
export type Settings = Required<Configuration>;
/**
 * The settings `configuration` gives, with the defaults for each it leaves out, where they hold.
 * Each is read as what it is, since a caller in JavaScript may hand over any value: a setting not
 * of its type, a word not one of its setting's, a lifetime that is not a whole number of seconds
 * or a root that is no certificate, is refused as `configuration`, a format not read here as
 * `formats`, and roots of what is no format as `roots`, before any setting is checked. It then
 * throws a `WebAuthnError` of the first that does not hold: `rp_id`, `user` (the name), `origins`,
 * `top_origins`, `algorithms`, `formats`, `roots`, `status_list`, `lifetime`. Every list is copied and frozen, so
 * that the caller's lists are left to the caller and the settings never change.
 */
export declare function built(configuration: Configuration): Settings;
/** The roots a chain of `format` is checked to. */
export declare function rootsOf(settings: Settings, format: Format): readonly x509.Certificate[];
/**
 * Whether a format `settings` take can vouch by a chain, so that the options ask the browser to
 * hand the authenticator's attestation over as it was made.
 */
export declare function wantsChains(settings: Settings): boolean;
/**
 * The settings a configuration's JSON describes, as the Rust crate reads it: an object with `id`,
 * `name` and `origins`, and, each where the default is not wanted, `top_origins`,
 * `user_verification`, `discoverable`, `algorithms`, `formats`, `roots` (an object of each
 * format's roots, a list of certificates in DER, each in base64 with its padding), `status_list`
 * (Google's status list, the object it serves), `unrooted`, `keystore`, `counter`, `backup` and
 * `lifetime`. It throws a `WebAuthnError` of `configuration`
 * where the JSON is not such an object, and as {@link built} refuses.
 */
export declare function readConfiguration(json: string | Uint8Array): Settings;
/**
 * The JSON of `settings`, as the Rust crate reads a configuration: every setting written by its name
 * in Rust, each root a certificate in DER in base64 with its padding, and the status list by the
 * serial numbers it names. It is read as the same settings. @internal
 */
export declare function writtenConfiguration(settings: Settings): string;
/** The root `written` writes, a certificate in DER in base64 with its padding, as every configuration writes one. */
export declare function root(written: string): x509.Certificate;
/** `value` as a list. */
export declare function list(value: unknown): readonly unknown[];
/** `value` as a certificate already read. */
export declare function certificate(value: unknown): x509.Certificate;
/** `value` as a list of texts. */
export declare function texts(value: unknown): string[];
/** Whether every item of `items` is `fit` and none is given twice. */
export declare function listedOnce<T>(items: readonly T[], fit: (item: T) => boolean): boolean;
/** Whether no root of `roots` is given twice, a root being the same where its DER is. */
export declare function rootsOnce(roots: readonly x509.Certificate[]): boolean;
/** Whether `settings` take a passkey whose key is for `algorithm`. */
export declare function takes(settings: Settings, algorithm: Algorithm): boolean;
