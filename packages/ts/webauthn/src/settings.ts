// What a relying party is configured with, read and checked when it is built, as the Rust crate's
// `RelyingParty` is.

import { jsonMembers, same, utf8 } from '@nightworksio/lunarlight-shared';
import { base64 } from '@nightworksio/lunarlight-encoding';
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
import { Models } from './models.ts';
import { JsonObject } from './object.ts';
import { isDomain, isOrigin } from './origin.ts';
import { root } from './root.ts';
import { StatusList } from './status.ts';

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
 * Google does not issue it, and it is refused as a format not read here.
 */
export type Format = 'none' | 'packed' | 'tpm' | 'android-key' | 'fido-u2f' | 'apple' | 'compound';

/**
 * Whether an attestation whose chain reaches none of the relying party's roots is refused, or
 * taken and recorded as uncertified.
 */
export type Unrooted = 'refused' | 'allowed';

/**
 * Whether a ceremony run in a frame of another origin is taken where the browser does not name the
 * page the frame is in. A browser names it in the client data's `topOrigin`, which is checked
 * against the relying party's top origins; one that does not write it, as browsers before Web
 * Authentication level 3 do not, says only that the ceremony ran in a frame, and a ceremony from it
 * may have been framed by any page. `refused`, the default, refuses it as `top_origin`; `allowed`
 * takes it, for a relying party that accepts that the page it was framed in is not known.
 */
export type UnnamedTop = 'refused' | 'allowed';

/**
 * Where an Android key may be kept for its attestation to be taken: in the phone's secure hardware
 * alone, or in software too.
 */
export type Keystore = 'hardware' | 'software';

/** The roots of each format a chain of that format is checked to. */
export type Roots = Readonly<Partial<Record<Format, readonly x509.Certificate[]>>>;

/** The three words of a requirement, in the order the options write them. */
const LEVELS: readonly UserVerification[] = ['required', 'preferred', 'discouraged'];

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
    /** Whether a ceremony in a frame whose browser names no page is taken, `refused` by default. */
    readonly unnamedTop?: UnnamedTop;
    readonly userVerification?: UserVerification;
    readonly discoverable?: Discoverable;
    /** The COSE numbers of the algorithms it takes, preferred first. */
    readonly algorithms?: readonly number[];
    readonly formats?: readonly Format[];
    /** The roots each format's chain is checked to, none by default. */
    readonly roots?: Roots;
    /** Google's status list, which an Android key's chain is checked against, none by default. */
    readonly statusList?: StatusList | undefined;
    /**
     * The models it takes, any by default: only an authenticator of one of them that is not refused,
     * each attestation checked to the roots of the model it names. They stand in place of the roots
     * of each format, so none is given beside them, and the formats taken are those that vouch by a
     * chain: `none` says nothing of a model.
     */
    readonly models?: Models | undefined;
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
    'unnamed_top',
    'user_verification',
    'discoverable',
    'algorithms',
    'formats',
    'roots',
    'status_list',
    'models',
    'unrooted',
    'keystore',
    'counter',
    'backup',
    'lifetime',
] as const;

/**
 * The settings `configuration` gives, with the defaults for each it leaves out, where they hold.
 * Each is read as what it is, since a caller in JavaScript may hand over any value: a setting not
 * of its type, a word not one of its setting's, a lifetime that is not a whole number of seconds
 * or a root that is no certificate, is refused as `configuration`, a format not read here as
 * `formats`, and roots of what is no format as `roots`, before any setting is checked. It then
 * throws a `WebAuthnError` of the first that does not hold: `rp_id`, `user` (the name), `origins`,
 * `top_origins`, `algorithms`, `formats`, `roots`, `status_list`, `models`, `lifetime`. Every list is
 * copied and frozen, so that the caller's lists are left to the caller and the settings never change.
 */
