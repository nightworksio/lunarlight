// The passkey ceremonies, which the wasm module answers where it was given one that matches this
// package, and the package's own code otherwise. The two answer the same.
//
// Everything crosses as the JSON the Rust crate reads and writes: the relying party's
// configuration, the ceremony, the records and the browser's response. The challenge is drawn here,
// from the caller's random or the host's, and handed beside the request, so the module draws nothing
// of its own.

import { HOST_RANDOM, type Random, secondsOf } from '@nightworksio/lunarlight-shared';
import { handoff, through, translated } from '@nightworksio/lunarlight-handoff';

import { CHALLENGE_LENGTH } from './bounds.ts';
import { Begun, Ceremony, type User } from './ceremony.ts';
import type { Authenticated, Registered } from './check.ts';
import { KINDS, type Kind, WebAuthnError } from './error.ts';
import { CredentialRecord } from './record.ts';
import type { AuthenticationResponse, RegistrationResponse } from './response.ts';
import { base64url } from '@nightworksio/lunarlight-encoding';

/**
 * The version of this package. A module is used only where it carries the ceremonies at this
 * version, since one of another version may answer otherwise.
 */
export const VERSION = '0.0.0';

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

const taken = handoff<Module>('webauthn', VERSION, [
    'webauthnBeginRegistration',
    'webauthnBeginAuthentication',
    'webauthnFinishRegistration',
    'webauthnFinishAuthentication',
]);

/**
 * Makes every `RelyingParty` begin and check its ceremonies through the wasm module from now on,
 * where it carries them at this package's version, and answers whether it does.
 *
 * Give it the module's exports once the module is started, or a promise of them, such as
 * `import('@nightworksio/lunarlight-wasm')`. A module that is missing, not started, built without
 * `webauthn` or of another version is refused, and the package's own code is used, which answers
 * the same: {@link whyNot} says which of those it was. The call made last decides, whichever
 * settles first, and one that is refused puts the package's own code back.
 *
 * With `required`, it is {@link requireWasm}: a module that is refused rejects with a
 * `ModuleRequired`, and the package's own code never answers from then on.
 */
export async function useWasm(
    given: unknown,
    options?: { readonly required?: boolean },
): Promise<boolean> {
    if (options?.required === true) {
        await taken.require(given);
        return true;
    }
    return taken.use(given);
}

/**
 * Takes `given` as {@link useWasm} does, and from now on requires a module: where it is refused,
 * this rejects with a `ModuleRequired`, and so does every later ceremony that finds none in use, so
 * that the package's own code never answers in the module's place. The requirement stays for as
 * long as the package is loaded, whatever is given after.
 */
export async function requireWasm(given: unknown): Promise<void> {
    await taken.require(given);
}

/** Why the package's own code answers and no module, in words for a log, or nothing where one does. */
export function whyNot(): string | undefined {
    return taken.whyNot();
}

/**
 * The module the ceremonies are handed to, or nothing where the package's own code answers. A
 * ceremony checked with `verify`, a verifier of the caller's own where it is not `ours`, is the
 * package's own code's to answer, since the module checks every signature with its own; where a
 * module is required, that is refused. @internal
 *
 * @throws `ModuleRequired` where a module is required and none is in use, and a `TypeError` where
 * one is required and the caller hands a verifier of its own.
 */
export function handed(verify?: unknown, ours?: unknown): Module | undefined {
    const asked = taken.module();
    if (verify === ours) {
        return asked;
    }
    if (taken.required()) {
        throw new TypeError(
            'a module that is required checks every signature with its own verifier',
        );
    }
    return undefined;
}

/** Begins registering a passkey through the module, as `RelyingParty.beginRegistration` says. @internal */
export function begunRegistration(
    asked: Module,
    configuration: string,
    now: Date,
    user: User,
    excluded: readonly CredentialRecord[],
    random: Random = HOST_RANDOM,
): Begun {
    const request = {
        configuration,
        now: millis(now),
        user: { id: [...user.id], name: user.name, display_name: user.displayName },
        excluded: excluded.map((record) => record.toJson()),
    };
    return begun(
        through(
            () => asked.webauthnBeginRegistration(JSON.stringify(request), drawn(random)),
            refusal,
        ),
    );
}

/** Begins asking for a passkey through the module, as `RelyingParty.beginAuthentication` says. @internal */
export function begunAuthentication(
    asked: Module,
    configuration: string,
    now: Date,
    allowed: readonly CredentialRecord[],
    random: Random = HOST_RANDOM,
): Begun {
    const request = {
        configuration,
        now: millis(now),
        allowed: allowed.map((record) => record.toJson()),
    };
    return begun(
        through(
            () => asked.webauthnBeginAuthentication(JSON.stringify(request), drawn(random)),
            refusal,
        ),
    );
}

