// What a browser hands back: the JSON its `PublicKeyCredential.toJSON()` writes, or the same parts
// given one by one.

import { utf8 } from '@nightworksio/lunarlight-shared';

import { MOST_RESPONSE_BYTES, MOST_TRANSPORTS } from './bounds.ts';
import { bytesOf } from './encoding.ts';
import { refuse } from './error.ts';
import { JsonObject } from './object.ts';
import { isTransport } from './record.ts';

/** What every response holds. */
interface Shared {
    readonly id: Uint8Array<ArrayBuffer>;
    readonly response: JsonObject;
    readonly extensions: JsonObject | undefined;
}

/**
 * What every response holds: `type`, which is `public-key`, `id` and `rawId`, the same base64url,
 * and `response`, an object; and `clientExtensionResults`, where it is written, an object.
 */
function shared(json: string | Uint8Array): Shared {
    const members = JsonObject.read(
        typeof json === 'string' ? utf8(json) : json,
        MOST_RESPONSE_BYTES,
        'response',
    );
    const id = members.text('id');
    if (members.text('type') !== 'public-key' || members.text('rawId') !== id) {
        members.refuse();
    }
    return {
        id: bytesOf(id, 'response', 1),
        response: members.object('response'),
        extensions:
            members.value('clientExtensionResults') === undefined
                ? undefined
                : members.object('clientExtensionResults'),
    };
}

/**
 * A browser's answer to a registration: the passkey's id, the client data, the attestation object,
 * and what the browser said of the passkey beside them, which only its JSON says.
 */
export class RegistrationResponse {
    /** The passkey's id. */
    readonly id: Uint8Array<ArrayBuffer>;
    /** @internal */
    readonly clientData: Uint8Array<ArrayBuffer>;
    /** @internal */
    readonly attestationObject: Uint8Array<ArrayBuffer>;
    #transports: readonly string[] = [];
    #discoverable: boolean | undefined;

    /**
     * The response of a passkey whose id is `id`, with this client data and attestation object, and
     * nothing said beside them.
     */
    constructor(id: Uint8Array, clientData: Uint8Array, attestationObject: Uint8Array) {
        this.id = Uint8Array.from(id);
        this.clientData = Uint8Array.from(clientData);
        this.attestationObject = Uint8Array.from(attestationObject);
    }

    /** The transports the browser said the passkey can be reached over, each read as one. @internal */
    transports(): readonly string[] {
        return this.#transports;
    }

    /** Whether the browser said the passkey can be found with no id named, where it said. @internal */
    discoverable(): boolean | undefined {
        return this.#discoverable;
    }

    /**
     * The response a browser's `PublicKeyCredential.toJSON()` writes for a registration. Of what it
     * says beside the passkey, the transports written as a transport's name is are kept, none twice
     * and at most {@link MOST_TRANSPORTS}, and whether the passkey can be found with no id named,
     * from the `credProps` extension; every other member is passed over. It throws a
     * `WebAuthnError` of `response` where the JSON is longer than {@link MOST_RESPONSE_BYTES} or is
     * not such a response.
     */
    static fromJson(json: string | Uint8Array): RegistrationResponse {
        const { id, response, extensions } = shared(json);
        const transports =
            response.value('transports') === undefined ? [] : kept(response.list('transports'));
        const properties =
            extensions?.value('credProps') === undefined
                ? undefined
                : extensions.object('credProps');
        const discoverable =
            properties?.value('rk') === undefined ? undefined : properties.flag('rk');
        const registration = new RegistrationResponse(
            id,
            response.bytes('clientDataJSON'),
            response.bytes('attestationObject'),
        );
        registration.#transports = Object.freeze(transports);
        registration.#discoverable = discoverable;
        return registration;
    }
}

/** The transports of `listed` that are kept, each a text. */
function kept(listed: readonly unknown[]): string[] {
    const kept: string[] = [];
    for (const name of listed) {
        if (typeof name !== 'string') {
            return refuse('response');
        }
        if (isTransport(name) && kept.length < MOST_TRANSPORTS && !kept.includes(name)) {
            kept.push(name);
        }
    }
    return kept;
}

/**
 * A browser's answer to an authentication: the passkey's id, the client data, the authenticator
 * data, the signature over both, and the user's handle where the authenticator gave it.
 */
export class AuthenticationResponse {
    /** The passkey's id, which its record is looked up by. */
    readonly id: Uint8Array<ArrayBuffer>;
    /** @internal */
    readonly clientData: Uint8Array<ArrayBuffer>;
    /** @internal */
    readonly authenticatorData: Uint8Array<ArrayBuffer>;
    /** @internal */
    readonly signature: Uint8Array<ArrayBuffer>;
    /**
     * The handle of the user the passkey says it belongs to, where it says, which a sign-in that
     * named no passkey looks the user up by. An empty one is none.
     */
    readonly userHandle: Uint8Array<ArrayBuffer> | undefined;

    /** The response of a passkey whose id is `id`, with these parts, and a user handle where one was given. */
    constructor(
        id: Uint8Array,
        clientData: Uint8Array,
        authenticatorData: Uint8Array,
        signature: Uint8Array,
        userHandle?: Uint8Array,
    ) {
        this.id = Uint8Array.from(id);
        this.clientData = Uint8Array.from(clientData);
        this.authenticatorData = Uint8Array.from(authenticatorData);
        this.signature = Uint8Array.from(signature);
        this.userHandle =
            userHandle === undefined || userHandle.length === 0
                ? undefined
                : Uint8Array.from(userHandle);
    }

    /**
     * The response a browser's `PublicKeyCredential.toJSON()` writes for an authentication. A user
     * handle that is `null` or empty is none. It throws a `WebAuthnError` of `response` as
     * {@link RegistrationResponse.fromJson} does.
     */
    static fromJson(json: string | Uint8Array): AuthenticationResponse {
        const { id, response } = shared(json);
        return new AuthenticationResponse(
            id,
            response.bytes('clientDataJSON'),
            response.bytes('authenticatorData'),
            response.bytes('signature'),
            (response.value('userHandle') ?? null) === null
                ? undefined
                : response.bytes('userHandle'),
        );
    }
}
