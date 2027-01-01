// Android's key attestation outside Web Authentication, as the Rust crate's `AndroidAttest` checks
// it: a key an app made in an Android phone's keystore, which a chain of certificates rooted in
// Google's vouches is kept where it says and was made for the app it names.
//
// The chain is the one `KeyStore.getCertificateChain()` answers, the key's own certificate first,
// which carries the key's description, read as `android-key` reads it, its schema as Android gives
// it in "Key and ID attestation"
// (https://source.android.com/docs/security/features/keystore/attestation). It is checked as
// "Verify hardware-backed key pairs with key attestation"
// (https://developer.android.com/privacy-and-security/security-key-attestation) asks: the
// description, the only one in the chain, names the challenge, lets no other app use the key and
// says the keystore made it; the key is kept at the security level taken or above, and the secure
// hardware itself says it made the key; the secure hardware's root of trust says the phone's
// bootloader is locked and its verified boot state is `Verified`; the app it names is one taken, by
// its package and the certificates it is signed with; no certificate of the chain is on Google's
// status list, where the caller hands it over; and the chain reaches one of the roots, Google's by
// default, the dates of the key's own certificate set aside.
//
// The app is the operating system's word: Android's keystore service, not the secure hardware,
// writes it into the list the operating system enforces, so on a phone whose bootloader is unlocked,
// or whose operating system is not the one its maker signed, it can name any app. The root of trust
// is the hardware's own word on that, which is why it is asked before the app is believed. A check
// that takes keys kept in software takes the operating system's word on everything, and does not
// ask it; one told to trust an unlocked or unverified phone does not either, and then an app's key
// proves less than the app it names. What a description says of the phone's patch levels is not
// read.

import { same, utf8 } from '@nightworksio/lunarlight-shared';
import {
    type PublicKey,
    type Verify,
    der,
    fromBase64url,
    x509,
} from '@nightworksio/lunarlight-crypto';
import { verify as verified } from '@nightworksio/lunarlight-crypto-rustcrypto';

import {
    type Description,
    applications,
    bootedVerified,
    described,
    generatedInHardware,
    madeByKeystore,
} from './android.ts';
import { type Trust, type X5c, certificates, rooted } from './attestation.ts';
import { MOST_CONFIGURATION_BYTES } from './bounds.ts';
import { WebAuthnError, refuse } from './error.ts';
import { JsonObject } from './object.ts';
import { root } from './root.ts';
import { certificate, list, listedOnce, rootsOnce, texts } from './settings.ts';
import { StatusList } from './status.ts';

/**
 * Google's roots of Android's key attestation, as Google publishes them at
 * https://android.googleapis.com/attestation/root: its RSA root, which holds until 15 March 2042,
 * and its ECDSA root on P-384, Key Attestation CA1, which holds until 15 July 2035. Each is DER in
 * base64 with padding, as a configuration writes a root. A chain may end in an earlier certificate
 * of the RSA root, of the same name and key, which reaches this one.
 */
export const ANDROID_ATTESTATION_ROOTS: readonly string[] = [
    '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',
];

/**
 * Where a key is kept and its attestation made, from the least to the most guarded, as a key's
 * description numbers them: in software, in the phone's trusted execution environment, or in a
 * secure chip of its own, StrongBox.
 */
export type SecurityLevel = 'software' | 'trusted_environment' | 'strong_box';

/** Every security level, from the least to the most guarded. */
export const SECURITY_LEVELS: readonly SecurityLevel[] = [
    'software',
    'trusted_environment',
    'strong_box',
];

/** An app a check takes: its package name, and the SHA-256 of each certificate it may be signed with. */
export interface AndroidApp {
    readonly package: string;
    readonly signatures: readonly Uint8Array[];
}

