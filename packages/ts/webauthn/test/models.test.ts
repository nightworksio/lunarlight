// The models a relying party takes: each found by what names it, refused for what it was reported
// as, and the list kept and read within its bounds, good until the day its next is due is over.
import { utf8 } from '@nightworksio/lunarlight-shared';
import { x509 } from '@nightworksio/lunarlight-crypto';
import { expect, test } from 'vitest';

import {
    ATTACHMENTS,
    type Attachment,
    MODEL_STATUSES,
    MOST_CONFIGURATION_BYTES,
    MOST_MODELS,
    Model,
    type ModelStatus,
    Models,
    REFUSED_STATUSES,
    RelyingParty,
    type Report,
} from '../src/index.ts';
import { day } from '../src/models.ts';
import { ROOT, fromHex } from './make.ts';
import { answered, thrown } from './thrown.ts';

const AAGUID = utf8('0123456789abcdef');
const NOW = new Date(1_800_000_000_000);
const root = x509.Certificate.read(fromHex(ROOT));
/** Section 16.1's root with another serial number, so another certificate. */
const another = x509.Certificate.read(fromHex(ROOT.replace('7f905d8b', '7f905d8c')));

/** The identifier of a key, 20 bytes of `byte`. */
const key = (byte: number): Uint8Array<ArrayBuffer> => new Uint8Array(20).fill(byte);

/** The roots `models` give for the model of `AAGUID`, or why there are none. */
const roots = (models: Models): readonly x509.Certificate[] | string =>
    answered(() => models.rootsFor({ aaguid: AAGUID }, NOW));

test('a model is found by what names it alone', () => {
    const models = Models.of([new Model({ keys: [key(7), key(8)], roots: [another] })]).and(
        new Model({ aaguid: AAGUID, roots: [root] }),
    );
    expect(roots(models)).toEqual([root]);
    expect(models.rootsFor({ key: key(8) }, NOW)).toEqual([another]);
    expect(thrown(() => models.rootsFor({ key: key(9) }, NOW))).toBe('model');
    expect(roots(Models.of())).toBe('model');
});

test('a model is named by 16 bytes, and its keys by 20', () => {
    expect(thrown(() => new Model({ aaguid: AAGUID.slice(1), roots: [] }))).toBe('models');
    expect(thrown(() => new Model({ keys: [key(1), new Uint8Array(21)], roots: [] }))).toBe(
        'models',
    );
    const model = new Model({ aaguid: AAGUID, roots: [], description: 'A key' });
    expect([model.keys, model.reports, model.statusesAt(NOW), model.description]).toEqual([
        [],
        [],
        [],
        'A key',
    ]);
    for (const reports of [
        [{ status: 'REVOKED', effective: '2027-1-15' }],
        [{ status: 'revoked' }],
    ] as Report[][]) {
        expect(thrown(() => new Model({ aaguid: AAGUID, roots: [], reports }))).toBe('models');
    }
    expect(() => model.statusesAt(new Date(Number.NaN))).toThrow(RangeError);
});

test('models named alike are taken together and refused together', () => {
    const models = Models.of([
        new Model({ aaguid: AAGUID, roots: [root] }),
        new Model({ aaguid: AAGUID, roots: [another] }),
    ]);
    expect(roots(models)).toEqual([root, another]);
    const revoked = new Model({ aaguid: AAGUID, roots: [], reports: [{ status: 'REVOKED' }] });
    expect(models.refuses(revoked, NOW)).toBe(true);
    expect(roots(models.and(revoked))).toBe('model_status');
});

test('a model is refused for what the list refuses and for being revoked', () => {
    expect(Models.of().refused).toEqual(REFUSED_STATUSES);
    for (const status of MODEL_STATUSES) {
        const listed = Models.of([
            new Model({ aaguid: AAGUID, roots: [root], reports: [{ status }] }),
        ]);
        const kept = (models: Models) => roots(models) !== 'model_status';
        expect(kept(listed), status).toBe(!REFUSED_STATUSES.includes(status));
        // Whatever a relying party refuses, it refuses a model revoked.
        expect(listed.refusing([]).refused).toEqual(['REVOKED']);
        expect(kept(listed.refusing([])), status).toBe(status !== 'REVOKED');
        expect(kept(listed.refusing([status])), status).toBe(false);
    }
});

