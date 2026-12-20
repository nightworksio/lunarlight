import { type Verify } from '../../crypto/src/index.ts';
import type { Ceremony } from './ceremony.ts';
import { CredentialRecord } from './record.ts';
import type { AuthenticationResponse, RegistrationResponse } from './response.ts';
import { type Settings } from './settings.ts';
/** A passkey registered: its record, for the caller to keep under the user, and what the ceremony said. */
export interface Registered {
    readonly record: CredentialRecord;
    /** Whether the authenticator verified the user. */
    readonly userVerified: boolean;
    /** The extensions the authenticator answered with, a CBOR map, where it answered any. */
    readonly extensions: Uint8Array<ArrayBuffer> | undefined;
}
/** A person signed in with a passkey: its record as it is now, for the caller to keep, and what the ceremony said. */
export interface Authenticated {
    readonly record: CredentialRecord;
    /** Whether the authenticator verified the user. */
    readonly userVerified: boolean;
    /** Whether the signature counter did not go up, as a sign that the passkey was copied. */
    readonly counterRegressed: boolean;
    /** The extensions the authenticator answered with, a CBOR map, where it answered any. */
    readonly extensions: Uint8Array<ArrayBuffer> | undefined;
}
/** Checks a registration, as `RelyingParty.register` says. @internal */
export declare function register(settings: Settings, verify: Verify, ceremony: Ceremony, response: RegistrationResponse, now: Date): Promise<Registered>;
/** Checks an assertion, as `RelyingParty.authenticate` says. @internal */
export declare function authenticate(settings: Settings, verify: Verify, ceremony: Ceremony, response: AuthenticationResponse, record: CredentialRecord, now: Date): Promise<Authenticated>;
