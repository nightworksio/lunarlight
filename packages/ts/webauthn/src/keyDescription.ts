// What an Android phone says of a key its keystore keeps, read out of the key's certificate by
// itself, as the Rust crate's `KeyDescription` reads it, for a server that checks a chain its own
// way: one that never learns the challenge its app drew, which `AndroidAttest.attest` asks for.

import { textOf } from '@nightworksio/lunarlight-shared';
import type { x509 } from '@nightworksio/lunarlight-crypto';

import { bootedVerified, described } from './android.ts';
import { type SecurityLevel, namedBy, numbered } from './androidAttest.ts';
import { refuse } from './error.ts';

/**
 * Where a key comes from, as a keystore numbers it (`KeyOrigin` of Android's KeyMint): made by the
 * keystore and never outside; derived by it from another key; taken in from outside in the clear;
 * not kept by the keystore; or taken in from outside, wrapped for the secure hardware.
 */
export type KeyOrigin = 'generated' | 'derived' | 'imported' | 'unknown' | 'securely_imported';

/** Every origin, in the order Android numbers them. */
export const KEY_ORIGINS: readonly KeyOrigin[] = [
    'generated',
    'derived',
    'imported',
    'unknown',
    'securely_imported',
];

/** A package a key was made for, as the operating system names it. */
export interface AndroidPackage {
    readonly name: string;
    /** Its version code when the key was made. */
    readonly version: bigint;
}

/**
 * What a key's certificate says of it: a claim, and no proof. Anybody can write a certificate that
 * says anything, so nothing here is to be believed until each of these has been checked, all of
 * which `AndroidAttest.attest` checks itself:
 *
 * 1. The chain reaches one of `ANDROID_ATTESTATION_ROOTS` at the moment it is asked of:
 *    `x509.Check`, the dates of the key's own certificate set aside, as the phone wrote them.
 * 2. No certificate of the chain is on Google's status list (`StatusList.revokes`): the keys of
 *    phones leak, and a leaked key signs any description.
 * 3. The key whose certificate it is signed something for this exchange. A chain is no secret, and
 *    whoever saw one can send it again. That is what the challenge is for; a server that does not
 *    know it has to have the key sign one of its own.
 * 4. `bootedVerified` is `true`, before anything the operating system wrote is believed: the
 *    packages and the signers are its word, and on an unlocked phone it says what its owner likes.
 * 5. The levels, the origin, the packages and the signers are those the server takes.
 *
 * One check is made here, since it takes the whole chain and is easily forgotten: the description
 * is the only one in the chain, as Android trusts the one nearest to the root alone.
 */
export interface KeyDescription {
    /** The challenge the key was made with, whoever drew it. */
    readonly challenge: Uint8Array<ArrayBuffer>;
    /** Where the attestation was made. */
    readonly attestationLevel: SecurityLevel;
    /** Where the key is kept. */
    readonly keyLevel: SecurityLevel;
    /** The lower of the two, which is how far the description is to be believed. */
    readonly securityLevel: SecurityLevel;
    /** Where the key comes from, as the secure hardware says, where it does. */
    readonly hardwareOrigin: KeyOrigin | undefined;
    /** Where the key comes from, as the operating system says, where it does. */
    readonly softwareOrigin: KeyOrigin | undefined;
    /** Whether any app on the phone may use the key, as either of the two says. */
    readonly forAllApplications: boolean;
    /**
     * Whether the secure hardware says the phone's bootloader is locked and verified boot checked
     * every stage to the key built into it.
     */
    readonly bootedVerified: boolean;
    /** The packages the key was made for, in the order they are written: the operating system's word. */
    readonly packages: readonly AndroidPackage[];
    /** The SHA-256 of each certificate those packages are signed with: the operating system's word. */
    readonly signers: readonly Uint8Array<ArrayBuffer>[];
}

/**
 * What the first certificate of `chain`, the key's own, says of its key. No signature, date, root or
 * status list is asked of, as {@link KeyDescription} says: a description nobody vouches for is read
 * like any other. It throws a `WebAuthnError` of `key_description` where the key's own certificate
 * carries no description, or one above it carries one too; where it is not written as Android writes
 * one; and where it names an origin there is none of, the app twice, a package by what is no text,
 * or a signer by what is no SHA-256.
 */
export function unverifiedKeyDescription(chain: readonly x509.Certificate[]): KeyDescription {
    const description = described(chain) ?? refuse('key_description');
    const { software, hardware } = description;
    const application = namedBy(description);
    const packages = (application?.packages ?? []).map(([name, version]) => ({
        name: textOf(name) ?? refuse('key_description'),
        version,
    }));
    const signers = application?.digests ?? [];
    if (signers.some((signer) => signer.length !== 32)) {
        return refuse('key_description');
    }
    return Object.freeze({
        challenge: description.challenge,
        attestationLevel: numbered(description.attested),
        keyLevel: numbered(description.kept),
        securityLevel: numbered(Math.min(description.attested, description.kept)),
        hardwareOrigin: originOf(hardware.origin),
        softwareOrigin: originOf(software.origin),
        forAllApplications: software.allApplications || hardware.allApplications,
        bootedVerified: bootedVerified(description),
        packages,
        signers,
    });
}

/** The origin the content of an `INTEGER` numbers, where a list writes one. @internal */
export function originOf(written: Uint8Array | undefined): KeyOrigin | undefined {
    if (written === undefined) {
        return undefined;
    }
    const [number] = written;
    const named = number === undefined ? undefined : KEY_ORIGINS[number];
    return named !== undefined && written.length === 1 ? named : refuse('key_description');
}