test('a model is judged by the reports in force at the moment', () => {
    /** What a model of `reports` is on 2027-01-15, the examples' day, and whether it is refused. */
    const of = (...reports: readonly [ModelStatus, string?][]) => {
        const model = new Model({
            aaguid: AAGUID,
            roots: [root],
            reports: reports.map(([status, effective]) => ({ status, effective })),
        });
        return [model.statusesAt(NOW), roots(Models.of([model])) === 'model_status'];
    };
    // A report of a later day is not in force yet; one of that day is.
    expect(of(['USER_VERIFICATION_BYPASS', '2027-01-16'])).toEqual([[], false]);
    expect(of(['USER_VERIFICATION_BYPASS', '2027-01-15'])).toEqual([
        ['USER_VERIFICATION_BYPASS'],
        true,
    ]);
    // Each compromise is cleared by a certification of a later day.
    for (const compromise of [
        'USER_VERIFICATION_BYPASS',
        'ATTESTATION_KEY_COMPROMISE',
        'USER_KEY_REMOTE_COMPROMISE',
        'USER_KEY_PHYSICAL_COMPROMISE',
    ] as const) {
        expect(
            of(
                [compromise, '2026-03-01'],
                ['UPDATE_AVAILABLE', '2026-04-01'],
                ['FIDO_CERTIFIED_L1', '2026-05-01'],
            ),
            compromise,
        ).toEqual([['FIDO_CERTIFIED_L1', 'UPDATE_AVAILABLE'], false]);
    }
    const bypassed: [ModelStatus, string] = ['USER_VERIFICATION_BYPASS', '2026-03-01'];
    // Not by one of the same day, an earlier one, one not in force yet, one of no day, an update
    // alone or a certification other than FIDO's.
    for (const clearing of [
        ['FIDO_CERTIFIED', '2026-03-01'],
        ['FIDO_CERTIFIED', '2026-02-28'],
        ['FIDO_CERTIFIED', '2027-01-16'],
        ['FIDO_CERTIFIED'],
        ['UPDATE_AVAILABLE', '2026-04-01'],
        ['FIPS140_CERTIFIED_L2', '2026-04-01'],
    ] as [ModelStatus, string?][]) {
        const [statuses, refused] = of(bypassed, clearing);
        expect(statuses, String(clearing)).toContain('USER_VERIFICATION_BYPASS');
        expect(refused, String(clearing)).toBe(true);
    }
    // By any of FIDO's certifications, at any level.
    const certifications = MODEL_STATUSES.filter((status) => status.startsWith('FIDO_CERTIFIED'));
    for (const certified of certifications) {
        expect(of(bypassed, [certified, '2026-03-02']), certified).toEqual([[certified], false]);
    }
    // A compromise of no day is cleared by nothing, nor is one revoked.
    expect(of(['USER_VERIFICATION_BYPASS'], ['FIDO_CERTIFIED', '2026-03-02'])[1]).toBe(true);
    expect(of(['REVOKED', '2026-03-01'], ['FIDO_CERTIFIED', '2026-03-02'])[1]).toBe(true);
    // A compromise reported again after the certification holds again.
    expect(
        of(
            bypassed,
            ['FIDO_CERTIFIED', '2026-04-01'],
            ['USER_VERIFICATION_BYPASS', '2026-05-01'],
        )[1],
    ).toBe(true);
});

