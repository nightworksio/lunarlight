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

import { jsonMembers, jsonUnique, lower, textOf, utf8 } from '@nightworksio/lunarlight-shared';
import {
    type Algorithm,
    Compact,
    type JwsError,
    type Verify,
    x509,
} from '@nightworksio/lunarlight-crypto';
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
    MODEL_STATUSES,
    Model,
    Models,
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
 * A service that publishes metadata as the FIDO Metadata Service does: where, under what name it
 * signs, and the roots its certificate chains to.
 */
export class MetadataService {
    readonly #url: SecretText;
    readonly #signer: string;
    readonly #roots: readonly x509.Certificate[];

    /**
     * The service at `url` whose certificate is made out to the DNS name `signer` and chains to one
     * of `roots`: one a vendor or a test keeps, FIDO's own being {@link MetadataService.fido}. The
     * certificate is for a server, as FIDO's is, or names no purpose. It throws a `WebAuthnError` of `roots` where no root is given, or one is given twice.
     */
    constructor(url: SecretText, signer: string, roots: readonly x509.Certificate[]) {
        if (roots.length === 0 || !rootsOnce(roots)) {
            refuse('roots');
        }
        this.#url = url;
        this.#signer = signer;
        this.#roots = [...roots];
    }

    /** FIDO's own: {@link METADATA_URL}, {@link METADATA_SIGNER} and {@link METADATA_ROOT}. */
    static fido(): MetadataService {
        const url = SecretText.of(METADATA_URL);
        return new MetadataService(url, METADATA_SIGNER, [root(METADATA_ROOT)]);
    }

    /**
     * The models `metadata` lists, as it was served, checked at `now`, its certificates against the
     * revocation lists `lists`. `held` is the number of the metadata held, where some is.
     *
     * For a caller that fetches for itself; {@link MetadataService.fetch} does both. It is rejected
     * with a {@link MetadataError} of the first check that fails, in the order of its kinds.
     */
    async check(
        metadata: string | Uint8Array,
        lists: readonly x509.RevocationList[],
        held: number | undefined,
        now: Date,
        verify: Verify = verified,
    ): Promise<Models> {
        const token = read(metadata);
        await this.#signed(verify, token, new x509.Check(this.#roots, now).against(lists));
        return contents(token.payload(), held, now);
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
        const check = new x509.Check(this.#roots, now);
        const chain = await this.#signed(verify, token, check);
        const lists = await listsOf(send, chain);
        try {
            await check.against(lists).verify(verify, chain);
        } catch (error) {
            // A check throws only the rule the chain broke.
            throw new MetadataError('chain', { chain: error as x509.ChainError });
        }
        return contents(token.payload(), held, now);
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
     * The certificates of `token`, whose signature is the first one's, made out to the service, once
     * `check` finds them a chain.
     */
    async #signed(
        verify: Verify,
        token: Compact,
        check: x509.Check,
    ): Promise<readonly x509.Certificate[]> {
        const algorithm = readAs('algorithm', () => token.algorithm(SIGNED_UNDER));
        const chain = readAs('unreadable', () => token.certificates());
        let own: x509.Certificate;
        try {
            own = await token.verifyChained(verify, algorithm, check);
        } catch (error) {
            // A token's check throws nothing but its own refusals.
            const { chain: broken } = error as JwsError;
            throw broken === undefined
                ? new MetadataError('signature')
                : new MetadataError('chain', { chain: broken });
        }
        if (!madeOutTo(own, this.#signer) || own.purposes()?.includes(FOR_A_SERVER) === false) {
            throw new MetadataError('signer');
        }
        return chain;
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
 * overdue at `now`. @internal
 */
export function contents(payload: Uint8Array, held: number | undefined, now: Date): Models {
    const [models, number] = published(payload) ?? contentsRefused();
    if (held !== undefined && held > number) {
        throw new MetadataError('older');
    }
    if (!models.standsAt(now)) {
        throw new MetadataError('expired');
    }
    return models;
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
    const { roots, description } = stated(members['metadataStatement'], certificates);
    return new Model({
        aaguid: aaguid === undefined ? undefined : identifier(aaguid),
        keys: keys === undefined ? [] : (keyIdentifiers(keys) ?? contentsRefused()),
        roots,
        reports: listed(statusReports).flatMap(reported),
        description,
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

/** The roots and the description the metadata statement `value` gives, where there is one. */
function stated(
    value: unknown,
    certificates: Map<string, x509.Certificate | undefined>,
): { readonly roots: readonly x509.Certificate[]; readonly description: string | undefined } {
    if (value === undefined) {
        return { roots: [], description: undefined };
    }
    const members = jsonMembers(value) ?? contentsRefused();
    const written = listed(members['attestationRootCertificates']);
    if (written.length > MOST_MODEL_ROOTS) {
        contentsRefused();
    }
    const roots = written.map((one) =>
        typeof one === 'string' ? certificateOf(one, certificates) : contentsRefused(),
    );
    const { description } = members;
    return {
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
