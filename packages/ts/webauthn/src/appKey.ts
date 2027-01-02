// What a server keeps of an app's key once App Attest vouched for it, as the Rust crate's `AppKey`
// writes and reads it.

import { type Bytes, same, sha256, utf8 } from '@nightworksio/lunarlight-shared';
import { PublicKey } from '@nightworksio/lunarlight-crypto';

import { MOST_APP_ID_BYTES, MOST_RECORD_BYTES } from './bounds.ts';
import { readOr } from './error.ts';
import { JsonObject } from './object.ts';
import { base64url } from '@nightworksio/lunarlight-encoding';

/**
 * Which of App Attest's two environments a key was made in, as the app's entitlement chose:
 * development while the app is built, production once it is distributed. A key of one is never
 * taken in the other.
 */
export type Environment = 'production' | 'development';

/** Every environment. */
export const ENVIRONMENTS: readonly Environment[] = ['production', 'development'];

/** The integers a `u32` holds, which a counter is. */
const U32: readonly [bigint, bigint] = [0n, 0xff_ff_ff_ffn];

/**
 * Whether `appId` is written as an App ID is: a Team ID of ten capital letters and digits, a dot,
 * and a bundle ID of parts of letters, digits and hyphens between dots, at most
 * {@link MOST_APP_ID_BYTES} in all.
 */
export function isAppId(appId: string): boolean {
    return (
        utf8(appId).length <= MOST_APP_ID_BYTES &&
        /^[A-Z0-9]{10}\.[A-Za-z0-9-](?:[A-Za-z0-9.-]*[A-Za-z0-9-])?$/u.test(appId) &&
        !appId.includes('..')
    );
}

/**
 * An app's key as a server keeps it: its id, the SHA-256 of its point; the key itself, a P-256
 * point; the App ID and the environment it was attested for; and the counter as its last assertion
 * left it.
 *
 * It holds no secret: the private half never leaves the device's Secure Enclave. It is written as
 * JSON, the same in every language, by {@link AppKey.toJson}, and read back by
 * {@link AppKey.fromJson}; an assertion answers it with its counter brought up to date, which the
 * caller keeps in its place.
 */
export class AppKey {
    /** The key's id, which the app names it by: the SHA-256 of its point. */
    readonly keyId: Bytes;
    /** The key, a P-256 point uncompressed. */
    readonly point: Bytes;
    /** The key, which checks its assertions. */
    readonly publicKey: PublicKey;
    /** The App ID of the app it was attested for. */
    readonly appId: string;
    /** The environment it was attested in. */
    readonly environment: Environment;
    /** The counter, as its last assertion left it, or 0 before any. */
    readonly counter: number;

    /** @internal */
    constructor(
        point: Bytes,
        publicKey: PublicKey,
        appId: string,
        environment: Environment,
        counter: number,
    ) {
        this.keyId = sha256(point);
        this.point = point;
        this.publicKey = publicKey;
        this.appId = appId;
        this.environment = environment;
        this.counter = counter;
    }

    /** The same key, its counter at `counter`. @internal */
    counted(counter: number): AppKey {
        return new AppKey(this.point, this.publicKey, this.appId, this.environment, counter);
    }

    /** The key as JSON: an object of its members by name, in the order of their names. */
    toJson(): string {
        return JSON.stringify({
            app_id: this.appId,
            counter: this.counter,
            environment: this.environment,
            key: base64url(this.point),
            key_id: base64url(this.keyId),
        });
    }

    /**
     * The key {@link AppKey.toJson} wrote. A member it does not write is passed over. It throws a
     * `WebAuthnError` of `app_key` where the JSON is longer than {@link MOST_RECORD_BYTES}, lacks a
     * member or holds one that is not of its type, its App ID is not one, its environment is not one
     * there is, its key is not a P-256 point written uncompressed, or its id is not the SHA-256 of
     * that point.
     */
    static fromJson(json: string | Uint8Array): AppKey {
        const members = JsonObject.read(
            typeof json === 'string' ? utf8(json) : json,
            MOST_RECORD_BYTES,
            'app_key',
        );
        const appId = members.text('app_id');
        const counter = Number(members.integer('counter', U32));
        const environment =
            ENVIRONMENTS.find((name) => name === members.text('environment')) ?? members.refuse();
        const point = members.bytes('key');
        const publicKey = readOr('app_key', () => PublicKey.ec('P-256', point));
        const keyId = members.bytes('key_id');
        if (!isAppId(appId) || !same(keyId, sha256(point))) {
            members.refuse();
        }
        return new AppKey(point, publicKey, appId, environment, counter);
    }
}