/** What an Android key attestation check is configured with. */
export interface AndroidAttestConfiguration {
    /** The apps taken. */
    readonly apps: readonly AndroidApp[];
    /** The least security level taken, the trusted environment by default. */
    readonly securityLevel?: SecurityLevel;
    /**
     * Whether a key from a phone whose bootloader is unlocked or that did not boot verified is
     * taken, which it is not by default. Such a phone's operating system can name any app in a key's
     * description, so a key from it does not show that the app is the one it names: set it only
     * where a key of a genuine phone, whatever app holds it, is enough.
     */
    readonly trustUnlockedOrUnverifiedDevices?: boolean;
    /** The roots a chain is checked to, Google's by default. */
    readonly roots?: readonly x509.Certificate[];
    /** Google's status list, none by default. */
    readonly statusList?: StatusList | undefined;
}

/** A key attested: the key, for the caller to keep, and what the attestation said of it. */
export interface AndroidAttested {
    /** The key, which checks what the app signs with it afterwards. */
    readonly key: PublicKey;
    /** The package name of the app it was made for, one the check takes. */
    readonly package: string;
    /** The version code of that app when the key was made. */
    readonly version: bigint;
    /** The lower of where the key is kept and where its attestation was made. */
    readonly securityLevel: SecurityLevel;
}

/** The members of a configuration's JSON, in the order they are read in. */
const MEMBERS: ReadonlySet<string> = new Set([
    'apps',
    'security_level',
    'trust_unlocked_or_unverified_devices',
    'roots',
    'status_list',
]);

/** The member of a configuration's JSON that trusts a phone unlocked or not booted verified. */
const TRUSTING = 'trust_unlocked_or_unverified_devices';

/** The members of an app in a configuration's JSON. */
const APP_MEMBERS: ReadonlySet<string> = new Set(['package', 'signatures']);

/** An app as the check holds it, each signature as bytes of its own. */
interface App {
    readonly package: string;
    readonly signatures: readonly Uint8Array<ArrayBuffer>[];
}

/**
 * How Android's key attestations are checked: the apps taken, the least security level taken,
 * whether a phone that is unlocked or did not boot verified is trusted, which it is not by default,
 * the roots a chain must reach, Google's by default, and Google's status list, where the caller
 * hands it over. It is built once, by {@link AndroidAttest.of} or {@link AndroidAttest.fromJson}, and a
 * configuration that could not hold is refused then.
 *
 * Its signatures are checked by `@nightworksio/lunarlight-crypto-rustcrypto`'s `verify` unless the
 * caller hands over another.
 */
export class AndroidAttest {
    readonly #apps: readonly App[];
    readonly #securityLevel: SecurityLevel;
    readonly #trusting: boolean;
    readonly #roots: readonly x509.Certificate[];
    readonly #statusList: StatusList | undefined;

    private constructor(
        apps: readonly App[],
        securityLevel: SecurityLevel,
        trusting: boolean,
        roots: readonly x509.Certificate[],
        statusList: StatusList | undefined,
    ) {
        this.#apps = apps;
        this.#securityLevel = securityLevel;
        this.#trusting = trusting;
        this.#roots = roots;
        this.#statusList = statusList;
    }

    /**
     * The check `configuration` describes, with the trusted environment or above, a phone locked and
     * booted verified alone, Google's roots and no status list where it names none. Each value is read as what it is, since a caller in
     * JavaScript may hand over any: one not of its type, or a security level not one there is, is
     * refused as `configuration`. It then throws a `WebAuthnError` of the first that does not hold:
     * `android_apps`, no app, or one whose package name is not one, with no signature, a signature
     * not of 32 bytes or one twice, or two of one package; and `roots`, roots given and none, or one
     * given twice. Every list is copied and frozen.
     */
    static of(configuration: AndroidAttestConfiguration): AndroidAttest {
        const apps = Object.freeze(list(configuration.apps).map(app));
        const securityLevel = securityLevelOf(configuration.securityLevel ?? 'trusted_environment');
        const trusting: unknown = configuration.trustUnlockedOrUnverifiedDevices ?? false;
        if (typeof trusting !== 'boolean') {
            return refuse('configuration');
        }
        const roots = Object.freeze(
            configuration.roots === undefined
                ? ANDROID_ATTESTATION_ROOTS.map(root)
                : list(configuration.roots).map(certificate),
        );
        const statusList = configuration.statusList;
        if (statusList !== undefined && !(statusList instanceof StatusList)) {
            return refuse('configuration');
        }
        const packages = apps.map((one) => one.package);
        if (apps.length === 0 || !apps.every(holds) || !listedOnce(packages, () => true)) {
            refuse('android_apps');
        }
        if (roots.length === 0 || !rootsOnce(roots)) {
            refuse('roots');
        }
        return new AndroidAttest(apps, securityLevel, trusting, roots, statusList);
    }

