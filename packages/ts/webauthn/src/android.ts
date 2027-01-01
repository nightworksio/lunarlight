// `android-key` (Web Authentication, section 8.4): an Android phone's keystore certifies the
// passkey's key, and the certificate carries the key's description, which says where the key is
// kept, that the keystore made it rather than took it in from outside, what it may do, and the
// challenge it was certified for.
//
// The description says where the key lives and where the attestation was made, each as software,
// the phone's trusted environment or a secure chip of its own; and it lists what the keystore
// enforces itself apart from what the operating system enforces in software. A key the secure
// hardware keeps is taken unless the relying party also takes one kept in software, and its origin
// and purpose are then read from what the hardware enforces alone.
//
// Where the relying party is given Google's status list, a chain one of whose certificates the list
// names is refused, after the signature and before the chain is checked to the roots, so that a
// revoked key is refused as that whether its chain reaches a root or not.
//
// The description is read here for Android's key attestation outside Web Authentication too, which
// also reads the app it names and the phone's root of trust: whether its bootloader is locked and
// what verified boot found.

import { same } from '@nightworksio/lunarlight-shared';
import { type Verify, der, x509 } from '@nightworksio/lunarlight-crypto';

import {
    type Signed,
    type Statement,
    type Trust,
    certificates,
    message,
    rooted,
    signedBy,
    signingAlgorithm,
} from './attestation.ts';
import { refuse } from './error.ts';
import type { Attestation } from './record.ts';

/** The extension the key's description is written in. */
const KEY_DESCRIPTION = '1.3.6.1.4.1.11129.2.1.17';

/** The extension a key provisioned remotely carries, `ProvisioningInfo`, and one of a factory never does. */
const PROVISIONING_INFO = '1.3.6.1.4.1.11129.2.1.30';

/** The type of a serial number in a subject. */
const SERIAL_NUMBER = '2.5.4.5';

/** The serial number that is the whole subject of the root a factory's certificates hold under. */
const FACTORY_ROOT = 'f92009e853b6b045';

/** The authorizations read here, by their numbers. */
const PURPOSE = 1;
const ALL_APPLICATIONS = 600;
const ORIGIN = 702;
const ROOT_OF_TRUST = 704;
const APPLICATION = 709;

/** The authorizations a list may write once at the most. */
const ONCE: readonly number[] = [PURPOSE, ALL_APPLICATIONS, ORIGIN, ROOT_OF_TRUST];

/** The security level of software, below the trusted environment (1) and a secure chip (2). */
const SOFTWARE = 0;

/**
 * The verified boot state of a phone whose boot verified boot checked to the key built into it
 * (`Verified`), before `SelfSigned` (1), a key the owner set, `Unverified` (2) and `Failed` (3).
 */
const VERIFIED = 0;

/**
 * What a phone's root of trust says of its boot, as far as it is read here: whether its bootloader
 * is locked, and its verified boot state. @internal
 */
export interface RootOfTrust {
    readonly locked: boolean;
    readonly state: number;
}

/**
 * What a list of authorizations says, as far as it is read here: the key's purposes, its origin,
 * whether any app may use it, the phone's root of trust, and the app it was made for, each time it
 * is written, which a reader of that app holds to once. @internal
 */
export interface Authorizations {
    readonly purpose: readonly Uint8Array<ArrayBuffer>[] | undefined;
    readonly origin: Uint8Array<ArrayBuffer> | undefined;
    readonly allApplications: boolean;
    readonly rootOfTrust: RootOfTrust | undefined;
    readonly applications: readonly Uint8Array<ArrayBuffer>[];
}

/** What a key's description says, as far as it is read here. @internal */
export interface Description {
    /** Where the attestation was made. */
    readonly attested: number;
    /** Where the key is kept. */
    readonly kept: number;
    /** The challenge the key was certified for. */
    readonly challenge: Uint8Array<ArrayBuffer>;
    /** What the operating system enforces. */
    readonly software: Authorizations;
    /** What the keystore's secure hardware enforces. */
    readonly hardware: Authorizations;
}

/**
 * Checks an `android-key` statement over `signed`, and its chain to `trust`. The dates of the key's
 * own certificate are the phone's, which no authority vouched for, so they are set aside.
 */
