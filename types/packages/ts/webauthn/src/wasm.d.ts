import { type Random } from '../../bytes/src/index.ts';
import { Begun, Ceremony, type User } from './ceremony.ts';
import type { Authenticated, Registered } from './check.ts';
import { CredentialRecord } from './record.ts';
import type { AuthenticationResponse, RegistrationResponse } from './response.ts';
/**
 * The version of this package. A module is used only where it carries the ceremonies at this
 * version, since one of another version may answer otherwise.
 */
export declare const VERSION = "0.0.0";
/**
 * What this package asks of the module. Each request and each answer is JSON. A check answers at
 * once, since the module verifies with its own code, and is awaited all the same.
 */
export interface Module {
    readonly versions: () => string;
    readonly webauthnBeginRegistration: (request: string, random: Uint8Array) => string;
    readonly webauthnBeginAuthentication: (request: string, random: Uint8Array) => string;
    readonly webauthnFinishRegistration: (request: string) => string | Promise<string>;
    readonly webauthnFinishAuthentication: (request: string) => string | Promise<string>;
}
/**
 * Makes every `RelyingParty` begin and check its ceremonies through the wasm module from now on,
 * where it carries them at this package's version, and answers whether it does.
 *
 * Give it the module's exports once the module is started, or a promise of them, such as
 * `import('../../wasm/src/index.ts')`. A module that is missing, not started, built without
 * `webauthn` or of another version is refused, and the package's own code is used, which answers
 * the same: {@link whyNot} says which of those it was. The call made last decides, whichever
 * settles first, and one that is refused puts the package's own code back.
 *
 * With `required`, it is {@link requireWasm}: a module that is refused rejects with a
 * `ModuleRequired`, and the package's own code never answers from then on.
 */
export declare function useWasm(given: unknown, options?: {
    readonly required?: boolean;
}): Promise<boolean>;
/**
 * Takes `given` as {@link useWasm} does, and from now on requires a module: where it is refused,
 * this rejects with a `ModuleRequired`, and so does every later ceremony that finds none in use, so
 * that the package's own code never answers in the module's place. The requirement stays for as
 * long as the package is loaded, whatever is given after.
 */
export declare function requireWasm(given: unknown): Promise<void>;
/** Why the package's own code answers and no module, in words for a log, or nothing where one does. */
export declare function whyNot(): string | undefined;
/**
 * The module the ceremonies are handed to, or nothing where the package's own code answers. A
 * ceremony checked with `verify`, a verifier of the caller's own where it is not `ours`, is the
 * package's own code's to answer, since the module checks every signature with its own; where a
 * module is required, that is refused. @internal
 *
 * @throws `ModuleRequired` where a module is required and none is in use, and a `TypeError` where
 * one is required and the caller hands a verifier of its own.
 */
export declare function handed(verify?: unknown, ours?: unknown): Module | undefined;
/** Begins registering a passkey through the module, as `RelyingParty.beginRegistration` says. @internal */
export declare function begunRegistration(asked: Module, configuration: string, now: Date, user: User, excluded: readonly CredentialRecord[], random?: Random): Begun;
/** Begins asking for a passkey through the module, as `RelyingParty.beginAuthentication` says. @internal */
export declare function begunAuthentication(asked: Module, configuration: string, now: Date, allowed: readonly CredentialRecord[], random?: Random): Begun;
/** Checks a registration through the module, as `RelyingParty.register` says. @internal */
export declare function registered(asked: Module, configuration: string, ceremony: Ceremony, response: RegistrationResponse, now: Date): Promise<Registered>;
/** Checks an authentication through the module, as `RelyingParty.authenticate` says. @internal */
export declare function authenticated(asked: Module, configuration: string, ceremony: Ceremony, response: AuthenticationResponse, record: CredentialRecord, now: Date): Promise<Authenticated>;
