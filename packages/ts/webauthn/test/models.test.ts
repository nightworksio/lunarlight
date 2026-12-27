// The models a relying party takes: each found by what names it, refused for what it was reported
// as, and the list kept and read within its bounds, good until the day its next is due is over.
import { utf8 } from '@nightworksio/lunarlight-bytes';
import { x509 } from '@nightworksio/lunarlight-crypto';
import { expect, test } from 'vitest';

import {
    MODEL_STATUSES,
    MOST_CONFIGURATION_BYTES,
    MOST_MODELS,
    Model,
    Models,
    REFUSED_STATUSES,
    RelyingParty,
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
    expect([model.keys, model.statuses, model.description]).toEqual([[], [], 'A key']);
});

test('models named alike are taken together and refused together', () => {
    const models = Models.of([
        new Model({ aaguid: AAGUID, roots: [root] }),
        new Model({ aaguid: AAGUID, roots: [another] }),
    ]);
    expect(roots(models)).toEqual([root, another]);
    const revoked = new Model({ aaguid: AAGUID, roots: [], statuses: ['REVOKED'] });
    expect(models.refuses(revoked)).toBe(true);
    expect(roots(models.and(revoked))).toBe('model_status');
});

test('a model is refused for what the list refuses and for being revoked', () => {
    expect(Models.of().refused).toEqual(REFUSED_STATUSES);
    for (const status of MODEL_STATUSES) {
        const listed = Models.of([
            new Model({ aaguid: AAGUID, roots: [root], statuses: [status] }),
        ]);
        const kept = (models: Models) => roots(models) !== 'model_status';
        expect(kept(listed), status).toBe(!REFUSED_STATUSES.includes(status));
        // Whatever a relying party refuses, it refuses a model revoked.
        expect(listed.refusing([]).refused).toEqual(['REVOKED']);
        expect(kept(listed.refusing([])), status).toBe(status !== 'REVOKED');
        expect(kept(listed.refusing([status])), status).toBe(false);
    }
});

test('a list is cut to the models a relying party takes', () => {
    const certified = new Model({
        aaguid: AAGUID,
        roots: [root],
        statuses: ['FIDO_CERTIFIED_L2'],
    });
    const models = Models.of([certified, new Model({ keys: [key(7)], roots: [] })]);
    const cut = models.only((model) => model.statuses.includes('FIDO_CERTIFIED_L2'));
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
            new Model({ aaguid: AAGUID, roots: [root, another], statuses: ['UPDATE_AVAILABLE'] }),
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
    const model = '{"aaguid":null,"description":null,"keys":[],"roots":[],"statuses":[]}';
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