export async function checkedAndroid(
    verify: Verify,
    statement: Statement,
    signed: Signed,
    trust: Trust,
): Promise<Attestation> {
    const { alg, sig, x5c } = statement;
    if (alg === undefined || sig === undefined || x5c === undefined) {
        return refuse('attestation_statement');
    }
    const [own, chain] = certificates(x5c);
    const algorithm = signingAlgorithm(alg, own.key());
    if (!own.key().equals(signed.key.key())) {
        return refuse('attested_key');
    }
    const description = described(chain);
    if (
        description === undefined ||
        !same(description.challenge, signed.clientHash) ||
        description.software.allApplications ||
        description.hardware.allApplications ||
        !madeToSign(description)
    ) {
        return refuse('key_description');
    }
    if (trust.keystore === 'hardware' && !inHardware(description)) {
        return refuse('software');
    }
    await signedBy(verify, algorithm, own.key(), message(signed), sig);
    // Every certificate of the chain is held to the list, the key's own among them: Google revokes
    // a batch's key as readily as an authority's.
    const list = trust.statusList;
    if (list !== undefined && chain.some((certificate) => list.revokes(certificate))) {
        return refuse('revoked');
    }
    return rooted(verify, trust, chain, false);
}

/**
 * The description the key's own certificate carries, the first of `chain`, where no certificate
 * above it carries one. A phone may keep a key that certifies other keys (`ATTEST_KEY`), and one
 * taken in from outside is known outside too: whoever holds it writes what they like below it.
 * Android therefore trusts the description nearest to the root alone, and a chain whose own
 * certificate does not carry that one says nothing of its own key. @internal
 */
export function described(chain: readonly x509.Certificate[]): Description | undefined {
    const [own, ...above] = chain;
    const extension = own?.extension(KEY_DESCRIPTION);
    const nearest = above.every(
        (certificate) => certificate.extension(KEY_DESCRIPTION) === undefined,
    );
    return extension !== undefined && nearest ? readDescription(extension.value()) : undefined;
}

/**
 * What `chain`, which is out of date, vouches for under Google's rule for the keys put into phones
 * in the factory ("Expired factory keys",
 * https://developer.android.com/privacy-and-security/security-key-attestation): nothing, unless it
 * reaches a root of `trust` whose subject is the serial number {@link FACTORY_ROOT}. The root's own
 * certificate may end the chain, as an earlier issue of it that is past its end: it is the root, by
 * its name and its key, so it is left off. What is below it then either holds (`certified`), or is
 * the factory's and past its end (`certified_expired`), which is asked only where `trust` has a
 * status list, which named none of it. @internal
 */
export async function pastItsEnd(
    verify: Verify,
    trust: Trust,
    chain: readonly x509.Certificate[],
): Promise<'certified' | 'certified_expired' | undefined> {
    const roots = trust.roots.filter(isFactoryRoot);
    const last = chain.at(-1);
    const itself = roots.some(
        (root) => last?.subject().is(root.subject()) === true && last.key().equals(root.key()),
    );
    const below = itself ? chain.slice(0, -1) : chain;
    const check = new x509.Check(roots, trust.now).ignoringTheKeysDates();
    if (await vouches(check, verify, below)) {
        return 'certified';
    }
    const asked = trust.statusList !== undefined && fromAFactory(below);
    return asked && (await vouches(check.ignoringExpiry(), verify, below))
        ? 'certified_expired'
        : undefined;
}

/** Whether `chain` vouches for its key, as `check` checks it. */
async function vouches(
    check: x509.Check,
    verify: Verify,
    chain: readonly x509.Certificate[],
): Promise<boolean> {
    try {
        await check.verify(verify, chain);
        return true;
    } catch {
        // What it breaks is said by the check that held it to its dates.
        return false;
    }
}

/** Whether the subject of `root` is the serial number {@link FACTORY_ROOT} and nothing else. */
function isFactoryRoot(root: x509.Certificate): boolean {
    const subject = root.subject();
    return subject.attributes().length === 1 && subject.text(SERIAL_NUMBER) === FACTORY_ROOT;
}

/**
 * Whether `chain`, which ends under the root, is of a key put into the phone in the factory: the
 * certificate under the root names a serial number in its subject, as Google's library asks, and
 * none is of a key provisioned remotely, whose certificates are short-lived on purpose.
 */