/** Checks a registration through the module, as `RelyingParty.register` says. @internal */
export async function registered(
    asked: Module,
    configuration: string,
    ceremony: Ceremony,
    response: RegistrationResponse,
    now: Date,
): Promise<Registered> {
    const discoverable = response.discoverable();
    const request = {
        configuration,
        ceremony: ceremony.toJson(),
        response: answered(
            response.id,
            {
                clientDataJSON: base64url(response.clientData),
                attestationObject: base64url(response.attestationObject),
                transports: response.transports(),
            },
            // What the browser said of the passkey beside the response, which its JSON alone says.
            discoverable === undefined ? {} : { credProps: { rk: discoverable } },
        ),
        now: millis(now),
    };
    const answer = (await finished(() =>
        asked.webauthnFinishRegistration(JSON.stringify(request)),
    )) as Finished;
    return {
        record: CredentialRecord.fromJson(answer.record),
        userVerified: answer.user_verified,
        extensions: bytesOr(answer.extensions),
    };
}

/** Checks an authentication through the module, as `RelyingParty.authenticate` says. @internal */
export async function authenticated(
    asked: Module,
    configuration: string,
    ceremony: Ceremony,
    response: AuthenticationResponse,
    record: CredentialRecord,
    now: Date,
): Promise<Authenticated> {
    const request = {
        configuration,
        ceremony: ceremony.toJson(),
        response: answered(response.id, {
            clientDataJSON: base64url(response.clientData),
            authenticatorData: base64url(response.authenticatorData),
            signature: base64url(response.signature),
            userHandle: response.userHandle === undefined ? null : base64url(response.userHandle),
        }),
        record: record.toJson(),
        now: millis(now),
    };
    const answer = (await finished(() =>
        asked.webauthnFinishAuthentication(JSON.stringify(request)),
    )) as Finished & { readonly counter_regressed: boolean };
    return {
        record: CredentialRecord.fromJson(answer.record),
        userVerified: answer.user_verified,
        counterRegressed: answer.counter_regressed,
        extensions: bytesOr(answer.extensions),
    };
}

/** What `call` answers, read as JSON, or what the package's own code throws for what it threw. */
async function finished(call: () => string | Promise<string>): Promise<unknown> {
    let answer: string;
    try {
        answer = await call();
    } catch (error) {
        throw translated(error, refusal);
    }
    return JSON.parse(answer);
}

/** What the module answers for a ceremony it checked. */
interface Finished {
    readonly record: string;
    readonly user_verified: boolean;
    readonly extensions: readonly number[] | null;
}

/**
 * The milliseconds `now` is, as the module reads a moment. A moment no timestamp holds is refused as
 * the package's own code refuses it, before anything is handed over.
 */
function millis(now: Date): number {
    if (secondsOf(now) === undefined) {
        throw new RangeError(`${String(now)} is no moment a timestamp holds`);
    }
    return now.getTime();
}

/**
 * A challenge drawn from `random`. Where it throws, none is handed over, and the module refuses that
 * as `random` once it has checked what comes before, as the package's own code does.
 */
function drawn(random: Random): Uint8Array<ArrayBuffer> {
    const challenge = new Uint8Array(CHALLENGE_LENGTH);
    try {
        random(challenge);
    } catch {
        return new Uint8Array();
    }
    return challenge;
}

/** The ceremony begun that the module answers: the options, and the ceremony to keep. */
function begun(answer: string): Begun {
    const { options, ceremony } = JSON.parse(answer) as {
        readonly options: string;
        readonly ceremony: string;
    };
    return new Begun(options, Ceremony.fromJson(ceremony));
}

/**
 * A browser's response as its `toJSON()` writes it, for the passkey `id`, with the parts `response`
 * holds and the extensions it answered.
 */
function answered(id: Uint8Array, response: object, extensions: object = {}): string {
    const written = base64url(id);
    return JSON.stringify({
        id: written,
        rawId: written,
        type: 'public-key',
        response,
        clientExtensionResults: extensions,
    });
}

/** The bytes the module answers as a list, or nothing where it answers `null`. */
function bytesOr(listed: readonly number[] | null): Uint8Array<ArrayBuffer> | undefined {
    return listed === null ? undefined : Uint8Array.from(listed);
}

/** The package's refusal for the module's of `kind`, or nothing where the kind is none of its own. */
function refusal(kind: string): WebAuthnError | undefined {
    return (KINDS as readonly string[]).includes(kind)
        ? new WebAuthnError(kind as Kind)
        : undefined;
}
