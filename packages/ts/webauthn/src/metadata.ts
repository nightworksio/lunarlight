// The FIDO Metadata Service, version 3: what FIDO publishes of every authenticator model it knows,
// fetched, checked and read into `Models`, as the Rust crate's `MetadataService` does.
//
// The metadata is one JWS of some ten megabytes, whose payload lists the models. It is checked as
// section 3.2 of the FIDO Metadata Service (version 3.1) has a relying party check it: a JWS in the
// compact form that carries its key's certificates in `x5c`, never by a URL in `x5u`; the
// certificates a chain to the service's root, none of them revoked as its issuer's revocation list
// says, a list that cannot be had refusing the metadata; the signature the first certificate's;
// that certificate made out to the service, as its authority certifies whoever owns a domain, and
// for a server, as FIDO's is, where it names a purpose at all; the payload read, one with an object
// that names a member twice refused, as two readers would read two things in it; its number no lower than that of the metadata held, and the day its next issue is
// due not over, since whoever keeps the next issue from arriving keeps from it what that revokes.
//
// A model with neither an AAGUID nor a key's identifier, as one of FIDO's older UAF protocol is, is
// passed over, and so is a status not read here, as section 3.1.4 asks, and a root that is no
// certificate read here, to which no chain then leads. Each report keeps the day it took effect
// (`effectiveDate`), which the model is judged by as `Models` says; one whose day is not written as
// ISO 8601 writes one is kept as one of no day, in force for as long as it is listed.
//
// The service's root is held to its dates, as every root of a chain is.
//
// `fetch` makes every one of these checks. A relying party that is handed its metadata by hand may
// have to do without some of them, and says so by name: `unchecked` in place of the revocation
// lists, `overdue` and `anchor`. None is ever chosen for it, and each says what is no longer known
// once it is.

import {
    itemAt,
    jsonMembers,
    jsonUnique,
    lower,
    same,
    textOf,
    utf8,
} from '@nightworksio/lunarlight-shared';
import { type Algorithm, Compact, Jwk, type Verify, x509 } from '@nightworksio/lunarlight-crypto';
import { verify as verified } from '@nightworksio/lunarlight-crypto-rustcrypto';
import {
    type HttpResponse,
    type Send,
    Validators,
    httpRequest,
    retryAfterOf,
    succeeded,
} from '@nightworksio/lunarlight-http';
import { SecretText } from '@nightworksio/lunarlight-secret';

import { MOST_METADATA_BYTES, MOST_MODEL_ROOTS, MOST_MODELS, MOST_NAME_BYTES } from './bounds.ts';
import { fromUuid, integer } from './encoding.ts';
import { refuse } from './error.ts';
import { MetadataError } from './metadataError.ts';
import {
    ATTACHMENTS,
    type Attachment,
    MODEL_STATUSES,
    Model,
    Models,
    type Overdue,
    type Report,
    U32,
    day,
    keyIdentifiers,
} from './models.ts';
import { root } from './root.ts';
import { rootsOnce } from './settings.ts';

/** Where FIDO publishes its metadata. */
export const METADATA_URL = 'https://mds.fidoalliance.org/';

/** The name the certificate FIDO signs its metadata with is made out to. */
export const METADATA_SIGNER = 'mds.fidoalliance.org';