function fromAFactory(chain: readonly x509.Certificate[]): boolean {
    return (
        chain.at(-1)?.subject().text(SERIAL_NUMBER) !== undefined &&
        chain.every((certificate) => certificate.extension(PROVISIONING_INFO) === undefined)
    );
}

/**
 * The description an extension's `value` holds: a `KeyDescription` of its two versions and
 * security levels, the challenge, the key's unique id, and its two lists of authorizations, in
 * that order. Fields a later version adds after them are passed over. @internal
 */
export function readDescription(value: Uint8Array<ArrayBuffer>): Description | undefined {
    const fields = new der.Reader(der.whole(value, der.SEQUENCE));
    if (fields.element(der.INTEGER) === undefined) {
        return undefined;
    }
    const attested = level(fields.element(der.ENUMERATED));
    if (fields.element(der.INTEGER) === undefined) {
        return undefined;
    }
    const kept = level(fields.element(der.ENUMERATED));
    const challenge = fields.element(der.OCTET_STRING);
    const unique = fields.element(der.OCTET_STRING);
    const software = readAuthorizations(fields.element(der.SEQUENCE));
    const hardware = readAuthorizations(fields.element(der.SEQUENCE));
    if (
        attested === undefined ||
        kept === undefined ||
        challenge === undefined ||
        unique === undefined ||
        software === undefined ||
        hardware === undefined
    ) {
        return undefined;
    }
    return { attested, kept, challenge, software, hardware };
}

/**
 * Whether the key was made by the keystore to sign, as both lists together say: each that names
 * the key's origin or purpose names those of a generated key that signs, and one of them names
 * each. @internal
 */
export function madeToSign(description: Description): boolean {
    const lists = [description.software, description.hardware];
    const purposes = lists.flatMap((list) => (list.purpose === undefined ? [] : [list.purpose]));
    return madeByKeystore(description) && purposes.length > 0 && purposes.every(signs);
}

/**
 * Whether the keystore made the key rather than took it in from outside, as both lists together
 * say: each that names the key's origin names a generated key's, and one of them names it.
 * @internal
 */
export function madeByKeystore(description: Description): boolean {
    const lists = [description.software, description.hardware];
    const origins = lists.flatMap((list) => (list.origin === undefined ? [] : [list.origin]));
    return origins.length > 0 && origins.every(generated);
}

/** Whether the secure hardware itself says the keystore made the key. @internal */
export function generatedInHardware(description: Description): boolean {
    const { origin } = description.hardware;
    return origin !== undefined && generated(origin);
}

/**
 * Whether the secure hardware itself says the phone booted as its maker built it: its bootloader
 * locked, and verified boot checked every stage to the key built into the phone. On a phone that
 * does not, the operating system is not the one the hardware vouches for, and what it writes in its
 * own list, the app among it, can say anything. What the operating system says of its own boot is
 * not asked, for that reason. @internal
 */
export function bootedVerified(description: Description): boolean {
    const root = description.hardware.rootOfTrust;
    return root !== undefined && root.locked && root.state === VERIFIED;
}

/**
 * The content of each field naming the app the key was made for, the operating system's and the
 * hardware's, in that order: an `OCTET STRING` holding the app's `AttestationApplicationId`.
 * @internal
 */
export function applications(description: Description): Uint8Array<ArrayBuffer>[] {
    return [...description.software.applications, ...description.hardware.applications];
}

/** Whether the key is kept and was attested in the phone's secure hardware, which made it to sign. @internal */
export function inHardware(description: Description): boolean {
    const { purpose } = description.hardware;
    return (
        description.attested !== SOFTWARE &&
        description.kept !== SOFTWARE &&
        generatedInHardware(description) &&
        purpose !== undefined &&
        signs(purpose)
    );
}

/** Whether an origin is that of a key the keystore made itself (`KM_ORIGIN_GENERATED`). */
function generated(origin: Uint8Array<ArrayBuffer>): boolean {
    return origin.length === 1 && origin[0] === 0;
}

/** Whether a key's purposes are to sign (`KM_PURPOSE_SIGN`), and only that. @internal */
export function signs(purposes: readonly Uint8Array<ArrayBuffer>[]): boolean {
    const [only] = purposes;
    return purposes.length === 1 && only?.length === 1 && only[0] === 2;
}