export function built(configuration: Configuration): Settings {
    const settings: Settings = Object.freeze({
        id: text(configuration.id),
        name: text(configuration.name),
        origins: frozen(texts(configuration.origins)),
        topOrigins: frozen(texts(configuration.topOrigins ?? [])),
        unnamedTop: word(configuration.unnamedTop ?? 'refused', UNNAMED_TOPS),
        userVerification: word(configuration.userVerification ?? 'required', LEVELS),
        discoverable: word(configuration.discoverable ?? 'preferred', LEVELS),
        algorithms: frozen(list(configuration.algorithms ?? ALGORITHMS).map(number)),
        formats: frozen(texts(configuration.formats ?? DEFAULT_FORMATS).map(format)),
        roots: given(configuration.roots ?? {}),
        statusList: listOf(configuration.statusList),
        models: modelsOf(configuration.models),
        unrooted: word(configuration.unrooted ?? 'refused', UNROOTED),
        keystore: word(configuration.keystore ?? 'hardware', KEYSTORES),
        counter: word(configuration.counter ?? 'increasing', COUNTERS),
        backup: word(configuration.backup ?? 'allowed', BACKUPS),
        lifetime: lifetimeOf(configuration.lifetime ?? LIFETIME),
    });
    checkParty(settings);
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
    if (!rootsHold(settings)) {
        refuse('roots');
    }
    // A status list is read for Android keys alone, so one given where none is taken is a mistake,
    // as a misplaced root is.
    if (settings.statusList !== undefined && !settings.formats.includes('android-key')) {
        refuse('status_list');
    }
    if (settings.models !== undefined && !modelsHold(settings, settings.models)) {
        refuse('models');
    }
    if (settings.lifetime < FEWEST_LIFETIME || settings.lifetime > MOST_LIFETIME) {
        refuse('lifetime');
    }
    return settings;
}

/** Refuses the first of what says who the relying party is, and where, that does not hold. */
function checkParty(settings: Settings): void {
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
}

/**
 * Whether the roots are given where they are read, and wherever they are needed.
 *
 * A root given where no chain is read, or for a format that is not taken, is a mistake the caller
 * would not see otherwise; and a format that vouches by a chain alone, with no root to check it to,
 * takes nothing unless the caller takes what reaches none.
 */
function rootsHold(settings: Settings): boolean {
    const misplaced = FORMATS.some((format) => {
        const roots = rootsOf(settings, format);
        return (
            roots.length > 0 &&
            (!readsChains(format) || !settings.formats.includes(format) || !rootsOnce(roots))
        );
    });
    const rootless = settings.formats.some(
        (format) =>
            chained(format) &&
            rootsOf(settings, format).length === 0 &&
            settings.unrooted === 'refused' &&
            settings.models === undefined,
    );
    return !misplaced && !rootless;
}

/**
 * Whether no setting says otherwise than `models` do.
 *
 * Models hold their own roots, and take only what is vouched for by them. What says otherwise
 * beside them would be passed over, or let in what they refuse, so it is a mistake too.
 */
function modelsHold(settings: Settings, models: Models): boolean {
    return (
        models.models.length > 0 &&
        FORMATS.every((format) => rootsOf(settings, format).length === 0) &&
        !settings.formats.includes('none') &&
        settings.unrooted === 'refused'
    );
}

/** The formats a relying party takes unless it says otherwise. */
const DEFAULT_FORMATS: readonly Format[] = ['none', 'packed'];

/** The words of each setting that is one of a few, in the order the Rust crate names them. */
const UNROOTED: readonly Unrooted[] = ['refused', 'allowed'];

/** The rules for a frame whose browser names no page. */
const UNNAMED_TOPS: readonly UnnamedTop[] = ['refused', 'allowed'];
const KEYSTORES: readonly Keystore[] = ['hardware', 'software'];
const COUNTERS: readonly Counter[] = ['increasing', 'unchecked'];
const BACKUPS: readonly Backup[] = ['allowed', 'refused'];

/** `items`, copied and frozen. */
function frozen<T>(items: readonly T[]): readonly T[] {
    return Object.freeze([...items]);
}

/** `value` as the COSE number of an algorithm: a whole number, as the crate's `i64` is. */
function number(value: unknown): number {
    return typeof value === 'number' && Number.isInteger(value) ? value : refuse('configuration');
}