    /**
     * The check a configuration's JSON describes, as the Rust crate reads it: an object with `apps`,
     * a list of objects of a `package` and its `signatures`, each the SHA-256 of a certificate in
     * base64url, and, each where the default is not wanted, `security_level`, its name,
     * `trust_unlocked_or_unverified_devices`, `true` or `false`, `roots`, a list of certificates in
     * DER, each in base64 with its padding, and `status_list`, Google's status list as it serves it. It throws a `WebAuthnError` of `configuration` where the JSON is
     * longer than {@link MOST_CONFIGURATION_BYTES} or is not such an object, a member is not of its
     * type or the security level is not one there is; of `android_apps` where a signature is not 32
     * bytes in base64url; of `roots` where a root is not a certificate in base64; of `status_list`
     * where the status list is not one; and as {@link AndroidAttest.of} refuses.
     */
    static fromJson(json: string | Uint8Array): AndroidAttest {
        const members = JsonObject.read(
            typeof json === 'string' ? utf8(json) : json,
            MOST_CONFIGURATION_BYTES,
            'configuration',
        );
        if (members.names().some((name) => !MEMBERS.has(name))) {
            return members.refuse();
        }
        const apps = members
            .list('apps')
            .map((value) => appOf(JsonObject.of(value, 'configuration')));
        const level = members.value('security_level');
        const trusting = members.value(TRUSTING) === undefined ? undefined : members.flag(TRUSTING);
        const written = members.value('roots');
        const listed = members.value('status_list');
        return AndroidAttest.of({
            apps,
            ...(level === undefined ? {} : { securityLevel: securityLevelOf(level) }),
            ...(trusting === undefined ? {} : { trustUnlockedOrUnverifiedDevices: trusting }),
            ...(written === undefined ? {} : { roots: texts(written).map(root) }),
            ...(listed === undefined ? {} : { statusList: StatusList.of(listed) }),
        });
    }

    /** The apps it takes. */
    apps(): readonly AndroidApp[] {
        return this.#apps;
    }

    /** The least security level it takes. */
    securityLevel(): SecurityLevel {
        return this.#securityLevel;
    }

    /** Whether it trusts a phone whose bootloader is unlocked or that did not boot verified. */
    trustsUnlockedOrUnverifiedDevices(): boolean {
        return this.#trusting;
    }

    /** The roots a chain is checked to. */
    roots(): readonly x509.Certificate[] {
        return this.#roots;
    }

    /** Google's status list, where it was given one. */
    statusList(): StatusList | undefined {
        return this.#statusList;
    }

