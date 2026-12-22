import { type Item } from '../../cbor/src/index.ts';
/** The passkey an authenticator made, as its data says, its key not yet read as a key. */
export interface Attested {
    /** The AAGUID of the authenticator's model, all zeros where it names none. */
    readonly aaguid: Uint8Array<ArrayBuffer>;
    /** The passkey's id. */
    readonly id: Uint8Array<ArrayBuffer>;
    /** The passkey's public key, in its COSE form. */
    readonly key: Uint8Array<ArrayBuffer>;
}
/**
 * The authenticator data, read: the hash of the relying party's id, the flags, the signature
 * counter, and the passkey's id and key and the extensions where the flags say they follow.
 *
 * The bytes are read within bounds and in full: attested data only where its flag is set,
 * extensions only where theirs is, and nothing after them. The two bits Web Authentication leaves
 * for later are passed over.
 */
export declare class AuthenticatorData {
    #private;
    /** The SHA-256 of the relying party's id it was made for. */
    readonly rpIdHash: Uint8Array<ArrayBuffer>;
    /** Whether the authenticator saw the user present. */
    readonly userPresent: boolean;
    /** Whether the authenticator verified the user. */
    readonly userVerified: boolean;
    /** Whether the passkey can be backed up. */
    readonly backupEligible: boolean;
    /** Whether the passkey is backed up. */
    readonly backupState: boolean;
    /** The signature counter, 0 where the authenticator counts nothing. */
    readonly signCount: number;
    /** The passkey the authenticator made, where the data attests one. */
    readonly attested: Attested | undefined;
    /** The extensions, a CBOR map, where the authenticator answered any. */
    readonly extensions: Uint8Array<ArrayBuffer> | undefined;
    private constructor();
    /** Each extension as its name, a text, and its value, none where there are none. @internal */
    named(): readonly (readonly [Item, Item])[];
    /**
     * The authenticator data `bytes` hold. It throws a `WebAuthnError` of `authenticator_data`
     * where they are shorter than their fixed part, the attested data or the extensions are not
     * written as their flags say, or something follows them.
     */
    static read(given: Uint8Array): AuthenticatorData;
    /**
     * The authenticator data App Attest writes in `given`, read as {@link AuthenticatorData.read}
     * reads one, but for its extensions: App Attest writes them after the attested data without
     * the flag that says they follow, so whatever follows is read as them. @internal
     */
    static readUnflagged(given: Uint8Array): AuthenticatorData;
}
