// The device authorization grant (RFC 8628): a device that has no browser, or no keyboard to type
// into one, asks for a code its user enters on another device, and asks for its token until the
// user has.

import type { HttpRequest } from '@nightworksio/lunarlight-http';
import type { JsonObject } from '@nightworksio/lunarlight-json';
import { inspectedAs, Secret } from '@nightworksio/lunarlight-secret';

import { secure } from './address.ts';
import { MOST_ANSWER_BYTES, body, missing, object, seconds, text } from './answer.ts';
import type { Client } from './client.ts';
import { Failure } from './failure.ts';
import { type Built, type Encoding, Form, type Secrets, held, tried } from './form.ts';
import { Grant } from './grant.ts';
import { type HttpResponse, bytesOf } from './http.ts';
import { type Preview, previewOf } from './preview.ts';
import { Sending } from './sending.ts';
import { Token } from './token.ts';

/** How long a device waits between two requests for its token, in seconds, where the service did not say (RFC 8628, section 3.2). */
export const INTERVAL = 5;

/** How many seconds longer every wait is once the service has said the device asks too often (RFC 8628, section 3.5). */
export const SLOWER = 5;

/**
 * The shortest wait between two requests, in seconds, whatever the service says: an interval of
 * none would have the device ask again at once, and on, until its codes end.
 */
export const SHORTEST = 1;

/** The error a token endpoint answers while the user has not yet approved or denied the device. */
const PENDING = 'authorization_pending';

/** The error a token endpoint answers to a device that asks too often. */
const SLOW_DOWN = 'slow_down';

/**
 * The request a device makes at the device authorization endpoint for its codes (RFC 8628, section
 * 3.1).
 *
 * Its body is the client's parameters and then the `scope`, in the order RFC 8628 lists them, and
 * any other parameter after them, as the URL Standard writes a form. The client proves itself as it
 * does at the token endpoint; a device's client is most often public (section 5.6), and names
 * itself by its id alone. It is written as a {@link Grant} is, and takes the same settings. Each
 * method answers a new one.
 */
export class DeviceAuthorization {
    readonly #added: Built;
    readonly #sending: Sending;

    private constructor(added: Built, sending: Sending) {
        this.#added = added;
        this.#sending = sending;
    }

    /** A request that asks for no scope: the service's default. */
    static of(): DeviceAuthorization {
        return new DeviceAuthorization(new Form(), Sending.DEFAULT);
    }

    /** It, asking for `scope`: the scopes, joined by spaces. */
    scope(scope: string): DeviceAuthorization {
        return this.#with('scope', scope);
    }

    /**
     * It, with the parameter `name` set to `value`: one a service asks for that RFC 8628 does not
     * define, such as the `audience` or the `resource` a token is for.
     */
    with(name: string, value: string): DeviceAuthorization {
        return this.#with(name, value);
    }

