import { type Verify } from '../../crypto/src/index.ts';
import { type Signed, type Statement, type Trust } from './attestation.ts';
import type { Attestation } from './record.ts';
/** The extension the key's description is written in. @internal */
export declare const KEY_DESCRIPTION = "1.3.6.1.4.1.11129.2.1.17";
/**
 * What a phone's root of trust says of its boot, as far as it is read here: whether its bootloader
 * is locked, and its verified boot state. @internal
 */
export interface RootOfTrust {
    readonly locked: boolean;
    readonly state: number;
}
/**
 * What a list of authorizations says, as far as it is read here: the key's purposes, its origin,
 * whether any app may use it, the phone's root of trust, and the app it was made for, each time it
 * is written, which a reader of that app holds to once. @internal
 */
export interface Authorizations {
    readonly purpose: readonly Uint8Array<ArrayBuffer>[] | undefined;
    readonly origin: Uint8Array<ArrayBuffer> | undefined;
    readonly allApplications: boolean;
    readonly rootOfTrust: RootOfTrust | undefined;
    readonly applications: readonly Uint8Array<ArrayBuffer>[];
}
/** What a key's description says, as far as it is read here. @internal */
export interface Description {
    /** Where the attestation was made. */
    readonly attested: number;
    /** Where the key is kept. */
    readonly kept: number;
    /** The challenge the key was certified for. */
    readonly challenge: Uint8Array<ArrayBuffer>;
    /** What the operating system enforces. */
    readonly software: Authorizations;
    /** What the keystore's secure hardware enforces. */
    readonly hardware: Authorizations;
}
/**
 * Checks an `android-key` statement over `signed`, and its chain to `trust`. The dates of the key's
 * own certificate are the phone's, which no authority vouched for, so they are set aside.
 */
export declare function checkedAndroid(verify: Verify, statement: Statement, signed: Signed, trust: Trust): Promise<Attestation>;
/**
 * The description an extension's `value` holds: a `KeyDescription` of its two versions and
 * security levels, the challenge, the key's unique id, and its two lists of authorizations, in
 * that order. Fields a later version adds after them are passed over. @internal
 */
export declare function readDescription(value: Uint8Array<ArrayBuffer>): Description | undefined;
/**
 * Whether the key was made by the keystore to sign, as both lists together say: each that names
 * the key's origin or purpose names those of a generated key that signs, and one of them names
 * each. @internal
 */
export declare function madeToSign(description: Description): boolean;
/**
 * Whether the keystore made the key rather than took it in from outside, as both lists together
 * say: each that names the key's origin names a generated key's, and one of them names it.
 * @internal
 */
export declare function madeByKeystore(description: Description): boolean;
/** Whether the secure hardware itself says the keystore made the key. @internal */
export declare function generatedInHardware(description: Description): boolean;
/**
 * Whether the secure hardware itself says the phone booted as its maker built it: its bootloader
 * locked, and verified boot checked every stage to the key built into the phone. On a phone that
 * does not, the operating system is not the one the hardware vouches for, and what it writes in its
 * own list, the app among it, can say anything. What the operating system says of its own boot is
 * not asked, for that reason. @internal
 */
export declare function bootedVerified(description: Description): boolean;
/**
 * The content of each field naming the app the key was made for, the operating system's and the
 * hardware's, in that order: an `OCTET STRING` holding the app's `AttestationApplicationId`.
 * @internal
 */
export declare function applications(description: Description): Uint8Array<ArrayBuffer>[];
/** Whether the key is kept and was attested in the phone's secure hardware, which made it to sign. @internal */
export declare function inHardware(description: Description): boolean;
/** Whether a key's purposes are to sign (`KM_PURPOSE_SIGN`), and only that. @internal */
export declare function signs(purposes: readonly Uint8Array<ArrayBuffer>[]): boolean;
/** A security level, as its one byte: software, the trusted environment or a secure chip. @internal */
export declare function level(content: Uint8Array<ArrayBuffer> | undefined): number | undefined;
/**
 * The authorizations an `AuthorizationList`'s content holds, each a field tagged by its number and
 * written inside that tag. A field read here that is written twice, or not as it is read, refuses
 * the list. @internal
 */
export declare function readAuthorizations(content: Uint8Array<ArrayBuffer> | undefined): Authorizations | undefined;
/**
 * The root of trust a field's content holds: a `SEQUENCE` of the key verified boot checks with, an
 * `OCTET STRING`; whether the bootloader is locked, a `BOOLEAN`; and the verified boot state, an
 * `ENUMERATED` of one byte. The hash of the boot a later version adds after them is passed over. A
 * keystore may write true as any byte but zero, as BER does, and it is read so, since refusing it
 * would refuse a phone over how its keystore spells a flag the hardware signs. @internal
 */
export declare function readRootOfTrust(content: Uint8Array<ArrayBuffer>): RootOfTrust | undefined;
/** The contents of the integers of the `SET OF INTEGER` that is the whole of `bytes`. @internal */
export declare function integers(bytes: Uint8Array<ArrayBuffer>): Uint8Array<ArrayBuffer>[] | undefined;