/** The root FIDO's certificate chains to, GlobalSign's Root R3, in DER in base64 with its padding. */
export const METADATA_ROOT =
    'MIIDXzCCAkegAwIBAgILBAAAAAABIVhTCKIwDQYJKoZIhvcNAQELBQAwTDEgMB4GA1UECxMXR2xvYmFsU2lnbiBSb290IENBIC0gUjMxEzARBgNVBAoTCkdsb2JhbFNpZ24xEzARBgNVBAMTCkdsb2JhbFNpZ24wHhcNMDkwMzE4MTAwMDAwWhcNMjkwMzE4MTAwMDAwWjBMMSAwHgYDVQQLExdHbG9iYWxTaWduIFJvb3QgQ0EgLSBSMzETMBEGA1UEChMKR2xvYmFsU2lnbjETMBEGA1UEAxMKR2xvYmFsU2lnbjCCASIwDQYJKoZIhvcNAQEBBQADggEPADCCAQoCggEBAMwldpB5BngiFvXAg7aEyiie/QV2EcWtiHL8RgJDx7KKnQRfJMsuS+FggkbhUqsMgUdwbN1k0ev1LKMPgj0MK66X17YUhhB5uzsTgHeMCOFJ0mpiLx9e+pZo34knlTifBtc+ycsmWQ1z3rDI6SYOgxXG71uL0gRgykmmKPZpO/bLyCiR5Z2KYVc3rHQU3HTgOu5yLy6c+9C7v/U9AOEGM+iCK65TpjoWc4zdQQ4gOsC0p6Hpsk+QLjJg6VfLuQSSaGjlOCZgdbKfd/+RFO+uIEn8rUAVSNECMWEZXriX7613t2Saer9fwRPvm2L7DWzgVGkWqQPabumDk3F2xmmFghcCAwEAAaNCMEAwDgYDVR0PAQH/BAQDAgEGMA8GA1UdEwEB/wQFMAMBAf8wHQYDVR0OBBYEFI/wS3+oLkUkrk1Q+mOai97i3Ru8MA0GCSqGSIb3DQEBCwUAA4IBAQBLQNvAUKr+yAzv95ZURUm7lgAJQayzE4aGKAczymvmdLm6AC2upArT9fHxD4q/c2dKg8dEe3jgr25sbwMpjjM5RcOO5LlXbKr8EpbsU8Yt5CRsuZRj+9xTaGdWPoO4zzUhw8lo/s7awlOqzJCK6fBdRoyV3XpYKBovHd7NADdBj+1EbddTKJd+82cEHhXXipa0095MJ6RMG3NzdvQXmcIfeg7jLQitChws/zyrVQ4PkX4268NXSb7hLi18YIvDQVETI53O9zJrlAGomecsMx86OyXShkDOOyyGeMlhLxS67ttVb9+E7gUJTb0o2HLO02JQZR7rkpeDMdmztcpHWD9f';

/** The purpose of a server's certificate, `id-kp-serverAuth`, which is what FIDO's names. */
const FOR_A_SERVER = '1.3.6.1.5.5.7.3.1';

/** The most addresses one certificate's revocation list is asked for at. */
const MOST_POINTS = 4;

/**
 * The algorithms metadata is taken signed under: RSA over SHA-256, which FIDO signs under, and
 * ECDSA, which the specification's example does.
 */
const SIGNED_UNDER: readonly Algorithm[] = ['RsaPkcs1Sha256', 'EcdsaP256Sha256', 'EcdsaP384Sha384'];

/**
 * What of a service's root is trusted: `certificate`, the default, the certificate that was given,
 * held to its dates; or `name_and_key`, its name and key alone, which is all RFC 5280 (section
 * 6.1.1) takes of a trust anchor. A certificate above the service's own that has that name and key
 * is the root then, in whichever issue, and ends the chain: it and what is above it are not read on.
 *
 * What is no longer known under `name_and_key` is whether the root was retired: its dates are asked
 * of nobody, so an authority that let its root run out is trusted for as long as the caller names
 * it.
 */
export type Anchor = 'certificate' | 'name_and_key';

/**
 * The checks of metadata a service does without, each for a relying party that is handed its
 * metadata by hand, and none unless it is named here.
 */
export interface Loosened {
    /** What of its root is trusted. */
    readonly anchor?: Anchor;
    /**
     * Whether metadata is taken once the day its next issue was due is over, as {@link Overdue} says.
     * The models it lists keep the choice, and vouch by it.
     */
    readonly overdue?: Overdue;
}