    /**
     * Checks `chain`, the certificates' DER the keystore answered for a key made with `challenge`,
     * the key's own first, at `now`, and answers the key and what was said of it. It is refused by
     * the first check it fails, in this order: the chain holds 1 to `MOST_CHAIN` certificates
     * (`chain`), each read (`certificate`); the first alone carries a description, which names the
     * app once at the most, names `challenge`, lets no other app use the key and says the keystore made
     * it (`key_description`); the key is kept at the security level taken or above
     * (`security_level`); above software, unless the check trusts an unlocked or unverified phone,
     * the secure hardware says the phone's bootloader is locked and it booted verified
     * (`root_of_trust`); the app is one taken (`android_app`); no certificate is on the status list
     * (`revoked`); and the chain reaches a root (`chain`, `no_root`). It rejects with a
     * `WebAuthnError` of that check.
     */
    async attest(
        chain: readonly Uint8Array[],
        challenge: Uint8Array,
        now: Date,
        verify: Verify = verified,
    ): Promise<AndroidAttested> {
        const [first, ...rest] = chain;
        if (first === undefined) {
            throw new WebAuthnError('chain', new x509.ChainError('empty'));
        }
        if (chain.length > x509.MOST_CHAIN) {
            throw new WebAuthnError('chain', new x509.ChainError('too_long'));
        }
        const x5c: X5c = {
            own: Uint8Array.from(first),
            above: rest.map((certificate) => Uint8Array.from(certificate)),
        };
        const [own, certified] = certificates(x5c);
        const description = described(certified) ?? refuse('key_description');
        const application = namedBy(description);
        if (
            !same(description.challenge, challenge) ||
            description.software.allApplications ||
            description.hardware.allApplications ||
            !madeByKeystore(description)
        ) {
            return refuse('key_description');
        }
        const level = numbered(Math.min(description.attested, description.kept));
        const guarded = this.#securityLevel === 'software' || generatedInHardware(description);
        if (rank(level) < rank(this.#securityLevel) || !guarded) {
            return refuse('security_level');
        }
        const vouched =
            this.#securityLevel === 'software' || this.#trusting || bootedVerified(description);
        if (!vouched) {
            return refuse('root_of_trust');
        }
        const [taken] =
            application === undefined
                ? []
                : this.#apps.flatMap((app) => {
                      const version = versionOf(application, app);
                      return version === undefined ? [] : [[app, version] as const];
                  });
        if (taken === undefined) {
            return refuse('android_app');
        }
        const [app, version] = taken;
        // Every certificate of the chain is held to the list, the key's own among them: Google
        // revokes a batch's key as readily as an authority's.
        const listed = this.#statusList;
        if (listed !== undefined && certified.some((certificate) => listed.revokes(certificate))) {
            return refuse('revoked');
        }
        const trust: Trust = {
            roots: this.#roots,
            unrooted: 'refused',
            keystore: 'hardware',
            statusList: undefined,
            models: undefined,
            now,
        };
        await rooted(verify, trust, certified, false);
        return {
            key: own.key(),
            package: app.package,
            version,
            securityLevel: level,
        };
    }
}

/** The level a description numbers `level`, which it reads as 0 to 2. @internal */
export function numbered(level: number): SecurityLevel {
    if (level === 0) {
        return 'software';
    }
    return level === 1 ? 'trusted_environment' : 'strong_box';
}

/** Where `level` stands among the security levels, from the least guarded. */
function rank(level: SecurityLevel): number {
    return SECURITY_LEVELS.indexOf(level);
}

/** `value` as the name of a security level. */
function securityLevelOf(value: unknown): SecurityLevel {
    return SECURITY_LEVELS.find((one) => one === value) ?? refuse('configuration');
}

/** `value` as an app, its signatures copied: a package name and a list of bytes. */
function app(value: unknown): App {
    const { package: named, signatures } = (value ?? {}) as Partial<AndroidApp>;
    if (typeof named !== 'string') {
        return refuse('configuration');
    }
    const copied = list(signatures).map((signature) =>
        signature instanceof Uint8Array ? Uint8Array.from(signature) : refuse('configuration'),
    );
    return Object.freeze({ package: named, signatures: Object.freeze(copied) });
}

/** The app a configuration's object `members` describes: a `package` and its `signatures`. */
function appOf(members: JsonObject): AndroidApp {
    if (members.names().some((name) => !APP_MEMBERS.has(name))) {
        return members.refuse();
    }
    const named = members.text('package');
    const signatures = texts(members.list('signatures')).map(
        (signature) => fromBase64url(signature) ?? refuse('android_apps'),
    );
    if (signatures.some((signature) => signature.length !== 32)) {
        return refuse('android_apps');
    }
    return { package: named, signatures };
}