/** `value` as a format read here. */
function format(value: string): Format {
    return FORMATS.find((one) => one === value) ?? refuse('formats');
}

/** `value` as a lifetime: a whole number of seconds, from 0, as the crate's `u32` is. */
function lifetimeOf(value: unknown): number {
    return typeof value === 'number' && Number.isInteger(value) && value >= 0
        ? value
        : refuse('configuration');
}

/**
 * The roots `value` gives, copied and frozen: an object of lists of certificates, each named by a
 * format, read in the order {@link FORMATS} names them.
 */
function given(value: unknown): Roots {
    const members = jsonMembers(value) ?? refuse('configuration');
    if (Object.keys(members).some((name) => !(FORMATS as readonly string[]).includes(name))) {
        return refuse('roots');
    }
    const read: Partial<Record<Format, readonly x509.Certificate[]>> = {};
    for (const format of FORMATS) {
        const listed = members[format];
        if (listed !== undefined) {
            read[format] = frozen(
                list(listed).map((root) =>
                    root instanceof x509.Certificate ? root : refuse('configuration'),
                ),
            );
        }
    }
    return Object.freeze(read);
}

/** `value` as a status list, where one is given. */
function listOf(value: unknown): StatusList | undefined {
    return value === undefined || value instanceof StatusList ? value : refuse('configuration');
}

/** `value` as a list of models, where one is given. */
function modelsOf(value: unknown): Models | undefined {
    return value === undefined || value instanceof Models ? value : refuse('configuration');
}

/** The roots a chain of `format` is checked to. */
export function rootsOf(settings: Settings, format: Format): readonly x509.Certificate[] {
    return settings.roots[format] ?? [];
}

/**
 * Whether a format `settings` take can vouch by a chain, so that the options ask the browser to
 * hand the authenticator's attestation over as it was made.
 */
export function wantsChains(settings: Settings): boolean {
    return (
        settings.models !== undefined ||
        settings.formats.some(
            (format) =>
                chained(format) ||
                (format === 'packed' &&
                    (rootsOf(settings, format).length > 0 || settings.unrooted === 'allowed')),
        )
    );
}

/**
 * The settings a configuration's JSON describes, as the Rust crate reads it: an object with `id`,
 * `name` and `origins`, and, each where the default is not wanted, `top_origins`, `unnamed_top`,
 * `user_verification`, `discoverable`, `algorithms`, `formats`, `roots` (an object of each
 * format's roots, a list of certificates in DER, each in base64 with its padding), `status_list`
 * (Google's status list, the object it serves), `models` (the object `Models.toJson` writes),
 * `unrooted`, `keystore`, `counter`, `backup` and `lifetime`. It throws a `WebAuthnError` of
 * `configuration` where the JSON is not such an object, and as {@link built} refuses.
 */
export function readConfiguration(json: string | Uint8Array): Settings {
    const members = JsonObject.read(
        typeof json === 'string' ? utf8(json) : json,
        MOST_CONFIGURATION_BYTES,
        'configuration',
    );
    if (members.names().some((name) => !inMembers(name))) {
        return members.refuse();
    }
    const read: Record<string, unknown> = { id: members.text('id'), name: members.text('name') };
    for (const name of MEMBERS) {
        const value = members.value(name);
        if (value !== undefined) {
            Object.assign(read, setting(name, value));
        }
    }
    return built(read as unknown as Configuration);
}

/**
 * The JSON of `settings`, as the Rust crate reads a configuration: every setting written by its name
 * in Rust, each root a certificate in DER in base64 with its padding, and the status list by the
 * serial numbers it names. It is read as the same settings. @internal
 */