test('reports are kept by day and status, each once', () => {
    const reports: Report[] = [
        { status: 'REVOKED', effective: '2026-02-01' },
        { status: 'FIDO_CERTIFIED_L1', effective: '2026-01-01' },
        { status: 'UPDATE_AVAILABLE' },
        { status: 'FIDO_CERTIFIED', effective: '2026-01-01' },
        { status: 'FIDO_CERTIFIED_L1', effective: '2026-01-01' },
    ];
    const model = new Model({ aaguid: AAGUID, roots: [], reports });
    expect(model.reports).toEqual([
        { status: 'UPDATE_AVAILABLE', effective: undefined },
        { status: 'FIDO_CERTIFIED', effective: '2026-01-01' },
        { status: 'FIDO_CERTIFIED_L1', effective: '2026-01-01' },
        { status: 'REVOKED', effective: '2026-02-01' },
    ]);
    expect(Object.isFrozen(model.reports[0])).toBe(true);
    // They are written in that order, and read back in it however they are written.
    const json = Models.of([model]).toJson();
    const first =
        '[{"effective":null,"status":"UPDATE_AVAILABLE"},{"effective":"2026-01-01","status":"FIDO_CERTIFIED"}';
    expect(json).toContain(`"reports":${first}`);
    const reversed = json.replace(
        first,
        '[{"effective":"2026-01-01","status":"FIDO_CERTIFIED"},{"effective":null,"status":"UPDATE_AVAILABLE"},{"status":"UPDATE_AVAILABLE","effective":null}',
    );
    expect(reversed).not.toBe(json);
    expect(Models.fromJson(reversed).toJson()).toBe(json);
    const written = (report: string) =>
        answered(() =>
            Models.fromJson(json.replace('{"effective":null,"status":"UPDATE_AVAILABLE"}', report)),
        );
    expect(written('{"effective":null,"status":"UPDATE_AVAILABLE"}')).toBeInstanceOf(Models);
    for (const report of [
        '"UPDATE_AVAILABLE"',
        '{"status":"UPDATE_AVAILABLE"}',
        '{"effective":null}',
        '{"effective":null,"status":"UPDATE_AVAILABLE","more":1}',
        '{"effective":"2026-1-1","status":"UPDATE_AVAILABLE"}',
        '{"effective":20260101,"status":"UPDATE_AVAILABLE"}',
        '{"effective":null,"status":"update_available"}',
        '{"effective":null,"status":13}',
    ]) {
        expect(written(report), report).toBe('models');
    }
});

test('a list is cut to the models a relying party takes', () => {
    const certified = new Model({
        aaguid: AAGUID,
        roots: [root],
        reports: [{ status: 'FIDO_CERTIFIED_L2' }],
    });
    const models = Models.of([certified, new Model({ keys: [key(7)], roots: [] })]);
    const cut = models.only((model) => model.statusesAt(NOW).includes('FIDO_CERTIFIED_L2'));
    expect(cut.models).toEqual([certified]);
});

test('a list stands until the day its next is due is over', () => {
    const due = (day: string) =>
        Models.published([new Model({ aaguid: AAGUID, roots: [root] })], 1, day);
    // The examples' moment is 08:00 on that day.
    const models = due('2027-01-15');
    const after = (seconds: number) => models.standsAt(new Date(NOW.getTime() + seconds * 1000));
    expect([after(0), after(57_599), after(57_600)]).toEqual([true, true, false]);
    expect(roots(due('2027-01-14'))).toBe('models_expired');
    expect(Models.of().standsAt(NOW)).toBe(true);
    expect(() => models.standsAt(new Date(Number.NaN))).toThrow(
        new RangeError('the time is not one a timestamp holds'),
    );
});

test('a list that may be overdue vouches, and still says that it is', () => {
    const late = Models.published([new Model({ aaguid: AAGUID, roots: [root] })], 1, '2027-01-14');
    const allowed = late.withOverdue('allowed');
    expect([allowed.overdue, allowed.standsAt(NOW)]).toEqual(['allowed', false]);
    expect(roots(allowed)).toEqual([root]);
    // What is done to the list keeps the choice, and the rest of what it keeps.
    for (const kept of [
        allowed.only(() => true),
        allowed.refusing([]),
        allowed.withJudging('latest'),
    ]) {
        expect([kept.overdue, kept.number, kept.nextUpdate]).toEqual(['allowed', 1, '2027-01-14']);
    }
    expect(roots(allowed.withOverdue('refused'))).toBe('models_expired');
    for (const choice of ['taken', '', undefined] as unknown as 'allowed'[]) {
        expect(thrown(() => late.withOverdue(choice))).toBe('models');
    }
});

