// What a relying party is configured with, read and checked when it is built, as the Rust crate's
// `RelyingParty` is.

import { fromBase64, jsonObject, same, utf8 } from '@nightworksio/lunarlight-bytes';
import { type Algorithm, fromCose, keyOf, x509 } from '@nightworksio/lunarlight-crypto';

import {
    ALGORITHMS,
    FEWEST_LIFETIME,
    LIFETIME,
    MOST_CONFIGURATION_BYTES,
    MOST_LIFETIME,
    MOST_NAME_BYTES,
} from './bounds.ts';
import { I64, U64, integer } from './encoding.ts';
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

/**
 * An attestation format. Each but `none` and `compound` vouches for the passkey by a chain of
 * certificates to a root the relying party gives for that format, and `packed` may also be signed
 * by the passkey itself. `compound` carries two or more statements of the other formats, each of
 * which must hold, and each of a format the relying party allows. `android-safetynet` is not read:
 * it is no longer issued.
 */
export type Format = 'none' | 'packed' | 'tpm' | 'android-key' | 'fido-u2f' | 'apple' | 'compound';

/**
 * Whether an attestation whose chain reaches none of the relying party's roots is refused, or
 * taken and recorded as uncertified.
 */
export type Unrooted = 'refused' | 'allowed';

/**
 * Where an Android key may be kept for its attestation to be taken: in the phone's secure hardware
 * alone, or in software too.
 */
export type Keystore = 'hardware' | 'software';

/** The roots of each format a chain of that format is checked to. */
export type Roots = Readonly<Partial<Record<Format, readonly x509.Certificate[]>>>;

/** The three words of a requirement, in the order the options write them. */
const LEVELS: readonly string[] = ['required', 'preferred', 'discouraged'];

/** Every format read here, in the order the Rust crate names them. */
export const FORMATS: readonly Format[] = [
    'none',
    'packed',
    'tpm',
    'android-key',
    'fido-u2f',
    'apple',
    'compound',
];

/** Whether `format` vouches by a chain alone, which a root must be given for. */
export function chained(format: Format): boolean {
    return format !== 'none' && format !== 'packed' && format !== 'compound';
}

/**
 * Whether a chain of certificates is ever read in `format`, so that a root can be given for it: in
 * `compound` each statement's chain is checked to the roots of that statement's own format.
 */
function readsChains(format: Format): boolean {
    return format !== 'none' && format !== 'compound';
}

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
    /** The roots each format's chain is checked to, none by default. */
    readonly roots?: Roots;
    readonly unrooted?: Unrooted;
    readonly keystore?: Keystore;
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
    'roots',
    'unrooted',
    'keystore',
    'counter',
    'backup',
    'lifetime',
] as const;

/**
 * The settings `configuration` gives, with the defaults for each it leaves out, where they hold.
 * It throws a `WebAuthnError` of the first that does not: `rp_id`, `user` (the name),
 * `origins`, `top_origins`, `algorithms`, `formats`, `roots`, `lifetime`.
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
        formats: configuration.formats ?? DEFAULT_FORMATS,
        roots: configuration.roots ?? {},
        unrooted: configuration.unrooted ?? 'refused',
        keystore: configuration.keystore ?? 'hardware',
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
    // `compound` holds statements of the other formats, so with no other format it takes nothing.
    if (
        settings.formats.every((format) => format === 'compound') ||
        !listedOnce(settings.formats, () => true)
    ) {
        refuse('formats');
    }
    // A root given where no chain is read, or for a format that is not taken, is a mistake the
    // caller would not see otherwise; and a format that vouches by a chain alone, with no root to
    // check it to, takes nothing unless the caller takes what reaches none.
    const misplaced = FORMATS.some((format) => {
        const roots = settings.roots[format] ?? [];
        return (
            roots.length > 0 &&
            (!readsChains(format) ||
                !settings.formats.includes(format) ||
                !roots.every(
                    (root, at) =>
                        !roots.slice(0, at).some((other) => same(other.der(), root.der())),
                ))
        );
    });
    const rootless = settings.formats.some(
        (format) =>
            chained(format) &&
            rootsOf(settings, format).length === 0 &&
            settings.unrooted === 'refused',
    );
    if (misplaced || rootless) {
        refuse('roots');
    }
    if (settings.lifetime < FEWEST_LIFETIME || settings.lifetime > MOST_LIFETIME) {
        refuse('lifetime');
    }
    return settings;
}

/** The formats a relying party takes unless it says otherwise. */
const DEFAULT_FORMATS: readonly Format[] = ['none', 'packed'];

