// The FIDO Metadata Service: its metadata fetched, checked against the revocation lists its
// certificates name once it is the service's, and asked for again only where it is newer.
import { utf8 } from '@nightworksio/lunarlight-shared';
import { x509 } from '@nightworksio/lunarlight-crypto';
import { base64, fromBase64 } from '@nightworksio/lunarlight-encoding';
import type { HttpRequest, HttpResponse } from '@nightworksio/lunarlight-http';
import { codes } from '@nightworksio/lunarlight-problem';
import { SecretText } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import { list, text } from '../../tools/vectors.ts';
import {
    METADATA_KINDS,
    METADATA_SIGNER,
    METADATA_URL,
    MOST_METADATA_BYTES,
    MOST_MODELS,
    MetadataError,
    type MetadataKind,
    MetadataService,
    WebAuthnError,
} from '../src/index.ts';
import { addresses, contents } from '../src/metadata.ts';
import { ROOT, fromHex, input } from './make.ts';
import { cases } from './cases.ts';

/** Where the vectors' service answers, and its certificates' lists. */
const URL = 'https://mds.example/';
const ROOTS_LIST = 'http://lists.example/root.crl';
const GONE = 'http://lists.example/gone.crl';
const OWN_LIST = 'http://lists.example/authority.crl';

const ders = (value: unknown): Uint8Array<ArrayBuffer>[] =>
    list(value).map((der) => fromBase64(text(der)) ?? new Uint8Array());

/** The service, the metadata and the lists of the vector `name` of `metadata/`. */
function served(name: string) {
    const given = input(`metadata/${name}`);
    const [root = new Uint8Array(), own = new Uint8Array()] = ders(given['lists']);
    return {
        service: new MetadataService(
            SecretText.of(URL),
            text(given['signer']),
            ders(given['roots']).map((der) => x509.Certificate.read(der)),
        ),
        metadata: text(given['metadata']),
        root,
        own,
        now: new Date(Number(given['now']) * 1000),
    };
}

/** An answer of `status` and `body`. */
const answer = (
    status: number,
    body: HttpResponse['body'] = '',
    headers: HttpResponse['headers'] = [],
): HttpResponse => ({ status, headers, body });

/** What sends the requests `answers` holds an answer for, and keeps each it sent. */
function scripted(answers: Readonly<Record<string, HttpResponse>>) {
    const sent: HttpRequest[] = [];
    const send = (request: HttpRequest): HttpResponse => {
        sent.push(request);
        const answered = answers[request.url.expose()];
        if (answered === undefined) {
            throw new Error('nothing answers there');
        }
        return answered;
    };
    return { sent, send, urls: () => sent.map((request) => request.url.expose()) };
}

/** The error `promise` is rejected with. */
async function rejected(promise: Promise<unknown>): Promise<MetadataError> {
    const error = await promise.then(
        () => undefined,
        (refused: unknown) => refused,
    );
    if (error instanceof MetadataError) {
        return error;
    }
    throw new Error(`not refused as metadata is: ${String(error)}`);
}

test('metadata is fetched and checked against the lists its certificates name', async () => {
    const { service, metadata, root, own, now } = served('of-one-model');
    const http = scripted({
        [URL]: answer(200, utf8(metadata)),
        [GONE]: answer(404),
        [OWN_LIST]: answer(200, own),
        [ROOTS_LIST]: answer(200, root),
    });
    const models = await service.fetch(http.send, undefined, now);
    const kept = cases().find((vector) => vector.path === 'metadata/of-one-model.json');
    expect({ ok: models?.toJson() }).toEqual(kept?.expect);
    // An address that is no `http` one is never asked.
    expect(http.urls()).toEqual([URL, GONE, OWN_LIST, ROOTS_LIST]);
    expect(http.sent.map((request) => request.mostBytes)).toEqual([
        MOST_METADATA_BYTES,
        x509.MOST_LIST_BYTES,
        x509.MOST_LIST_BYTES,
        x509.MOST_LIST_BYTES,
    ]);
    expect(http.sent[0]?.headers).toEqual([]);
    expect(new Set(http.sent.map((request) => request.method))).toEqual(new Set(['GET']));
});