test('a model is judged by its latest report where the list says so', () => {
    /** The latest word on a model of `reports`, and whether either judging refuses it. */
    const of = (...reports: readonly [ModelStatus, string?][]) => {
        const model = new Model({
            aaguid: AAGUID,
            roots: [root],
            reports: reports.map(([status, effective]) => ({ status, effective })),
        });
        const history = Models.of([model]);
        const refused = (models: Models) => roots(models) === 'model_status';
        return [model.latestAt(NOW), refused(history), refused(history.withJudging('latest'))];
    };
    const leaked = ['ATTESTATION_KEY_COMPROMISE', '2026-03-01'] as const;
    expect(of([...leaked])).toEqual([['ATTESTATION_KEY_COMPROMISE'], true, true]);
    // An update reported later clears nothing, and is the latest word.
    expect(of([...leaked], ['UPDATE_AVAILABLE', '2026-04-01'])).toEqual([
        ['UPDATE_AVAILABLE'],
        true,
        false,
    ]);
    expect(of(['REVOKED', '2026-03-01'], ['FIDO_CERTIFIED', '2026-04-01'])).toEqual([
        ['FIDO_CERTIFIED'],
        true,
        false,
    ]);
    // Reports of one day are all the latest, one of no day always is, and one of a day to come is
    // not yet.
    expect(of([...leaked], ['UPDATE_AVAILABLE', '2026-03-01'])).toEqual([
        ['UPDATE_AVAILABLE', 'ATTESTATION_KEY_COMPROMISE'],
        true,
        true,
    ]);
    expect(of(['REVOKED'], ['FIDO_CERTIFIED', '2026-04-01'])).toEqual([
        ['FIDO_CERTIFIED', 'REVOKED'],
        true,
        true,
    ]);
    expect(of([...leaked], ['UPDATE_AVAILABLE', '2027-01-16'])).toEqual([
        ['ATTESTATION_KEY_COMPROMISE'],
        true,
        true,
    ]);
    expect(of()).toEqual([[], false, false]);
    expect(thrown(() => Models.of().withJudging('newest' as 'latest'))).toBe('models');
});

test('how a model is attached is kept by FIDO’s names, each once', () => {
    const attached = (...attachments: Attachment[]) =>
        answered(() => new Model({ aaguid: AAGUID, roots: [], attachments }).attachments);
    expect(attached()).toEqual([]);
    expect(attached('nfc', 'external', 'nfc')).toEqual(['external', 'nfc']);
    expect(attached(...ATTACHMENTS)).toEqual(ATTACHMENTS);
    expect(attached('external', 'usb' as Attachment)).toBe('models');
});

test('a day is read in one spelling', () => {
    expect(day('2027-01-15')).toBe('2027-01-15');
    for (const other of [
        '2027-02-29',
        '20270115',
        '2027-1-15',
        '2027-01',
        '2027',
        '+002027-01-15',
        '-000001-01-15',
        'none',
        '',
    ]) {
        expect(day(other), other).toBeUndefined();
    }
});

test('neither a model nor a list of them changes once it is made', () => {
    const model = new Model({ aaguid: AAGUID, roots: [root] });
    expect([Object.isFrozen(model), Object.isFrozen(Models.of([model]))]).toEqual([true, true]);
});

test('a list is kept and read again', () => {
    const models = Models.published(
        [
            new Model({
                aaguid: AAGUID,
                roots: [root, another],
                reports: [{ status: 'UPDATE_AVAILABLE' }],
            }),
            new Model({ keys: [key(7)], roots: [another] }),
        ],
        312,
        '2027-01-15',
    ).refusing(['UPDATE_AVAILABLE']);
    const json = models.toJson();
    const again = Models.fromJson(utf8(json));
    expect(again.toJson()).toBe(json);
    expect([again.number, again.nextUpdate]).toEqual([312, '2027-01-15']);
    expect(again.models).toHaveLength(2);
    // Each root is written once.
    expect((JSON.parse(json) as { readonly roots: unknown[] }).roots).toHaveLength(2);
});

test('a list is read within its bounds', () => {
    const json = Models.of().toJson();
    const longest = json.padEnd(MOST_CONFIGURATION_BYTES, ' ');
    expect(Models.fromJson(longest).models).toEqual([]);
    expect(thrown(() => Models.fromJson(`${longest} `))).toBe('models');
    const model =
        '{"aaguid":null,"attachments":[],"description":null,"keys":[],"reports":[],"roots":[]}';
    const of = (count: number) =>
        json.replace(
            '"models":[]',
            `"models":[${Array.from({ length: count }, () => model).join(',')}]`,
        );
    expect(Models.fromJson(of(MOST_MODELS)).models).toHaveLength(MOST_MODELS);
    expect(thrown(() => Models.fromJson(of(MOST_MODELS + 1)))).toBe('models');
});

test('a relying party is handed models that are a list of them', () => {
    const party = { id: 'example.org', name: 'Example', origins: ['https://example.org'] };
    const built = (more: object) =>
        thrown(() => RelyingParty.of({ ...party, formats: ['packed'], ...more }));
    expect(built({ models: Models.of([new Model({ roots: [root] })]) })).toBe('taken');
    expect(built({ models: undefined })).toBe('taken');
    expect(built({ models: {} })).toBe('configuration');
    expect(built({ models: Models.of() })).toBe('models');
});