/** The roots a chain of `format` is checked to. */
export function rootsOf(settings: Settings, format: Format): readonly x509.Certificate[] {
    return settings.roots[format] ?? [];
}

/**
 * Whether a format `settings` take can vouch by a chain, so that the options ask the browser to
 * hand the authenticator's attestation over as it was made.
 */
export function wantsChains(settings: Settings): boolean {
    return settings.formats.some(
        (format) =>
            chained(format) ||
            (format === 'packed' &&
                (rootsOf(settings, format).length > 0 || settings.unrooted === 'allowed')),
    );
}

/**
 * The settings a configuration's JSON describes, as the Rust crate reads it: an object with `id`,
 * `name` and `origins`, and, each where the default is not wanted, `top_origins`,
 * `user_verification`, `discoverable`, `algorithms`, `formats`, `roots` (an object of each
 * format's roots, a list of certificates in DER, each in base64 with its padding), `unrooted`,
 * `keystore`, `counter`, `backup` and `lifetime`. It throws a `WebAuthnError` of `configuration`
 * where the JSON is not such an object, and as {@link built} refuses.
 */
export function readConfiguration(json: string | Uint8Array): Settings {
    const bytes = typeof json === 'string' ? utf8(json) : json;
    const members = bytes.length > MOST_CONFIGURATION_BYTES ? undefined : jsonObject(bytes, true);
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
            // An `i64` past what a number holds exactly names no algorithm there is, and stays
            // one when it is rounded, to be refused as that once every member is read.
            return { algorithms: list(value).map((number) => Number(whole(number, I64))) };
        case 'formats':
            return {
                formats: texts(value).map((format) =>
                    (FORMATS as readonly string[]).includes(format) ? format : refuse('formats'),
                ),
            };
        case 'roots':
            return { roots: roots(value) };
        case 'unrooted':
            return { unrooted: word(value, ['refused', 'allowed']) };
        case 'keystore':
            return { keystore: word(value, ['hardware', 'software']) };
        case 'counter':
            return { counter: word(value, ['increasing', 'unchecked']) };
        case 'backup':
            return { backup: word(value, ['allowed', 'refused']) };
        default:
            // A lifetime past what 32 bits hold is past the most there is, and refused as that.
            return { lifetime: Math.min(Number(whole(value, U64)), 2 ** 32 - 1) };
    }
}

/**
 * The roots a configuration's `roots` gives: an object of lists, each named by a format, its
 * certificates in DER in base64 with padding, read in the order {@link FORMATS} names them, as
 * the Rust crate reads them.
 */
function roots(value: unknown): Roots {
    if (typeof value !== 'object' || value === null || Array.isArray(value)) {
        return refuse('configuration');
    }
    const members = value as Readonly<Record<string, unknown>>;
    if (Object.keys(members).some((name) => !(FORMATS as readonly string[]).includes(name))) {
        return refuse('roots');
    }
    const read: Partial<Record<Format, readonly x509.Certificate[]>> = {};
    for (const format of FORMATS) {
        const listed = members[format];
        if (listed !== undefined) {
            read[format] = texts(listed).map((written) => {
                try {
                    return x509.Certificate.read(fromBase64(written) ?? refuse('roots'));
                } catch {
                    return refuse('roots');
                }
            });
        }
    }
    return read;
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

/** `value` as an integer within `range`, written as one, as serde_json reads it. */
function whole(value: unknown, range: readonly [bigint, bigint]): bigint {
    return integer(value, range) ?? refuse('configuration');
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