/**
 * A service that publishes metadata as the FIDO Metadata Service does: where, under what name it
 * signs, and the roots its certificate chains to.
 */
export class MetadataService {
    readonly #url: SecretText;
    readonly #signer: string;
    readonly #roots: readonly x509.Certificate[];
    readonly #anchor: Anchor;
    readonly #overdue: Overdue;

    /**
     * The service at `url` whose certificate is made out to the DNS name `signer` and chains to one
     * of `roots`: one a vendor or a test keeps, FIDO's own being {@link MetadataService.fido}. The
     * certificate is for a server, as FIDO's is, or names no purpose. Every check is made unless
     * `loosened` names one to do without. It throws a `WebAuthnError` of `roots` where no root is
     * given, or one is given twice.
     */
    constructor(
        url: SecretText,
        signer: string,
        roots: readonly x509.Certificate[],
        loosened: Loosened = {},
    ) {
        if (roots.length === 0 || !rootsOnce(roots)) {
            refuse('roots');
        }
        this.#url = url;
        this.#signer = signer;
        this.#roots = [...roots];
        this.#anchor = loosened.anchor ?? 'certificate';
        this.#overdue = loosened.overdue ?? 'refused';
    }

    /** FIDO's own: {@link METADATA_URL}, {@link METADATA_SIGNER} and {@link METADATA_ROOT}. */
    static fido(loosened: Loosened = {}): MetadataService {
        const url = SecretText.of(METADATA_URL);
        return new MetadataService(url, METADATA_SIGNER, [root(METADATA_ROOT)], loosened);
    }

    /**
     * The models `metadata` lists, as it was served, checked at `now`, its certificates against the
     * revocation lists `lists`, one of which has to answer for each. `held` is the number of the
     * metadata held, where some is.
     *
     * `lists` is `unchecked` for a relying party that is handed metadata by hand and no lists with
     * it. What is no longer known then is whether the authority took the service's certificate back,
     * as it does once its key leaks: metadata whoever holds that key signed is taken until the
     * certificate runs out. The FIDO Metadata Service requires the check (version 3.1, section 3.2).
     *
     * For a caller that fetches for itself; {@link MetadataService.fetch} does both. It is rejected
     * with a {@link MetadataError} of the first check that fails, in the order of its kinds.
     */
    async check(
        metadata: string | Uint8Array,
        lists: readonly x509.RevocationList[] | 'unchecked',
        held: number | undefined,
        now: Date,
        verify: Verify = verified,
    ): Promise<Models> {
        const token = read(metadata);
        const check = this.#rooted(now);
        await this.#signed(verify, token, lists === 'unchecked' ? check : check.against(lists));
        return contents(token.payload(), held, now, this.#overdue);
    }

    /**
     * The models the service lists, asked for with `send` and checked at `now` as
     * {@link MetadataService.check} checks them, against the revocation lists its certificates name,
     * fetched with `send` too; or nothing where the service has none newer than `held`, the number
     * of the metadata held.
     *
     * The metadata is good until the day it says its next is due, so it is asked for once a day at
     * the most, and kept with `Models.toJson`. The revocation lists are at addresses its
     * certificates name, on plain `http`, as authorities serve them: a list is signed. They are
     * asked for only once the chain, the signature and the name have held, so nobody but the
     * authority chooses where.
     *
     * It is rejected as {@link MetadataService.check} is, and with a {@link MetadataError} of
     * `unanswered`, `answered` or `too_long` for the service's own answer. A revocation list that
     * cannot be had is `chain`, with `revocation_unknown`.
     */
    async fetch(
        send: Send,
        held: number | undefined,
        now: Date,
        verify: Verify = verified,
    ): Promise<Models | undefined> {
        // The service's entity tag is the number (section 3.2).
        const known = new Validators(held === undefined ? undefined : `"${String(held)}"`);
        const response = await this.#asked(send, known);
        if (known.unchanged(response)) {
            return undefined;
        }
        const token = read(body(response));
        const check = this.#rooted(now);
        const chain = await this.#signed(verify, token, check);
        const lists = await listsOf(send, chain);
        await chained(verify, check.against(lists), chain);
        return contents(token.payload(), held, now, this.#overdue);
    }

    /** The check of a chain to the service's roots at `now`. */
    #rooted(now: Date): x509.Check {
        const check = new x509.Check(this.#roots, now);
        return this.#anchor === 'name_and_key' ? check.ignoringTheRootsDates() : check;
    }

    /**
     * The certificates of `chain` below the first that is a root of the service by its name and key,
     * where those are what is trusted. The service's own certificate, the first, is never its own
     * root.
     */
    #belowTheRoot(chain: readonly x509.Certificate[]): readonly x509.Certificate[] {
        const at = chain.findIndex(
            (certificate, place) =>
                place > 0 &&
                this.#anchor === 'name_and_key' &&
                this.#roots.some(
                    (root) =>
                        same(root.subject().der(), certificate.subject().der()) &&
                        root.key().equals(certificate.key()),
                ),
        );
        return at === -1 ? chain : chain.slice(0, at);
    }

