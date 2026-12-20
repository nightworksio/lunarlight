import { type Random } from '../../bytes/src/index.ts';
import type { CredentialRecord } from './record.ts';
import { type Settings } from './settings.ts';
/**
 * What a passkey is registered for: the user's handle, at most {@link MOST_USER_BYTES} random
 * bytes and never a name or an address, which the passkey keeps and an assertion hands back, the
 * name of the account, and the name the person is shown as.
 */
export interface User {
    readonly id: Uint8Array;
    readonly name: string;
    readonly displayName: string;
}
/** What a ceremony is for: the user it registers a passkey for, or the passkeys it allows. */
type Stage = {
    readonly user: Uint8Array<ArrayBuffer>;
} | {
    readonly allowed: readonly Uint8Array<ArrayBuffer>[];
};
/**
 * A ceremony that is waiting for the browser's answer: its challenge, when it was issued, and the
 * user it registers for or the passkeys it allows. It is written as JSON, the same in every
 * language, by {@link Ceremony.toJson}, and read back by {@link Ceremony.fromJson}.
 */
export declare class Ceremony {
    #private;
    /** @internal */
    constructor(challenge: Uint8Array<ArrayBuffer>, issued: number, stage: Stage);
    /** Whether it registers a passkey, and not asks for one. */
    isRegistration(): boolean;
    /** When its challenge was issued, in seconds since 1970. */
    issued(): number;
    /** Its challenge. @internal */
    challenge(): Uint8Array<ArrayBuffer>;
    /** The handle of the user it registers a passkey for, where it does. @internal */
    user(): Uint8Array<ArrayBuffer> | undefined;
    /** The passkeys it allows, where it asks for one; none where any is taken. @internal */
    allowed(): readonly Uint8Array<ArrayBuffer>[] | undefined;
    /**
     * Throws `expired` where its challenge does not stand at `now`: up to `lifetime` seconds after
     * it was issued, the last of them included, and from {@link MOST_SKEW} seconds before. @internal
     */
    stands(lifetime: number, now: Date): void;
    /** The ceremony as JSON: an object of its members by name, in the order of their names. */
    toJson(): string;
    /**
     * The ceremony {@link Ceremony.toJson} wrote. A member it does not write is passed over. It
     * throws a `WebAuthnError` of `ceremony` where the JSON is longer than
     * {@link MOST_CEREMONY_BYTES}, lacks a member or holds one that is not of its type: `issued` is
     * an integer, written with no fraction and no exponent, of a second a timestamp holds.
     */
    static fromJson(json: string | Uint8Array): Ceremony;
    /** It is shown by when it was issued and which ceremony it is, not by its challenge. */
    toString(): string;
}
/**
 * A ceremony begun: the options to hand the browser, and the ceremony to keep until it answers. It
 * is shown by its ceremony alone, as the ceremony is shown: the options hold its challenge, and the
 * user's names and handle.
 */
export declare class Begun {
    #private;
    /** @internal */
    constructor(options: string, ceremony: Ceremony);
    /** The options as JSON, as `parseCreationOptionsFromJSON()` or `parseRequestOptionsFromJSON()` reads them. */
    options(): string;
    /** The ceremony to keep. */
    ceremony(): Ceremony;
    /** It is shown by its ceremony alone. */
    toString(): string;
}
/** Begins registering a passkey for `user`, as `RelyingParty.beginRegistration` says. @internal */
export declare function beginRegistration(settings: Settings, now: Date, user: User, excluded: readonly CredentialRecord[], random?: Random): Begun;
/** Begins asking for a passkey, as `RelyingParty.beginAuthentication` says. @internal */
export declare function beginAuthentication(settings: Settings, now: Date, allowed: readonly CredentialRecord[], random?: Random): Begun;
export {};
