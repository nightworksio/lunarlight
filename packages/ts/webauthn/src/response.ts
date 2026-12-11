// What a browser hands back: the JSON its `PublicKeyCredential.toJSON()` writes, or the same parts
// given one by one.

import { jsonObject, utf8 } from '@nightworksio/lunarlight-bytes';
import { fromBase64url } from '@nightworksio/lunarlight-crypto';

import { MOST_RESPONSE_BYTES, MOST_TRANSPORTS } from './bounds.ts';
import { WebAuthnError } from './error.ts';
import { isTransport } from './record.ts';

type Members = Readonly<Record<string, unknown>>;

/** What every response holds. */
interface Shared {
    readonly id: Uint8Array<ArrayBuffer>;
    readonly response: Members;
    readonly extensions: Members | undefined;
}

/** `value` as an object, where it is one. */
function object(value: unknown): Members | undefined {
    return typeof value === 'object' && value !== null && !Array.isArray(value)
        ? (value as Members)
        : undefined;
}

/**
 * What every response holds: `type`, which is `public-key`, `id` and `rawId`, the same base64url,
 * and `response`, an object; and `clientExtensionResults`, where it is written, an object.
 */
function shared(json: string | Uint8Array): Shared | undefined {
    const bytes = typeof json === 'string' ? utf8(json) : json;
    const members = bytes.length > MOST_RESPONSE_BYTES ? undefined : jsonObject(bytes);
    const written = members?.['id'];
    const results = members?.['clientExtensionResults'];
    const extensions = object(results);
    const response = object(members?.['response']);
    const id = typeof written === 'string' ? fromBase64url(written) : undefined;
    return members?.['type'] === 'public-key' &&
        members['rawId'] === written &&
        id !== undefined &&
        id.length > 0 &&
        response !== undefined &&
        (results === undefined || extensions !== undefined)
        ? { id, response, extensions }
        : undefined;
}

/** The bytes of the base64url member `name`. */
function bytes(members: Members, name: string): Uint8Array<ArrayBuffer> | undefined {
    const value = members[name];
    return typeof value === 'string' ? fromBase64url(value) : undefined;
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
        const read = shared(json);
        const response = read?.response;
        const clientData = response === undefined ? undefined : bytes(response, 'clientDataJSON');
        const attestationObject =
            response === undefined ? undefined : bytes(response, 'attestationObject');
        const listed = response?.['transports'];
        const transports = listed === undefined ? [] : kept(listed);
        const properties = read?.extensions?.['credProps'];
        const rk = object(properties)?.['rk'];
        if (
            read === undefined ||
            clientData === undefined ||
            attestationObject === undefined ||
            transports === undefined ||
            (properties !== undefined && object(properties) === undefined) ||
            (rk !== undefined && typeof rk !== 'boolean')
        ) {
            throw new WebAuthnError('response');
        }
        const registration = new RegistrationResponse(read.id, clientData, attestationObject);
        registration.#transports = Object.freeze(transports);
        registration.#discoverable = rk;
        return registration;
    }
}

/** The transports of `listed` that are kept, or nothing where it is not a list of texts. */
function kept(listed: unknown): string[] | undefined {
    if (
        !Array.isArray(listed) ||
        !(listed as readonly unknown[]).every((name) => typeof name === 'string')
    ) {
        return undefined;
    }
    const kept: string[] = [];
    for (const name of listed as readonly string[]) {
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
        const read = shared(json);
        const response = read?.response;
        const clientData = response === undefined ? undefined : bytes(response, 'clientDataJSON');
        const data = response === undefined ? undefined : bytes(response, 'authenticatorData');
        const signature = response === undefined ? undefined : bytes(response, 'signature');
        const handle = response?.['userHandle'] ?? null;
        const userHandle =
            handle === null
                ? new Uint8Array()
                : typeof handle === 'string'
                  ? fromBase64url(handle)
                  : undefined;
        if (
            read === undefined ||
            clientData === undefined ||
            data === undefined ||
            signature === undefined ||
            userHandle === undefined
        ) {
            throw new WebAuthnError('response');
        }
        return new AuthenticationResponse(read.id, clientData, data, signature, userHandle);
    }
}
