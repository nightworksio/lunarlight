// A ceremony begun: the options a browser is handed, and what the relying party keeps until the
// browser answers.
//
// Nothing is kept here. The relying party stores the ceremony where it keeps what belongs to the
// person's session, hands it back with the browser's answer, and drops it after that answer,
// whether it was taken or refused, so that one challenge is answered once. A ceremony kept where
// the person can change it, such as in a cookie, is sealed first.

import {
    EARLIEST_TIMESTAMP,
    HOST_RANDOM,
    LATEST_TIMESTAMP,
    type Random,
    secondsOf,
    utf8,
} from '@nightworksio/lunarlight-shared';

import {
    CHALLENGE_LENGTH,
    FEWEST_CHALLENGE_BYTES,
    MOST_CEREMONY_BYTES,
    MOST_CHALLENGE_BYTES,
    MOST_ID_BYTES,
    MOST_LISTED,
    MOST_NAME_BYTES,
    MOST_SKEW,
    MOST_USER_BYTES,
} from './bounds.ts';
import { bytesOf } from './encoding.ts';
import { refuse } from './error.ts';
import { JsonObject } from './object.ts';
import type { CredentialRecord } from './record.ts';
import { type Settings, wantsChains } from './settings.ts';
import { ceremonyOf, handed } from './wasm.ts';
import { base64url } from '@nightworksio/lunarlight-encoding';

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
type Stage =
    | { readonly user: Uint8Array<ArrayBuffer> }
    | { readonly allowed: readonly Uint8Array<ArrayBuffer>[] };

/**
 * A ceremony that is waiting for the browser's answer: its challenge, when it was issued, and the
 * user it registers for or the passkeys it allows. It is written as JSON, the same in every
 * language, by {@link Ceremony.toJson}, and read back by {@link Ceremony.fromJson}.
 */
export class Ceremony {
    readonly #challenge: Uint8Array<ArrayBuffer>;
    readonly #issued: number;
    readonly #stage: Stage;

    /** @internal */
    constructor(challenge: Uint8Array<ArrayBuffer>, issued: number, stage: Stage) {
        this.#challenge = challenge;
        this.#issued = issued;
        this.#stage = stage;
    }

    /** Whether it registers a passkey, and not asks for one. */
    isRegistration(): boolean {
        return 'user' in this.#stage;
    }

    /** When its challenge was issued, in seconds since 1970. */
    issued(): number {
        return this.#issued;
    }

    /** Its challenge. @internal */
    challenge(): Uint8Array<ArrayBuffer> {
        return this.#challenge;
    }

    /** The handle of the user it registers a passkey for, where it does. @internal */
    user(): Uint8Array<ArrayBuffer> | undefined {
        return 'user' in this.#stage ? this.#stage.user : undefined;
    }

    /** The passkeys it allows, where it asks for one; none where any is taken. @internal */
    allowed(): readonly Uint8Array<ArrayBuffer>[] | undefined {
        return 'allowed' in this.#stage ? this.#stage.allowed : undefined;
    }

    /**
     * Throws `expired` where its challenge does not stand at `now`: up to `lifetime` seconds after
     * it was issued, the last of them included, and from {@link MOST_SKEW} seconds before. @internal
     */
    stands(lifetime: number, now: Date): void {
        const second = seconds(now);
        if (this.#issued > second + MOST_SKEW || second > this.#issued + lifetime) {
            refuse('expired');
        }
    }

    /** The ceremony as JSON: an object of its members by name, in the order of their names. */
    toJson(): string {
        const challenge = base64url(this.#challenge);
        const stage = this.#stage;
        return 'user' in stage
            ? JSON.stringify({
                  challenge,
                  issued: this.#issued,
                  type: 'registration',
                  user: base64url(stage.user),
              })
            : JSON.stringify({
                  allowed: stage.allowed.map((id) => base64url(id)),
                  challenge,
                  issued: this.#issued,
                  type: 'authentication',
              });
    }

    /**
     * The ceremony {@link Ceremony.toJson} wrote. A member it does not write is passed over. It
     * throws a `WebAuthnError` of `ceremony` where the JSON is longer than
     * {@link MOST_CEREMONY_BYTES}, lacks a member or holds one that is not of its type: `issued` is
     * an integer, written with no fraction and no exponent, of a second a timestamp holds.
     */
    static fromJson(json: string | Uint8Array): Ceremony {
        const asked = handed();
        return Ceremony.read(asked === undefined ? json : ceremonyOf(asked, json));
    }

    /** The same by the package's own code, which reads what the module answers. @internal */
    static read(json: string | Uint8Array): Ceremony {
        return read(typeof json === 'string' ? utf8(json) : json);
    }

    /** It is shown by when it was issued and which ceremony it is, not by its challenge. */
    toString(): string {
        return `Ceremony { registration: ${String(this.isRegistration())}, issued: ${String(this.#issued)}, .. }`;
    }
}

/** The seconds a timestamp holds, which a ceremony is issued at. */
const TIMESTAMPS: readonly [bigint, bigint] = [
    BigInt(EARLIEST_TIMESTAMP),
    BigInt(LATEST_TIMESTAMP),
];

/**
 * `now` in whole seconds since 1970.
 *
 * @throws {RangeError} where it is no moment a timestamp holds, an Invalid Date among them, at
 * which no challenge is issued or stands
 */
function seconds(now: Date): number {
    const second = secondsOf(now);
    if (second === undefined) {
        throw new RangeError(`${String(now)} is no moment a timestamp holds`);
    }
    return second;
}

/** The ceremony `json` writes. */
function read(json: Uint8Array): Ceremony {
    const members = JsonObject.read(json, MOST_CEREMONY_BYTES, 'ceremony');
    const challenge = members.bytes('challenge', FEWEST_CHALLENGE_BYTES, MOST_CHALLENGE_BYTES);
    const issued = Number(members.integer('issued', TIMESTAMPS));
    switch (members.text('type')) {
        case 'registration':
            return new Ceremony(challenge, issued, {
                user: members.bytes('user', 1, MOST_USER_BYTES),
            });
        case 'authentication': {
            const listed = members.list('allowed');
            if (listed.length > MOST_LISTED) {
                members.refuse();
            }
            return new Ceremony(challenge, issued, {
                allowed: listed.map((id) => bytesOf(id, 'ceremony', 1, MOST_ID_BYTES)),
            });
        }
        default:
            return members.refuse();
    }
}

/**
 * A ceremony begun: the options to hand the browser, and the ceremony to keep until it answers. It
 * is shown by its ceremony alone, as the ceremony is shown: the options hold its challenge, and the
 * user's names and handle.
 */
export class Begun {
    readonly #options: string;
    readonly #ceremony: Ceremony;