    /** It, written for an endpoint that may be plain `http` to any host, as {@link Grant.allowingHttp} says. */
    allowingHttp(): DeviceAuthorization {
        return new DeviceAuthorization(this.#added, this.#sending.allowingHttp());
    }

    /** It, writing its body's parameters in `names`' order, as {@link Grant.order} says. */
    order(names: readonly string[]): DeviceAuthorization {
        return new DeviceAuthorization(this.#added, this.#sending.order(names));
    }

    /** It, writing its body, and the client's id and secret where it sends them in HTTP Basic, in `encoding`. */
    encoding(encoding: Encoding): DeviceAuthorization {
        return new DeviceAuthorization(this.#added, this.#sending.encoding(encoding));
    }

    /** It, reading no more than `bytes` of the answer, as {@link Grant.within} says. */
    within(bytes: number): DeviceAuthorization {
        return new DeviceAuthorization(this.#added, this.#sending.within(bytes));
    }

    /** It, saying who sends it by its `User-Agent`, `agent`, as {@link Grant.identified} says. */
    identified(agent: string): DeviceAuthorization {
        return new DeviceAuthorization(this.#added, this.#sending.identified(agent));
    }

    /**
     * The request that asks the device authorization endpoint `endpoint` for a device's codes as
     * `client`, which {@link Device.read} reads the answer to. It is written as
     * {@link Grant.request} writes a token request: a `POST` of a form that asks for JSON.
     *
     * It throws `bad_url` where `endpoint` is not one a credential may be sent to, and `bad_setting`
     * where a value is empty, a parameter is named twice, its own and the client's together, the
     * order names one twice, or the agent cannot be sent.
     */
    request(endpoint: string, client: Client): HttpRequest {
        return this.#written(endpoint, client, 'sent');
    }

    /**
     * The request {@link DeviceAuthorization.request} writes, with the client's secret or assertion
     * left empty, as a {@link Preview}, as {@link Grant.preview} writes one. It throws what the
     * request throws but for an empty credential.
     */
    preview(endpoint: string, client: Client): Preview {
        return previewOf(this.#written(endpoint, client, 'emptied'));
    }

    #written(endpoint: string, client: Client, secrets: Secrets): HttpRequest {
        return this.#sending.written(endpoint, client, secrets, () =>
            client.form().followedBy(held(this.#added)),
        );
    }

    /** It, with `name` set to `value` once. */
    #with(name: string, value: string): DeviceAuthorization {
        return new DeviceAuthorization(
            tried(this.#added, (added) => added.add(name, value)),
            this.#sending,
        );
    }
}

/** What a device's codes are read as, member by member. */
interface Codes {
    readonly deviceCode: Secret;
    readonly userCode: Secret;
    readonly verificationUri: string;
    readonly verificationUriComplete: Secret | undefined;
    readonly expiresIn: number;
    readonly interval: number;
}

/**
 * What a device authorization endpoint answered (RFC 8628, section 3.2): the code the device
 * presents, the code its user enters, and where.
 *
 * Each code is a `Secret`: the device code is presented for the user's token, and whoever enters the
 * user code first approves the device as themselves (section 5.5). So is the verification URI that
 * carries the user code. The device shows the user code and the verification URI to its user alone,
 * and never the device code (section 3.3).
 */
export class Device {
    /** The code the device presents for its token, which its user never sees. */
    readonly deviceCode: Secret;
    /** The code the user enters at the verification URI. */
    readonly userCode: Secret;
    /** Where the user enters the user code: short, for a person to type. */
    readonly verificationUri: string;
    /**
     * Where the user goes with the user code already in it, such as by a QR code, where the service
     * gives one (section 3.3.1). The user code is shown beside it all the same, for the user to
     * check against what the service shows.
     */
    readonly verificationUriComplete: Secret | undefined;
    /** How long both codes last from when they were answered, in whole seconds. A negative lifetime is none. */
    readonly expiresIn: number;
    /**
     * How long the device waits at least between two requests for its token, in whole seconds: as
     * the service said, or {@link INTERVAL}, and {@link SHORTEST} at least.
     */
    readonly interval: number;

    private constructor(codes: Codes) {
        this.deviceCode = codes.deviceCode;
        this.userCode = codes.userCode;
        this.verificationUri = codes.verificationUri;
        this.verificationUriComplete = codes.verificationUriComplete;
        this.expiresIn = codes.expiresIn;
        this.interval = codes.interval;
    }

    /**
     * The codes `response` gives.
     *
     * A success that holds an `error` and no `device_code` is a refusal, as a token endpoint's is. A
     * member whose value is `null` is read as absent. A `verification_url` is read where there is no
     * `verification_uri`, as some services name it so.
     *
     * It throws `busy`, `refused` and `too_large` as {@link Token.read} throws them, since the
     * endpoint refuses as a token endpoint does (section 3.2); `tokenless` where it holds no
     * `device_code`, or an empty one; `malformed` where it is not one JSON object, each member once,
     * with an empty or no `user_code`, no verification URI or no `expires_in`, or with a member of
     * another type than RFC 8628 gives it; and `bad_url` where a verification URI is not one a user
     * may be sent to sign in at: `https`, or `http` to this machine.
     */
    static read(response: HttpResponse): Device {
        return Device.#read(response, false);
    }

    /**
     * The same, taking verification URIs that are plain `http` to any host, for a service on a
     * network the caller trusts that serves no TLS, as {@link Grant.allowingHttp} says.
     */
    static readAllowingHttp(response: HttpResponse): Device {
        return Device.#read(response, true);
    }

    static #read(response: HttpResponse, anywhere: boolean): Device {
        const root = object(body(response));
        const deviceCode = text(root, 'device_code');
        if (deviceCode === undefined) {
            throw missing(root, response.status);
        }
        if (deviceCode === '') {
            throw new Failure('tokenless');
        }
        const userCode = text(root, 'user_code');
        if (userCode === undefined || userCode === '') {
            throw new Failure('malformed');
        }
        const uri = secure(verificationUri(root), false, anywhere);
        const complete = text(root, 'verification_uri_complete');
        const verificationUriComplete =
            complete === undefined ? undefined : secure(complete, false, anywhere);
        const expiresIn = seconds(root, 'expires_in');
        if (expiresIn === undefined) {
            throw new Failure('malformed');
        }
        return new Device({
            deviceCode: Secret.named('device_code', deviceCode),
            userCode: Secret.named('user_code', userCode),
            verificationUri: uri,
            verificationUriComplete:
                verificationUriComplete === undefined
                    ? undefined
                    : Secret.named('verification_uri_complete', verificationUriComplete),
            expiresIn,
            interval: Math.max(seconds(root, 'interval') ?? INTERVAL, SHORTEST),
        });
    }

    /** The grant that presents its device code at the token endpoint. */
    grant(): Grant {
        return Grant.deviceCode(this.deviceCode);
    }

    /** The polling for its token, starting at its interval. */
    polling(): Polling {
        return Polling.every(this.interval);
    }

    /** What came with it, each code in it redacted: its JSON, and what Node's inspector prints. */
    toJSON(): object {
        return {
            deviceCode: this.deviceCode,
            userCode: this.userCode,
            verificationUri: this.verificationUri,
            verificationUriComplete: this.verificationUriComplete ?? null,
            expiresIn: this.expiresIn,
            interval: this.interval,
        };
    }
}

inspectedAs(Device, 'Device', (one) => one.toJSON());

/** The verification URI of `root`: its `verification_uri`, or its `verification_url` where it has none. */
function verificationUri(root: JsonObject): string {
    const uri = text(root, 'verification_uri') ?? text(root, 'verification_url');
    if (uri === undefined) {
        throw new Failure('malformed');
    }
    return uri;
}

/**
 * A device asking for its token until its user has answered (RFC 8628, section 3.5): how long it
 * waits before it asks again, and how that grows.
 *
 * Each answer of the token endpoint is read through {@link Polling.read}. One that says the user has
 * not yet answered gives no token, and the device waits its {@link Polling.interval} before it asks
 * again; one that says the device asks too often lengthens that wait, and every one after it, by
 * five seconds, or to the interval the answer states where that is longer, as some services state
 * one. Every other refusal ends the polling, the user's denial (`access_denied`) and the codes' end
 * (`expired_token`) among them, as the RFC asks: the failure names its code. It reads no clock: the
 * caller waits, and stops at the codes' end, {@link Device.expiresIn} after they were answered.
 */
export class Polling {
    #interval: number;

    private constructor(interval: number) {
        this.#interval = interval;
    }

    /**
     * The polling that waits `interval` seconds between two requests, and {@link SHORTEST} at
     * least.
     */
    static every(interval: number): Polling {
        return new Polling(Math.max(interval, SHORTEST));
    }

    /** How long it waits between two requests now, in whole seconds. */
    get interval(): number {
        return this.#interval;
    }

    /**
     * The token `response`, the token endpoint's answer to the device's grant, gives; or none, where
     * the user has not yet answered, and the device waits its {@link Polling.interval} before it asks
     * again.
     *
     * It throws what {@link Token.read} throws, but for a refusal named `authorization_pending` or
     * `slow_down`, which are waits. `busy` is a wait the caller chooses, by its `retryAfter` where
     * the service said.
     */
    read(response: HttpResponse): Token | undefined {
        try {
            return Token.read(response);
        } catch (error) {
            const code = (error as Failure).code;
            if (code === SLOW_DOWN) {
                const slower = Math.min(this.#interval + SLOWER, Number.MAX_SAFE_INTEGER);
                this.#interval = Math.max(slower, stated(response) ?? 0);
            } else if (code !== PENDING) {
                throw error;
            }
            return undefined;
        }
    }

    /**
     * It, after a request that had no answer for the time the caller allowed, which the device asks
     * less often after (RFC 8628, section 3.5): every wait is twice as long. How long it waits now.
     */
    timedOut(): number {
        this.#interval = Math.min(this.#interval * 2, Number.MAX_SAFE_INTEGER);
        return this.#interval;
    }
}

/** The interval the refusal `response` states, where it states one as a whole number of seconds. */
function stated(response: HttpResponse): number | undefined {
    const read = bytesOf(response);
    if (read === null || read.length > MOST_ANSWER_BYTES) {
        return undefined;
    }
    try {
        return seconds(object(read), 'interval');
    } catch {
        // An interval that is no whole number, in an answer that may be no JSON, is passed over.
        return undefined;
    }
}