/** A security level, as its one byte: software, the trusted environment or a secure chip. @internal */
export function level(content: Uint8Array<ArrayBuffer> | undefined): number | undefined {
    const [only] = content ?? [];
    return content?.length === 1 && only !== undefined && only <= 2 ? only : undefined;
}

/**
 * The authorizations an `AuthorizationList`'s content holds, each a field tagged by its number and
 * written inside that tag. A field read here that is written twice, or not as it is read, refuses
 * the list. @internal
 */
export function readAuthorizations(
    content: Uint8Array<ArrayBuffer> | undefined,
): Authorizations | undefined {
    const read = content === undefined ? undefined : fieldsOf(content);
    if (read === undefined) {
        return undefined;
    }
    const [fields, applications] = read;
    const [purposed, all, originated, rooted] = ONCE.map((number) => fields.get(number));
    const purpose = purposed === undefined ? undefined : integers(purposed);
    const origin = der.whole(originated, der.INTEGER);
    const rootOfTrust = rooted === undefined ? undefined : readRootOfTrust(rooted);
    if (
        (purposed !== undefined && purpose === undefined) ||
        (originated !== undefined && origin === undefined) ||
        (rooted !== undefined && rootOfTrust === undefined) ||
        (all !== undefined && der.whole(all, der.NULL) === undefined)
    ) {
        return undefined;
    }
    return { purpose, origin, allApplications: all !== undefined, rootOfTrust, applications };
}

/**
 * The root of trust a field's content holds: a `SEQUENCE` of the key verified boot checks with, an
 * `OCTET STRING`; whether the bootloader is locked, a `BOOLEAN`; and the verified boot state, an
 * `ENUMERATED` of one byte. The hash of the boot a later version adds after them is passed over. A
 * keystore may write true as any byte but zero, as BER does, and it is read so, since refusing it
 * would refuse a phone over how its keystore spells a flag the hardware signs. @internal
 */
export function readRootOfTrust(content: Uint8Array<ArrayBuffer>): RootOfTrust | undefined {
    const fields = new der.Reader(der.whole(content, der.SEQUENCE));
    const key = fields.element(der.OCTET_STRING);
    const flag = sole(fields.element(der.BOOLEAN));
    const state = sole(fields.element(der.ENUMERATED));
    if (key === undefined || flag === undefined || state === undefined) {
        return undefined;
    }
    return { locked: flag !== 0, state };
}

/** The one byte `content` is, where it is one byte. */
function sole(content: Uint8Array | undefined): number | undefined {
    return content?.length === 1 ? content[0] : undefined;
}

/**
 * The contents of the fields read here of an `AuthorizationList`'s `content`, by their tags'
 * numbers, and of each field naming the app, however often it is written: nothing where a field is
 * not tagged in the context's class and constructed, or one read here is written twice.
 */
function fieldsOf(
    content: Uint8Array<ArrayBuffer>,
): [Map<number, Uint8Array<ArrayBuffer>>, Uint8Array<ArrayBuffer>[]] | undefined {
    const list = new der.Reader(content);
    const read = new Map<number, Uint8Array<ArrayBuffer>>();
    const applications: Uint8Array<ArrayBuffer>[] = [];
    while (!list.empty()) {
        const field = list.any();
        if (
            field === undefined ||
            der.tagClass(field.tag) !== 'context' ||
            !der.tagConstructed(field.tag)
        ) {
            return undefined;
        }
        const number = der.tagNumber(field.tag);
        if (ONCE.includes(number)) {
            if (read.has(number)) {
                return undefined;
            }
            read.set(number, field.content);
        }
        if (number === APPLICATION) {
            applications.push(field.content);
        }
    }
    return [read, applications];
}

/** The contents of the integers of the `SET OF INTEGER` that is the whole of `bytes`. @internal */
export function integers(bytes: Uint8Array<ArrayBuffer>): Uint8Array<ArrayBuffer>[] | undefined {
    const set = der.whole(bytes, der.SET);
    if (set === undefined) {
        return undefined;
    }
    const reader = new der.Reader(set);
    const read: Uint8Array<ArrayBuffer>[] = [];
    while (!reader.empty()) {
        const integer = reader.element(der.INTEGER);
        if (integer === undefined) {
            return undefined;
        }
        read.push(integer);
    }
    return read;
}