test('a list is asked for at the first four addresses HTTP asks', () => {
    const at = (place: number): string => `http://lists.example/${String(place)}.crl`;
    const others = ['ldap://lists.example/http://none', 'https:none', ''];
    const secure = 'https://lists.example/0.crl';
    const points = [...others, secure, at(1), at(2), at(3), at(4)];
    expect(addresses(points)).toEqual([secure, at(1), at(2), at(3)]);
});

test('metadata lists the most models and no more, a root of several read once', () => {
    const now = new Date(1_800_000_000_000);
    const listing = (entry: string, count: number): Uint8Array<ArrayBuffer> => {
        const entries = Array.from({ length: count }, () => entry).join(',');
        return utf8(`{"no":1,"nextUpdate":"2027-01-15","entries":[${entries}]}`);
    };
    const none = '{"statusReports":[]}';
    expect(contents(listing(none, MOST_MODELS), undefined, now).models).toEqual([]);
    expect(() => contents(listing(none, MOST_MODELS + 1), undefined, now)).toThrow(
        expect.objectContaining({ kind: 'contents' }),
    );
    const model = JSON.stringify({
        aaguid: '30313233-3435-3637-3839-616263646566',
        statusReports: [],
        metadataStatement: {
            attestationRootCertificates: [base64(fromHex(ROOT)), 'none'],
        },
    });
    const [one, other] = contents(listing(model, 2), undefined, now).models;
    expect(one?.roots).toHaveLength(1);
    expect(one?.roots[0]).toBe(other?.roots[0]);
});

test('each report keeps the day it took effect, where it is written as one', () => {
    const entry = JSON.stringify({
        aaguid: '30313233-3435-3637-3839-616263646566',
        statusReports: [
            { status: 'FIDO_CERTIFIED_L1', effectiveDate: '2026-03-01' },
            { status: 'USER_VERIFICATION_BYPASS', effectiveDate: '2026-01-01' },
            { status: 'UPDATE_AVAILABLE', effectiveDate: '2026-1-5' },
            { status: 'REVOKED' },
            { status: 'FIDO_CERTIFIED_L9', effectiveDate: '2026-01-01' },
            { status: 'REVOKED', effectiveDate: 7 },
        ],
    });
    const payload = utf8(`{"no":1,"nextUpdate":"2027-01-15","entries":[${entry}]}`);
    const [model] = contents(payload, undefined, new Date(1_800_000_000_000)).models;
    expect(model?.reports).toEqual([
        { status: 'UPDATE_AVAILABLE', effective: undefined },
        { status: 'REVOKED', effective: undefined },
        { status: 'USER_VERIFICATION_BYPASS', effective: '2026-01-01' },
        { status: 'FIDO_CERTIFIED_L1', effective: '2026-03-01' },
    ]);
});

test('metadata held is asked for only where it is newer', async () => {
    const { service, metadata, root, own, now } = served('of-one-model');
    const unchanged = scripted({ [URL]: answer(304) });
    expect(await service.fetch(unchanged.send, 77, now)).toBeUndefined();
    const [asked] = unchanged.sent[0]?.headers ?? [];
    expect([asked?.[0], asked?.[1].expose()]).toEqual(['If-None-Match', '"77"']);
    // A service that says nothing changed to who holds nothing says nothing.
    const refused = await rejected(service.fetch(unchanged.send, undefined, now));
    expect([refused.kind, refused.status]).toEqual(['answered', 304]);
    const older = scripted({
        [URL]: answer(200, metadata),
        [GONE]: answer(200, own),
        [ROOTS_LIST]: answer(200, root),
    });
    expect((await rejected(service.fetch(older.send, 78, now))).kind).toBe('older');
    expect(older.urls()).toEqual([URL, GONE, ROOTS_LIST]);
});