/**
 * Whether `app` is written as an app is: a package name of two parts or more between dots, each a
 * letter then letters, digits and `_`, and one signature or more, each of 32 bytes, each once.
 */
function holds(app: App): boolean {
    const { signatures } = app;
    const parts = app.package.split('.');
    return (
        parts.length >= 2 &&
        parts.every((part) => /^[A-Za-z]\w*$/u.test(part)) &&
        signatures.length > 0 &&
        signatures.every((signature) => signature.length === 32) &&
        signatures.every(
            (signature, at) => !signatures.slice(0, at).some((other) => same(other, signature)),
        )
    );
}

/**
 * The app a key's description names, its `AttestationApplicationId`: the packages that share the
 * app's user, each with its version code, and the SHA-256 of each certificate they are signed with.
 * @internal
 */
export interface Application {
    readonly packages: readonly (readonly [Uint8Array<ArrayBuffer>, bigint])[];
    readonly digests: readonly Uint8Array<ArrayBuffer>[];
}

/**
 * The app `description` names, where it names one: refused as `key_description` where it names one
 * twice, or not as an app is written. @internal
 */
export function namedBy(description: Description): Application | undefined {
    const [field, ...more] = applications(description);
    if (more.length > 0) {
        return refuse('key_description');
    }
    return field === undefined ? undefined : (readApplication(field) ?? refuse('key_description'));
}

/**
 * The app `field`, a field's content, names: an `OCTET STRING` holding a `SEQUENCE` of a `SET` of
 * packages, each a `SEQUENCE` of its name, an `OCTET STRING`, and its version, an `INTEGER`, and a
 * `SET` of digests, each an `OCTET STRING`, and nothing else. @internal
 */
export function readApplication(field: Uint8Array<ArrayBuffer>): Application | undefined {
    const fields = new der.Reader(der.whole(der.whole(field, der.OCTET_STRING), der.SEQUENCE));
    const infos = fields.element(der.SET);
    // Where the packages are not a set, the reader is left before them, and the digests are none.
    const signed = fields.element(der.SET);
    if (signed === undefined || !fields.empty()) {
        return undefined;
    }
    const packages: (readonly [Uint8Array<ArrayBuffer>, bigint])[] = [];
    const reader = new der.Reader(infos);
    while (!reader.empty()) {
        const info = new der.Reader(reader.element(der.SEQUENCE));
        const name = info.element(der.OCTET_STRING);
        const version = versionCode(info.element(der.INTEGER));
        if (name === undefined || version === undefined || !info.empty()) {
            return undefined;
        }
        packages.push([name, version]);
    }
    const digests: Uint8Array<ArrayBuffer>[] = [];
    const set = new der.Reader(signed);
    while (!set.empty()) {
        const digest = set.element(der.OCTET_STRING);
        if (digest === undefined) {
            return undefined;
        }
        digests.push(digest);
    }
    return { packages, digests };
}

/** The version code of `app`'s package, where `application` names it and names one signature or more, each among `app`'s. */
function versionOf(application: Application, app: AndroidApp): bigint | undefined {
    const name = utf8(app.package);
    const found = application.packages.find(([named]) => same(named, name));
    const signed =
        application.digests.length > 0 &&
        application.digests.every((digest) =>
            app.signatures.some((signature) => same(signature, digest)),
        );
    return found !== undefined && signed ? found[1] : undefined;
}

/** The version code an `INTEGER`'s content writes, of 1 to 8 bytes, in two's complement. @internal */
export function versionCode(content: Uint8Array | undefined): bigint | undefined {
    const [first] = content ?? [];
    if (content === undefined || first === undefined || content.length > 8) {
        return undefined;
    }
    const value = content.reduce((sum, byte) => (sum << 8n) | BigInt(byte), 0n);
    return (first & 0x80) === 0 ? value : value - (1n << BigInt(content.length * 8));
}
