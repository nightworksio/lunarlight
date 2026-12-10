// What a relying party is configured with, read and checked when it is built, as the Rust crate's
// `RelyingParty` is.

import { jsonObject, utf8 } from '@nightworksio/lunarlight-bytes';
import { type Algorithm, fromCose, keyOf } from '@nightworksio/lunarlight-crypto';

import {
    ALGORITHMS,
    FEWEST_LIFETIME,
    LIFETIME,
    MOST_CONFIGURATION_BYTES,
    MOST_LIFETIME,
    MOST_NAME_BYTES,
} from './bounds.ts';
import { refuse } from './error.ts';
import { isDomain, isOrigin } from './origin.ts';

/** Whether the authenticator is to verify the user, beside seeing that someone is there. */
export type UserVerification = 'required' | 'preferred' | 'discouraged';

/** Whether the authenticator keeps the passkey where it can find it with no id named. */
export type Discoverable = 'required' | 'preferred' | 'discouraged';

/**
 * What a signature counter that did not go up means: the assertion is refused (`increasing`), or
 * taken and said so (`unchecked`). A passkey that is synced counts nothing and writes 0 each time,
 * which is no sign of anything.
 */
export type Counter = 'increasing' | 'unchecked';

/** Whether a passkey that can be backed up, as a synced one is, is taken. */
export type Backup = 'allowed' | 'refused';

/** An attestation format: `none`, or `packed`, whose self-attestation the passkey signs itself. */
export type Format = 'none' | 'packed';

/** The three words of a requirement, in the order the options write them. */
const LEVELS: readonly string[] = ['required', 'preferred', 'discouraged'];

/** Every format read here. */
export const FORMATS: readonly Format[] = ['none', 'packed'];

/** What a relying party is configured with, each setting but the first three optional. */
export interface Configuration {
    /** Its id, the domain its passkeys are for, in lower case. */
    readonly id: string;
    /** Its name, which a browser shows. */
    readonly name: string;
    /** The exact origins of its pages and apps. */
    readonly origins: readonly string[];
    /** The pages a ceremony may run in a frame of, none by default. */
    readonly topOrigins?: readonly string[];
    readonly userVerification?: UserVerification;
    readonly discoverable?: Discoverable;
    /** The COSE numbers of the algorithms it takes, preferred first. */
    readonly algorithms?: readonly number[];
    readonly formats?: readonly Format[];
    readonly counter?: Counter;
    readonly backup?: Backup;
    /** The seconds a challenge stands for. */
    readonly lifetime?: number;
}

/** A configuration with every setting given. */
export type Settings = Required<Configuration>;

/** The members of a configuration's JSON, in the order they are read in, by their names in Rust. */
const MEMBERS = [
    'id',
    'name',
    'origins',
    'top_origins',
    'user_verification',
    'discoverable',
    'algorithms',
    'formats',
    'counter',
    'backup',
    'lifetime',
] as const;

/**
 * The settings `configuration` gives, with the defaults for each it leaves out, where they hold.
 * It throws a `WebAuthnError` of the first that does not: `rp_id`, `user` (the name),
 * `origins`, `top_origins`, `algorithms`, `formats`, `lifetime`.
 */
export function built(configuration: Configuration): Settings {
    const settings: Settings = {
        id: configuration.id,
        name: configuration.name,
        origins: configuration.origins,
        topOrigins: configuration.topOrigins ?? [],
        userVerification: configuration.userVerification ?? 'required',
        discoverable: configuration.discoverable ?? 'preferred',
        algorithms: configuration.algorithms ?? ALGORITHMS,
        formats: configuration.formats ?? FORMATS,
        counter: configuration.counter ?? 'increasing',
        backup: configuration.backup ?? 'allowed',
        lifetime: configuration.lifetime ?? LIFETIME,
    };
    if (!isDomain(settings.id)) {
        refuse('rp_id');
    }
    if (settings.name.length === 0 || utf8(settings.name).length > MOST_NAME_BYTES) {
        refuse('user');
    }
    if (
        settings.origins.length === 0 ||
        !listedOnce(settings.origins, (origin) => isOrigin(origin, true))
    ) {
        refuse('origins');
    }
    if (!listedOnce(settings.topOrigins, (origin) => isOrigin(origin, false))) {
        refuse('top_origins');
    }
    if (settings.algorithms.length === 0 || !listedOnce(settings.algorithms, signsPasskeys)) {
        refuse('algorithms');
    }
    if (settings.formats.length === 0 || !listedOnce(settings.formats, () => true)) {
        refuse('formats');
    }
    if (settings.lifetime < FEWEST_LIFETIME || settings.lifetime > MOST_LIFETIME) {
        refuse('lifetime');
    }
    return settings;
}