test('a list that cannot be had refuses the metadata', async () => {
    const { service, metadata, root, now } = served('of-one-model');
    const http = scripted({
        [URL]: answer(200, metadata),
        [GONE]: answer(200, 'no list'),
        [ROOTS_LIST]: answer(200, root),
    });
    const refused = await rejected(service.fetch(http.send, undefined, now));
    expect([refused.kind, refused.chain?.kind]).toEqual(['chain', 'revocation_unknown']);
    expect(refused.message).toContain(refused.chain?.message);
    expect(refused.cause).toBe(refused.chain);
    expect(refused.said.id).toBe('said.joined.because_withheld');
    expect(refused.name).toBe('MetadataError');
    const dropped = scripted({
        [URL]: answer(200, metadata),
        [GONE]: { ...answer(200), body: null },
        [ROOTS_LIST]: answer(200, root),
    });
    expect((await rejected(service.fetch(dropped.send, undefined, now))).kind).toBe('chain');
});

test('no list is asked for before the metadata is the service’s', async () => {
    for (const [name, kind] of [
        ['to-another-root', 'chain'],
        ['signed-by-another-key', 'signature'],
        ['signer-another', 'signer'],
        ['of-json', 'unreadable'],
        ['signed-under-none', 'algorithm'],
    ] as const) {
        const { service, metadata, now } = served(name);
        const http = scripted({ [URL]: answer(200, metadata) });
        expect((await rejected(service.fetch(http.send, undefined, now))).kind, name).toBe(kind);
        expect(http.urls(), name).toEqual([URL]);
    }
});

test('a service that refuses or says nothing is told of', async () => {
    const { service, now } = served('of-one-model');
    const asked = (response: HttpResponse) =>
        rejected(service.fetch(scripted({ [URL]: response }).send, undefined, now));
    const busy = await asked(answer(429, '', [['Retry-After', '120']]));
    expect([busy.kind, busy.status, busy.retryAfter]).toEqual(['answered', 429, 120_000_000_000n]);
    expect(busy.message).toMatch(/ \(429\)$/u);
    const long = await asked({ ...answer(200), body: null, mostBytes: 4 });
    expect([long.kind, long.mostBytes]).toEqual(['too_long', 4]);
    expect(long.message).toBe('the metadata is longer than is read, which is 4 bytes');
    const silent = await rejected(service.fetch(scripted({}).send, undefined, now));
    expect(silent.kind).toBe('unanswered');
    expect(silent.message).toContain('nothing answers there');
    expect(silent.cause).toEqual(new Error('nothing answers there'));
});

test('metadata is read within its bounds', async () => {
    const { service, now } = served('of-one-model');
    const checked = async (metadata: string | Uint8Array) =>
        (await rejected(service.check(metadata, [], undefined, now))).kind;
    expect(await checked(new Uint8Array(MOST_METADATA_BYTES).fill(0x20))).toBe('unreadable');
    expect(await checked(new Uint8Array(MOST_METADATA_BYTES + 1).fill(0x20))).toBe('too_long');
    expect(await checked(Uint8Array.of(0xff))).toBe('unreadable');
    expect(MOST_MODELS).toBeGreaterThan(560);
});

test('FIDO’s own service is known, and a service is given a root and none twice', async () => {
    const { metadata, now } = served('of-one-model');
    // Its root is another than the vectors', so their metadata is not FIDO's.
    const fido = MetadataService.fido();
    expect([METADATA_URL, METADATA_SIGNER]).toEqual([
        'https://mds.fidoalliance.org/',
        'mds.fidoalliance.org',
    ]);
    expect((await rejected(fido.check(metadata, [], undefined, now))).chain?.kind).toBe('no_root');
    const root = x509.Certificate.read(fromHex(ROOT));
    for (const roots of [[], [root, root]]) {
        expect(() => new MetadataService(SecretText.of(URL), 'mds.example', roots)).toThrow(
            WebAuthnError,
        );
    }
});