    /** What the service answers, asked for what changed since `known`. */
    async #asked(send: Send, known: Validators): Promise<HttpResponse> {
        const request = known.asked(
            httpRequest({ method: 'GET', url: this.#url, mostBytes: MOST_METADATA_BYTES }),
        );
        try {
            return await send(request);
        } catch (error) {
            throw new MetadataError('unanswered', { cause: error });
        }
    }

    /**
     * The certificates of `token` below its root, whose signature is the first one's, made out to the
     * service, once `check` finds them a chain.
     */
    async #signed(
        verify: Verify,
        token: Compact,
        check: x509.Check,
    ): Promise<readonly x509.Certificate[]> {
        const algorithm = readAs('algorithm', () => token.algorithm(SIGNED_UNDER));
        const chain = this.#belowTheRoot(readAs('unreadable', () => token.certificates()));
        await chained(verify, check, chain);
        // A token's list of certificates holds one at the least.
        const own = itemAt(chain, 0);
        const key = Jwk.publicOf(own.key());
        // A key that JWS gives no form signs no token, and is refused as a signature that is wrong.
        const signed = key !== undefined && (await signedBy(token, verify, algorithm, key));
        if (!signed) {
            throw new MetadataError('signature');
        }
        if (!madeOutTo(own, this.#signer) || own.purposes()?.includes(FOR_A_SERVER) === false) {
            throw new MetadataError('signer');
        }
        return chain;
    }
}

/** Whether `key` verifies `token` as `algorithm` signs. */
async function signedBy(
    token: Compact,
    verify: Verify,
    algorithm: Algorithm,
    key: Jwk,
): Promise<boolean> {
    try {
        await token.verify(verify, algorithm, key);
        return true;
    } catch {
        return false;
    }
}

/** Refuses `chain` as `chain` where `check` finds it breaks a rule. */
async function chained(
    verify: Verify,
    check: x509.Check,
    chain: readonly x509.Certificate[],
): Promise<void> {
    try {
        await check.verify(verify, chain);
    } catch (error) {
        // A check throws only the rule the chain broke.
        throw new MetadataError('chain', { chain: error as x509.ChainError });
    }
}

/** What `run` answers, or a {@link MetadataError} of `kind` where it throws. */
function readAs<T>(kind: 'algorithm' | 'unreadable', run: () => T): T {
    try {
        return run();
    } catch {
        throw new MetadataError(kind);
    }
}

/** Whether `certificate` is made out to the DNS name `signer`, and one it cannot be read of is not. */
function madeOutTo(certificate: x509.Certificate, signer: string): boolean {
    try {
        return certificate
            .alternativeNames()
            .some((name) => name.kind === 'dns' && lower(name.text) === lower(signer));
    } catch {
        return false;
    }
}

/** The body of `response`, a success read whole. */
function body(response: HttpResponse): string | Uint8Array {
    if (!succeeded(response)) {
        throw new MetadataError('answered', {
            status: response.status,
            retryAfter: retryAfterOf(response),
        });
    }
    if (response.body === null) {
        throw new MetadataError('too_long', { mostBytes: response.mostBytes });
    }
    return response.body;
}

/** The JWS `metadata` is, with the line's end some servers write after it. */
function read(metadata: string | Uint8Array): Compact {
    const bytes = typeof metadata === 'string' ? utf8(metadata) : metadata;
    if (bytes.length > MOST_METADATA_BYTES) {
        throw new MetadataError('too_long');
    }
    let end = bytes.length;
    while (SPACES.has(bytes[end - 1] ?? 0)) {
        end -= 1;
    }
    // What is no UTF-8 is written as a word, which is no JWS either.
    const text = String(textOf(bytes.subarray(0, end)));
    return readAs('unreadable', () => Compact.read(text, MOST_METADATA_BYTES));
}

/** What ASCII parts words by: a tab, a line's end, a form feed, a carriage return and a space. */
const SPACES: ReadonlySet<number> = new Set([0x09, 0x0a, 0x0c, 0x0d, 0x20]);

/** Those of `points` a revocation list is asked for at: the first few that HTTP asks. @internal */
export function addresses(points: readonly string[]): readonly string[] {
    return points.filter((url) => /^https?:\/\//u.test(url)).slice(0, MOST_POINTS);
}

/**
 * The revocation lists the certificates of `chain` name, one of each that could be had: what is
 * missing is told by the check against them.
 */
async function listsOf(
    send: Send,
    chain: readonly x509.Certificate[],
): Promise<x509.RevocationList[]> {
    const lists: x509.RevocationList[] = [];
    for (const certificate of chain) {
        for (const url of addresses(certificate.revocationPoints())) {
            const list = await listAt(send, url);
            if (list !== undefined) {
                lists.push(list);
                break;
            }
        }
    }
    return lists;
}

/** The revocation list at `url`, where one can be had there. */
async function listAt(send: Send, url: string): Promise<x509.RevocationList | undefined> {
    const request = httpRequest({
        method: 'GET',
        url: SecretText.of(url),
        mostBytes: x509.MOST_LIST_BYTES,
    });
    try {
        const answered = body(await send(request));
        return x509.RevocationList.read(
            typeof answered === 'string' ? utf8(answered) : new Uint8Array(answered),
        );
    } catch {
        return undefined;
    }
}

/**
 * The models `payload` lists, where it is metadata as FIDO writes it, no older than `held` and not
 * overdue at `now`, unless `overdue` allows that. @internal
 */
export function contents(
    payload: Uint8Array,
    held: number | undefined,
    now: Date,
    overdue: Overdue = 'refused',
): Models {
    const [models, number] = published(payload) ?? contentsRefused();
    if (held !== undefined && held > number) {
        throw new MetadataError('older');
    }
    if (overdue === 'refused' && !models.standsAt(now)) {
        throw new MetadataError('expired');
    }
    return models.withOverdue(overdue);
}

/** Refuses what the metadata says. */
function contentsRefused(): never {
    throw new MetadataError('contents');
}

/**
 * The models `payload` lists (section 3.1.6), and its number: an object of `no`, the number,
 * `nextUpdate`, the day its next issue is due, and `entries`, one for each model.
 */
function published(payload: Uint8Array): readonly [Models, number] | undefined {
    const members = jsonUnique(payload, true);
    const number = integer(members?.['no'], U32);
    const next = members?.['nextUpdate'];
    const due = typeof next === 'string' ? day(next) : undefined;
    const entries: unknown = members?.['entries'];
    if (
        number === undefined ||
        due === undefined ||
        !Array.isArray(entries) ||
        entries.length > MOST_MODELS
    ) {
        return undefined;
    }
    const certificates = new Map<string, x509.Certificate | undefined>();
    const models = entries.map((entry: unknown) => modelOf(entry, certificates));
    const named = models.filter((model) => model.aaguid !== undefined || model.keys.length > 0);
    return [Models.published(named, Number(number), due), Number(number)];
}

/**
 * The model an entry describes (section 3.1.1), whose metadata statement names its roots.
 * `certificates` are those read already, by the text they are written as: a vendor lists one root
 * for each of its models.
 */
function modelOf(entry: unknown, certificates: Map<string, x509.Certificate | undefined>): Model {
    const members = jsonMembers(entry) ?? contentsRefused();
    const { aaguid, attestationCertificateKeyIdentifiers: keys, statusReports } = members;
    const { roots, description, attachments } = stated(members['metadataStatement'], certificates);
    return new Model({
        aaguid: aaguid === undefined ? undefined : identifier(aaguid),
        keys: keys === undefined ? [] : (keyIdentifiers(keys) ?? contentsRefused()),
        roots,
        reports: listed(statusReports).flatMap(reported),
        description,
        attachments,
    });
}

/** The identifier of a model that `value` writes. */
function identifier(value: unknown): Uint8Array<ArrayBuffer> {
    return (typeof value === 'string' ? fromUuid(value) : undefined) ?? contentsRefused();
}

/** `value` as a list. */
function listed(value: unknown): readonly unknown[] {
    return Array.isArray(value) ? value : contentsRefused();
}

/**
 * The report `report` is, where its status is one read here, with the day it took effect where
 * that is written as ISO 8601 writes one: one written otherwise is kept as one of no day, in force
 * for as long as it is listed.
 */
function reported(report: unknown): readonly Report[] {
    const members = jsonMembers(report);
    const status = members?.['status'];
    if (typeof status !== 'string') {
        return contentsRefused();
    }
    const effective = members?.['effectiveDate'];
    return MODEL_STATUSES.filter((known) => known === status).map((known) => ({
        status: known,
        effective: typeof effective === 'string' ? day(effective) : undefined,
    }));
}

/** The roots, the description and the hints the metadata statement `value` gives, where there is one. */
function stated(
    value: unknown,
    certificates: Map<string, x509.Certificate | undefined>,
): {
    readonly roots: readonly x509.Certificate[];
    readonly description: string | undefined;
    readonly attachments: readonly Attachment[];
} {
    if (value === undefined) {
        return { roots: [], description: undefined, attachments: [] };
    }
    const members = jsonMembers(value) ?? contentsRefused();
    const written = listed(members['attestationRootCertificates']);
    if (written.length > MOST_MODEL_ROOTS) {
        contentsRefused();
    }
    const roots = written.map((one) =>
        typeof one === 'string' ? certificateOf(one, certificates) : contentsRefused(),
    );
    const { description, attachmentHint: hints } = members;
    return {
        // A hint is shown and judges nothing, so one not written as FIDO writes it costs the hint
        // alone.
        attachments: Array.isArray(hints) ? ATTACHMENTS.filter((hint) => hints.includes(hint)) : [],
        roots: roots.filter((one) => one !== undefined),
        description:
            typeof description === 'string' && utf8(description).length <= MOST_NAME_BYTES
                ? description
                : undefined,
    };
}

/** The certificate `written` writes in base64, where it is one read here. */
function certificateOf(
    written: string,
    certificates: Map<string, x509.Certificate | undefined>,
): x509.Certificate | undefined {
    if (!certificates.has(written)) {
        let read: x509.Certificate | undefined;
        try {
            read = root(written);
        } catch {
            // One that is none is held as none, so that it is not read again.
        }
        certificates.set(written, read);
    }
    return certificates.get(written);
}