/**
 * The settings a configuration's JSON describes, as the Rust crate reads it: an object with `id`,
 * `name` and `origins`, and, each where the default is not wanted, `top_origins`,
 * `user_verification`, `discoverable`, `algorithms`, `formats`, `counter`, `backup` and
 * `lifetime`. It throws a `WebAuthnError` of `configuration` where the JSON is not such an object,
 * and as {@link built} refuses.
 */
export function readConfiguration(json: string | Uint8Array): Settings {
    const bytes = typeof json === 'string' ? utf8(json) : json;
    const members = bytes.length > MOST_CONFIGURATION_BYTES ? undefined : jsonObject(bytes);
    if (members === undefined || Object.keys(members).some((name) => !inMembers(name))) {
        return refuse('configuration');
    }
    const read: Record<string, unknown> = {
        id: text(members['id'] ?? refuse('configuration')),
        name: text(members['name'] ?? refuse('configuration')),
    };
    for (const name of MEMBERS) {
        const value = members[name];
        if (value !== undefined) {
            Object.assign(read, setting(name, value));
        }
    }
    return built(read as unknown as Configuration);
}

/** Whether `name` is the name of a member of a configuration. */
function inMembers(name: string): boolean {
    return (MEMBERS as readonly string[]).includes(name);
}

/** The setting the member `name` of a configuration gives as `value`. */
function setting(name: (typeof MEMBERS)[number], value: unknown): Record<string, unknown> {
    switch (name) {
        case 'id':
        case 'name':
            return {};
        case 'origins':
            return { origins: texts(value) };
        case 'top_origins':
            return { topOrigins: texts(value) };
        case 'user_verification':
            return { userVerification: level(value) };
        case 'discoverable':
            return { discoverable: level(value) };
        case 'algorithms':
            return { algorithms: list(value).map((number) => whole(number)) };
        case 'formats':
            return {
                formats: texts(value).map((format) =>
                    (FORMATS as readonly string[]).includes(format) ? format : refuse('formats'),
                ),
            };
        case 'counter':
            return { counter: word(value, ['increasing', 'unchecked']) };
        case 'backup':
            return { backup: word(value, ['allowed', 'refused']) };
        default:
            // A lifetime past what 32 bits hold is past the most there is, and refused as that.
            return { lifetime: Math.min(whole(value, 0), 2 ** 32 - 1) };
    }
}

/** `value` as a text. */
function text(value: unknown): string {
    return typeof value === 'string' ? value : refuse('configuration');
}

/** `value` as a list. */
function list(value: unknown): readonly unknown[] {
    return Array.isArray(value) ? value : refuse('configuration');
}

/** `value` as a list of texts. */
function texts(value: unknown): string[] {
    return list(value).map(text);
}

/** `value` as a whole number, at least `least` where one is given. */
function whole(value: unknown, least: unknown = -Infinity): number {
    return typeof value === 'number' && Number.isInteger(value) && value >= Number(least)
        ? value
        : refuse('configuration');
}

/** `value` as one of `words`. */
function word(value: unknown, words: readonly string[]): string {
    const read = text(value);
    return words.includes(read) ? read : refuse('configuration');
}

/** `value` as a requirement. */
function level(value: unknown): string {
    return word(value, LEVELS);
}

/** Whether every item of `items` is `fit` and none is given twice. */
function listedOnce<T>(items: readonly T[], fit: (item: T) => boolean): boolean {
    return items.every((item, at) => fit(item) && !items.slice(0, at).includes(item));
}

/**
 * Whether the COSE number `number` names an algorithm a passkey signs with: a public key's, and
 * not RSA over SHA-1, which only a TPM's attestation is still signed with.
 */
function signsPasskeys(number: number): boolean {
    const algorithm = fromCose(number);
    return algorithm !== undefined && keyOf(algorithm) !== 'shared' && algorithm !== 'RsaPkcs1Sha1';
}

/** Whether `settings` take a passkey whose key is for `algorithm`. */
export function takes(settings: Settings, algorithm: Algorithm): boolean {
    return settings.algorithms.some((number) => fromCose(number) === algorithm);
}
