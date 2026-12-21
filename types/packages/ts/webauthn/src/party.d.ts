import { type Random } from '../../bytes/src/index.ts';
import type { Verify } from '../../crypto/src/index.ts';
import { type Begun, type Ceremony, type User } from './ceremony.ts';
import { type Authenticated, type Registered } from './check.ts';
import type { CredentialRecord } from './record.ts';
import type { AuthenticationResponse, RegistrationResponse } from './response.ts';
import { type Configuration } from './settings.ts';
/**
 * A relying party: its id, the origins its pages and apps are at, and what it takes from a passkey.
 * It is built once, by {@link RelyingParty.of} or {@link RelyingParty.fromJson}, and a
 * configuration that could not hold is refused then, not when the first person registers.
 *
 * Its signatures are checked by `@nightworksio/lunarlight-crypto-rustcrypto`'s `verify` unless the
 * caller hands over another.
 *
 * Where `useWasm` was given the wasm module, every ceremony is begun and checked by it, with the
 * Rust crate's own verifier, and answers the same; a ceremony checked with a verifier of the
 * caller's own is checked by the package's own code, and refused with a `TypeError` where the
 * module is required. Where `requireWasm` was called and no module is in use, every ceremony throws
 * a `ModuleRequired`.
 */
export declare class RelyingParty {
    #private;
    private constructor();
    /**
     * The relying party `configuration` describes, with the defaults for each setting it leaves
     * out: the user verified, a passkey kept where it can be found, the `ALGORITHMS`, `none` and
     * `packed` self-attestation, no frame of another origin, a counter that must go up where one
     * counts, synced passkeys taken, and a challenge that stands for `LIFETIME` seconds. It throws
     * a `WebAuthnError` of the first setting that could not hold, or that is not of its type, and
     * keeps a frozen copy of each list it is given.
     */
    static of(configuration: Configuration): RelyingParty;
    /** The relying party a configuration's JSON describes, as the Rust crate reads it. */
    static fromJson(json: string | Uint8Array): RelyingParty;
    /** Its id, the domain its passkeys are for. */
    id(): string;
    /** The origins of the pages and apps its ceremonies run on. */
    origins(): readonly string[];
    /** The COSE numbers of the algorithms it takes, preferred first. */
    algorithms(): readonly number[];
    /**
     * Begins registering a passkey for `user` at `now`: a challenge drawn from `random`, the host's
     * own by default, and the options that ask the browser for a passkey, one none of `excluded` is
     * on the same authenticator as. It throws a `WebAuthnError` of `user`, `listed` or `random`,
     * and a `RangeError` where `now` is no moment a timestamp holds, such as an Invalid Date.
     */
    beginRegistration(now: Date, user: User, excluded?: readonly CredentialRecord[], random?: Random): Begun;
    /**
     * Begins asking for a passkey at `now`: a challenge drawn from `random`, and the options that
     * ask the browser for one of `allowed`, or, where none is named, for any passkey of this
     * relying party the person chooses, which names its user. It throws a `WebAuthnError` of
     * `listed` or `random`, and a `RangeError` where `now` is no moment a timestamp holds.
     */
    beginAuthentication(now: Date, allowed?: readonly CredentialRecord[], random?: Random): Begun;
    /**
     * Checks a browser's answer to the registration `ceremony` began, at `now`, and answers the
     * passkey's record. It rejects with a `WebAuthnError` of the first check that fails, in the
     * order the Rust crate's `RelyingParty::register` gives, and with a `RangeError` where `now`
     * is no moment a timestamp holds.
     */
    register(ceremony: Ceremony, response: RegistrationResponse, now: Date, verify?: Verify): Promise<Registered>;
    /**
     * Checks a browser's answer to the authentication `ceremony` began, at `now`, with the passkey
     * of `record`, and answers the record brought up to date, for the caller to keep in its place.
     * It rejects with a `WebAuthnError` of the first check that fails, in the order the Rust
     * crate's `RelyingParty::authenticate` gives, and with a `RangeError` where `now` is no moment
     * a timestamp holds.
     */
    authenticate(ceremony: Ceremony, response: AuthenticationResponse, record: CredentialRecord, now: Date, verify?: Verify): Promise<Authenticated>;
}