    /** @internal */
    constructor(options: string, ceremony: Ceremony) {
        this.#options = options;
        this.#ceremony = ceremony;
    }

    /** The options as JSON, as `parseCreationOptionsFromJSON()` or `parseRequestOptionsFromJSON()` reads them. */
    options(): string {
        return this.#options;
    }

    /** The ceremony to keep. */
    ceremony(): Ceremony {
        return this.#ceremony;
    }

    /** It is shown by its ceremony alone. */
    toString(): string {
        return `Begun { ceremony: ${this.#ceremony.toString()}, .. }`;
    }
}

/** Begins registering a passkey for `user`, as `RelyingParty.beginRegistration` says. @internal */
export function beginRegistration(
    settings: Settings,
    now: Date,
    user: User,
    excluded: readonly CredentialRecord[],
    random: Random = HOST_RANDOM,
): Begun {
    const issued = seconds(now);
    if (
        user.id.length === 0 ||
        user.id.length > MOST_USER_BYTES ||
        user.name.length === 0 ||
        utf8(user.name).length > MOST_NAME_BYTES ||
        utf8(user.displayName).length > MOST_NAME_BYTES
    ) {
        refuse('user');
    }
    const challenge = drawn(random, excluded.length);
    const options = {
        // Unless an attestation's chain is checked, the browser is asked to hand none over, which
        // spares the person the question whether to tell the relying party what their
        // authenticator is.
        attestation: wantsChains(settings) ? 'direct' : 'none',
        authenticatorSelection: {
            requireResidentKey: settings.discoverable === 'required',
            residentKey: settings.discoverable,
            userVerification: settings.userVerification,
        },
        challenge: base64url(challenge),
        excludeCredentials: excluded.map(descriptor),
        extensions: { credProps: true },
        pubKeyCredParams: settings.algorithms.map((alg) => ({ alg, type: 'public-key' })),
        rp: { id: settings.id, name: settings.name },
        timeout: settings.lifetime * 1000,
        user: { displayName: user.displayName, id: base64url(user.id), name: user.name },
    };
    return new Begun(
        JSON.stringify(options),
        new Ceremony(challenge, issued, { user: Uint8Array.from(user.id) }),
    );
}

/** Begins asking for a passkey, as `RelyingParty.beginAuthentication` says. @internal */
export function beginAuthentication(
    settings: Settings,
    now: Date,
    allowed: readonly CredentialRecord[],
    random: Random = HOST_RANDOM,
): Begun {
    const issued = seconds(now);
    const challenge = drawn(random, allowed.length);
    const options = {
        allowCredentials: allowed.map(descriptor),
        challenge: base64url(challenge),
        rpId: settings.id,
        timeout: settings.lifetime * 1000,
        userVerification: settings.userVerification,
    };
    return new Begun(
        JSON.stringify(options),
        new Ceremony(challenge, issued, {
            allowed: allowed.map((record) => record.id),
        }),
    );
}

/** A challenge drawn from `random`, for a ceremony that names `listed` passkeys. */
function drawn(random: Random, listed: number): Uint8Array<ArrayBuffer> {
    if (listed > MOST_LISTED) {
        refuse('listed');
    }
    const challenge = new Uint8Array(CHALLENGE_LENGTH);
    try {
        random(challenge);
    } catch {
        refuse('random');
    }
    return challenge;
}

/** A passkey as the options name it: its id, and its transports where the browser said. */
function descriptor(record: CredentialRecord): Readonly<Record<string, unknown>> {
    return record.transports.length === 0
        ? { id: base64url(record.id), type: 'public-key' }
        : { id: base64url(record.id), transports: record.transports, type: 'public-key' };
}