test('metadata overdue is taken where the service says so, and its models vouch', async () => {
    const { metadata, now } = served('of-one-model');
    const given = input('metadata/of-one-model');
    const roots = ders(given['roots']).map((der) => x509.Certificate.read(der));
    const loose = new MetadataService(SecretText.of(URL), 'mds.example', roots, {
        overdue: 'allowed',
    });
    // Its next issue is due on 1 July 2026, and its certificates hold on.
    const late = new Date(1_785_000_000_000);
    const strict = new MetadataService(SecretText.of(URL), 'mds.example', roots);
    const refused = await rejected(strict.check(metadata, 'unchecked', undefined, late));
    expect(refused.kind).toBe('expired');
    const models = await loose.check(metadata, 'unchecked', undefined, late);
    expect([models.overdue, models.standsAt(late)]).toEqual(['allowed', false]);
    expect((await strict.check(metadata, 'unchecked', undefined, now)).overdue).toBe('refused');
});

test('each kind says what is wrong', () => {
    const said = METADATA_KINDS.map((kind) => new MetadataError(kind).message);
    expect(new Set(said).size).toBe(METADATA_KINDS.length);
    expect(new MetadataError('older').cause).toBeUndefined();
    for (const kind of METADATA_KINDS) {
        expect(new MetadataError(kind).said.id).toBe(`webauthn.metadata.${kind}`);
    }
    const fault = { id: 'webauthn.metadata.answered', arguments: {} };
    const answered = new MetadataError('answered', { status: 404 });
    expect(answered.message.endsWith(' (404)')).toBe(true);
    expect(JSON.parse(JSON.stringify(answered.said))).toEqual({
        id: 'http.answer.status',
        arguments: { fault, status: 404 },
    });
    const long = new MetadataError('too_long', { mostBytes: 4 });
    expect(long.message).toBe('the metadata is longer than is read, which is 4 bytes');
    // What the client said is for whoever runs it, and in no JSON.
    const silent = new MetadataError('unanswered', { cause: new Error('no route') });
    expect(silent.message).toBe('the metadata service did not answer: no route');
    expect(silent.said.id).toBe('said.joined.because_words');
    expect(JSON.stringify(silent.said)).not.toContain('no route');
});

test('metadata not taken is explained as the crate explains it', () => {
    const { UNTAKEN: code } = codes('https://acme.example/errors', {
        UNTAKEN: { code: 'ACME-1', status: 502, title: 'Metadata', docs: 'Try again.' },
    });
    const explained = METADATA_KINDS.map((kind) => new MetadataError(kind).explain(code));
    for (const problem of explained) {
        expect(problem.code).toBe(code);
        expect(problem.means).toBe(
            'No list of models was read from it, and the one held stands as it did.',
        );
    }
    expect(explained.map((problem) => problem.detail)).toEqual(
        METADATA_KINDS.map((kind) => new MetadataError(kind).message),
    );
    expect(explained.map((problem) => problem.detailSaid?.id)).toEqual(
        METADATA_KINDS.map((kind) => `webauthn.metadata.${kind}`),
    );
    const told = (kind: MetadataKind) => {
        const problem = new MetadataError(kind).explain(code);
        return [problem.what, problem.todo];
    };
    expect(told('unanswered')).toEqual([
        'The metadata service did not answer.',
        'Check that it can be reached from here, then try again.',
    ]);
    for (const [kind, what] of [
        ['answered', 'The metadata service answered with no metadata.'],
        ['too_long', 'The metadata is longer than is read.'],
        ['chain', 'The certificates of the metadata are not taken.'],
        ['signer', 'The metadata is signed by another than the metadata service.'],
    ] as const) {
        expect(told(kind)[0]).toBe(what);
    }
    expect(told('answered')[1]).toContain('address');
    expect(told('too_long')[1]).toContain('ten megabytes');
    expect(told('chain')[1]).toContain('revocation lists');
    expect(told('signer')[1]).toContain('made out to');
    expect(told('older')[1]).toContain('clock');
    expect(told('expired')).toEqual(told('older'));
    // What cannot be read and what does not hold are told alike.
    for (const kind of ['unreadable', 'algorithm', 'signature', 'contents'] as const) {
        expect(told(kind)).toEqual([
            'The metadata cannot be read, or its signature does not hold.',
            'Fetch it again, whole, as the service serves it.',
        ]);
    }
});