export function writtenConfiguration(settings: Settings): string {
    const roots: Partial<Record<Format, readonly string[]>> = {};
    for (const format of FORMATS) {
        const listed = settings.roots[format];
        if (listed !== undefined) {
            roots[format] = listed.map((certificate) => base64(certificate.der()));
        }
    }
    return JSON.stringify({
        id: settings.id,
        name: settings.name,
        origins: settings.origins,
        top_origins: settings.topOrigins,
        unnamed_top: settings.unnamedTop,
        user_verification: settings.userVerification,
        discoverable: settings.discoverable,
        algorithms: settings.algorithms,
        formats: settings.formats,
        roots,
        status_list: settings.statusList?.written(),
        models: settings.models?.written(),
        unrooted: settings.unrooted,
        keystore: settings.keystore,
        counter: settings.counter,
        backup: settings.backup,
        lifetime: settings.lifetime,
    });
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
        case 'unnamed_top':
            return { unnamedTop: word(value, UNNAMED_TOPS) };
        case 'user_verification':
            return { userVerification: word(value, LEVELS) };
        case 'discoverable':
            return { discoverable: word(value, LEVELS) };
        case 'algorithms':
            // An `i64` past what a number holds exactly names no algorithm there is, and stays
            // one when it is rounded, to be refused as that once every member is read.
            return { algorithms: list(value).map((number) => Number(whole(number, I64))) };
        case 'formats':
            return { formats: texts(value).map(format) };
        case 'roots':
            return { roots: roots(value) };
        case 'status_list':
            return {
                statusList: StatusList.of(jsonMembers(value) ?? refuse('configuration')),
            };
        case 'models':
            return { models: Models.read(jsonMembers(value) ?? refuse('configuration')) };
        case 'unrooted':
            return { unrooted: word(value, UNROOTED) };
        case 'keystore':
            return { keystore: word(value, KEYSTORES) };
        case 'counter':
            return { counter: word(value, COUNTERS) };
        case 'backup':
            return { backup: word(value, BACKUPS) };
        default:
            // A lifetime past what 32 bits hold is past the most there is, and refused as that.
            return { lifetime: Number(whole(value, U64)) };
    }
}

/**
 * The roots a configuration's `roots` gives: an object of lists, each named by a format, its
 * certificates in DER in base64 with padding, read in the order {@link FORMATS} names them, as
 * the Rust crate reads them.
 */
function roots(value: unknown): Roots {
    const members = jsonMembers(value) ?? refuse('configuration');
    if (Object.keys(members).some((name) => !(FORMATS as readonly string[]).includes(name))) {
        return refuse('roots');
    }
    const read: Partial<Record<Format, readonly x509.Certificate[]>> = {};
    for (const format of FORMATS) {
        const listed = members[format];
        if (listed !== undefined) {
            read[format] = texts(listed).map(root);
        }
    }
    return read;
}

/** `value` as a text. */
function text(value: unknown): string {
    return typeof value === 'string' ? value : refuse('configuration');
}

/** `value` as a list. */
export function list(value: unknown): readonly unknown[] {
    return Array.isArray(value) ? value : refuse('configuration');
}

/** `value` as a certificate already read. */
export function certificate(value: unknown): x509.Certificate {
    return value instanceof x509.Certificate ? value : refuse('configuration');
}

/** `value` as a list of texts. */
export function texts(value: unknown): string[] {
    return list(value).map(text);
}

/** `value` as an integer within `range`, written as one, as serde_json reads it. */
function whole(value: unknown, range: readonly [bigint, bigint]): bigint {
    return integer(value, range) ?? refuse('configuration');
}

/** `value` as one of `words`. */
function word<T extends string>(value: unknown, words: readonly T[]): T {
    return words.find((one) => one === value) ?? refuse('configuration');
}

/** Whether every item of `items` is `fit` and none is given twice. */
export function listedOnce<T>(items: readonly T[], fit: (item: T) => boolean): boolean {
    return items.every((item, at) => fit(item) && !items.slice(0, at).includes(item));
}

/** Whether no root of `roots` is given twice, a root being the same where its DER is. */
export function rootsOnce(roots: readonly x509.Certificate[]): boolean {
    return roots.every(
        (root, at) => !roots.slice(0, at).some((other) => same(other.der(), root.der())),
    );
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
