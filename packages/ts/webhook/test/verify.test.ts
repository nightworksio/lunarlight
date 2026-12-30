import { inspect } from 'node:util';

import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { Secret } from '@nightworksio/lunarlight-secret';
import { afterEach, expect, test, vi } from 'vitest';

import { tables } from '../../tools/files.ts';
import { all } from '../src/delivery.ts';
import {
    type Delivery,
    type Kind,
    MOST_SIGNATURES,
    MOST_TOLERANCE,
    type Vendor,
    Refused,
    vendors,
    verify,
} from '../src/index.ts';
import { KINDS, TIMING_NAMES, type Timing } from '../src/refused.ts';

const body = new TextEncoder().encode('{"id":1}');
const now = new Date('2027-01-15T08:00:00Z');
const keys = [{ secret: Secret.of('hunter2') }];
const github = {
    kind: 'body',
    header: 'X-Sig',
    prefix: '',
    hash: 'sha256',
    encoding: 'hex',
} as const;

async function signature(content: Uint8Array<ArrayBuffer>, secret = 'hunter2'): Promise<string> {
    const raw = new TextEncoder().encode(secret);
    const algorithm = { name: 'HMAC', hash: 'SHA-256' };
    const key = await crypto.subtle.importKey('raw', raw, algorithm, false, ['sign']);
    return Buffer.from(await crypto.subtle.sign('HMAC', key, content)).toString('hex');
}

async function delivery(more: Partial<Delivery> = {}): Promise<Delivery> {
    return {
        headers: [['x-sig', await signature(body)]],
        body,
        keys,
        clock: new StoppedClock(now),
        ...more,
    };
}

afterEach(() => {
    vi.restoreAllMocks();
});

test('a delivery is read from the headers a runtime has', async () => {
    const headers = new Headers({ 'x-sig': await signature(body) });
    expect(await verify(github, await delivery({ headers }))).toEqual({
        scheme: 'X-Sig',
        proof: 'signed',
        id: expect.stringMatching(/^X-Sig:[0-9a-f]{64}$/) as string,
        until: null,
        key: null,
        // The SHA-256 of the body.
        digest: '037c9214eef74cc3887f3a4f085b4e17d76280dafd273b0ee160c09c4ba1cfd4',
    });
    const once = headers.entries();
    await expect(verify(github, await delivery({ headers: once }))).resolves.toBeDefined();
});

test('a part of a larger buffer is the body', async () => {
    const buffer = Buffer.concat([Buffer.from('ab'), body, Buffer.from('cd')]);
    const part = buffer.subarray(2, 2 + body.length);
    await expect(verify(github, await delivery({ body: part }))).resolves.toBeDefined();
});

test('a delivery names the key that held, by the id it was given', async () => {
    const keys = [
        { secret: Secret.of('another app'), id: 'app-a' },
        { secret: Secret.of('hunter2'), id: 'app-b' },
    ];
    expect(await verify(github, await delivery({ keys }))).toMatchObject({ key: 'app-b' });
});

test('a body that was parsed is no body, also where an empty one was signed', async () => {
    const headers: [string, string][] = [['x-sig', await signature(new Uint8Array())]];
    for (const parsed of [{ id: 1 }, '{"id":1}', undefined]) {
        const given = await delivery({ headers, body: parsed as unknown as Uint8Array });
        await expect(verify(github, given)).rejects.toThrow('the bytes that were received');
    }
});

test('a body that is not text is not JSON', async () => {
    const given = (json: string) => delivery({ body: Buffer.from(json, 'latin1') });
    await expect(verify('google_ads', await given('{"google_key":"hunter2"}'))).resolves.toEqual({
        scheme: 'google_ads',
        proof: 'presented',
        id: null,
        until: null,
        key: null,
        digest: '16b8d5d0cff3337fbc845309d70e4451403150c6e451fa72c27b12e95ed0eb4f',
    });
    for (const json of [
        '\xef\xbb\xbf{"google_key":"hunter2"}',
        '{"google_key":"hunter2","more":"\xff"}',
    ]) {
        await expect(verify('google_ads', await given(json))).rejects.toMatchObject({
            kind: 'missing',
        });
    }
});

test('one signature is not a list of them', async () => {
    const headers: [string, string][] = [['x-sig', `${await signature(body)},`]];
    await expect(verify(github, await delivery({ headers }))).rejects.toMatchObject({
        kind: 'malformed',
    });
});

test('a key that is not set is no key', async () => {
    const unset = [null, undefined, ''];
    for (const value of unset) {
        const given = await delivery({
            headers: [['x-sig', await signature(body, String(value) || ' ')]],
            keys: [{ secret: Secret.of(value as unknown as string) }],
        });
        await expect(verify(github, given)).rejects.toMatchObject({ kind: 'unusable_key' });
    }
    // What is no `Secret` is no key either: a key that can be printed is not taken as one, though it
    // is the very text the delivery was signed with.
    for (const secret of [...unset, 'hunter2', { expose: 'hunter2' }, {}]) {
        const given = await delivery({ keys: [{ secret }] as unknown as Delivery['keys'] });
        await expect(verify(github, given)).rejects.toMatchObject({ kind: 'unusable_key' });
    }
    await expect(verify(github, await delivery())).resolves.toBeDefined();
});

test('a clock that does not know the time accepts nothing that is signed with one', async () => {
    const at = now.getTime() / 1000;
    const signed = new TextEncoder().encode(`${at}.{"id":1}`);
    const headers: [string, string][] = [['s', `t=${at},v1=${await signature(signed)}`]];
    const scheme = { kind: 'stamped', header: 's' } as const;
    expect(await verify(scheme, await delivery({ headers }))).toMatchObject({
        until: new Date('2027-01-15T08:05:00Z'),
    });
    await expect(
        verify(scheme, await delivery({ headers, clock: new StoppedClock(new Date('soon')) })),
    ).rejects.toMatchObject({ kind: 'outside_tolerance' });
});

test('the clock is read once a signature holds, and only for a signed time', async () => {
    let reads = 0;
    const clock = {
        now: () => {
            reads += 1;
            return now;
        },
    };
    const read = async (scheme: Parameters<typeof verify>[0], headers: [string, string][]) => {
        reads = 0;
        const taken = await verify(scheme, await delivery({ headers, clock })).then(
            () => true,
            () => false,
        );
        return [taken, reads];
    };
    const at = now.getTime() / 1000;
    const signed = await signature(new TextEncoder().encode(`${at}.{"id":1}`));
    const stamped = { kind: 'stamped', header: 's' } as const;
    expect(await read(stamped, [['s', `t=${at},v1=${signed}`]])).toEqual([true, 1]);
    expect(await read(stamped, [['s', `t=${at},v1=${'00'.repeat(32)}`]])).toEqual([false, 0]);
    expect(await read(github, [['x-sig', await signature(body)]])).toEqual([true, 0]);
});

test("a caller's tolerance takes the vendor's place, in whole seconds within the most", async () => {
    const at = now.getTime() / 1000;
    const signed = await signature(new TextEncoder().encode(`${at}.{"id":1}`));
    const headers: [string, string][] = [['s', `t=${at},v1=${signed}`]];
    const stamped = { kind: 'stamped', header: 's' } as const;
    const later = (seconds: number) => new StoppedClock(new Date(now.getTime() + seconds * 1000));
    const until = (seconds: number) => new Date(now.getTime() + seconds * 1000);
    await expect(
        verify(stamped, await delivery({ headers, clock: later(400) })),
    ).rejects.toMatchObject({ kind: 'outside_tolerance', timing: 'expired' });
    for (const [tolerance, kept] of [
        [600, 600],
        [600.9, 600],
        [1e9, MOST_TOLERANCE],
        [2 ** 70, MOST_TOLERANCE],
    ] as const) {
        expect(
            await verify(stamped, await delivery({ headers, clock: later(400), tolerance })),
        ).toMatchObject({ until: until(kept) });
    }
    for (const tolerance of [0, 0.9, -0.5, -5, -(2 ** 70)]) {
        expect(await verify(stamped, await delivery({ headers, tolerance }))).toMatchObject({
            until: until(0),
        });
        await expect(
            verify(stamped, await delivery({ headers, clock: later(1), tolerance })),
        ).rejects.toMatchObject({ kind: 'outside_tolerance' });
    }
    await expect(
        verify(stamped, await delivery({ headers, clock: later(-61), tolerance: 60 })),
    ).rejects.toMatchObject({ kind: 'outside_tolerance', timing: 'issued_ahead' });
    // A scheme that signs no time is the same with any.
    const plain = await delivery({ tolerance: 0, clock: later(1e6) });
    await expect(verify(github, plain)).resolves.toMatchObject({ until: null });
    for (const tolerance of [
        Number.NaN,
        Number.POSITIVE_INFINITY,
        Number.NEGATIVE_INFINITY,
        '600' as unknown as number,
    ]) {
        await expect(verify(stamped, await delivery({ headers, tolerance }))).rejects.toThrow(
            new TypeError('a tolerance is a number of seconds, and this is none'),
        );
    }
});

test("a caller's bound on the signatures refuses a delivery that carries more before any is read", async () => {
    const at = now.getTime() / 1000;
    const signed = await signature(new TextEncoder().encode(`${at}.{"id":1}`));
    const wrong = '00'.repeat(32);
    const stamped = { kind: 'stamped', header: 's' } as const;
    const carrying = (...entries: string[]): [string, string][] => [
        ['s', [`t=${at}`, ...entries].join(',')],
    ];
    const three = carrying(`v1=${wrong}`, `v1=${wrong}`, `v1=${signed}`);
    await expect(verify(stamped, await delivery({ headers: three }))).resolves.toBeDefined();
    await expect(
        verify(stamped, await delivery({ headers: three, mostSignatures: 3 })),
    ).resolves.toBeDefined();
    await expect(
        verify(stamped, await delivery({ headers: three, mostSignatures: 2 })),
    ).rejects.toEqual(new Refused('malformed', 's'));
    // One that is not even a signature counts against the bound before it is decoded.
    const unread = carrying('v1=!', 'v1=!', `v1=${signed}`);
    await expect(
        verify(stamped, await delivery({ headers: unread, mostSignatures: 2 })),
    ).rejects.toEqual(new Refused('malformed', 's'));
    // Those of another version are passed over, and not counted.
    const versions = carrying(`v0=${wrong}`, `v0=${wrong}`, `v1=${signed}`);
    await expect(
        verify(stamped, await delivery({ headers: versions, mostSignatures: 0 })),
    ).resolves.toBeDefined();
    await expect(
        verify(stamped, await delivery({ headers: three, mostSignatures: 0 })),
    ).rejects.toEqual(new Refused('malformed', 's'));
    // Past the most, the bound is the most, and without one the rest are passed over.
    const many = carrying(
        ...Array.from({ length: MOST_SIGNATURES }, () => `v1=${wrong}`),
        `v1=${signed}`,
    );
    await expect(
        verify(stamped, await delivery({ headers: many, mostSignatures: 100 })),
    ).rejects.toEqual(new Refused('malformed', 's'));
    await expect(verify(stamped, await delivery({ headers: many }))).rejects.toMatchObject({
        kind: 'wrong_signature',
    });
    // A bound is taken whole, its fraction dropped, and one below one, however far, as one.
    for (const most of [-1, -(2 ** 70), 0.9, 1.5, 2.9]) {
        await expect(
            verify(stamped, await delivery({ headers: three, mostSignatures: most })),
        ).rejects.toEqual(new Refused('malformed', 's'));
    }
    await expect(
        verify(stamped, await delivery({ headers: three, mostSignatures: 3.9 })),
    ).resolves.toBeDefined();
    await expect(
        verify(stamped, await delivery({ headers: many, mostSignatures: 2 ** 70 })),
    ).rejects.toEqual(new Refused('malformed', 's'));
    for (const most of [
        Number.NaN,
        Number.POSITIVE_INFINITY,
        Number.NEGATIVE_INFINITY,
        '2' as unknown as number,
    ]) {
        await expect(
            verify(stamped, await delivery({ headers: three, mostSignatures: most })),
        ).rejects.toThrow(new TypeError('the most signatures is a number, and this is none'));
    }
});

test('a stamped scheme names its signatures by the label it is given', async () => {
    const at = now.getTime() / 1000;
    const signed = await signature(new TextEncoder().encode(`${at}.{"id":1}`));
    const stamp = (label: string): [string, string][] => [['s', `t=${at},${label}=${signed}`]];
    const labelled = { kind: 'stamped', header: 's', label: 'sha256' } as const;
    await expect(
        verify(labelled, await delivery({ headers: stamp('sha256') })),
    ).resolves.toBeDefined();
    await expect(verify(labelled, await delivery({ headers: stamp('v1') }))).rejects.toMatchObject({
        kind: 'malformed',
    });
    const plain = { kind: 'stamped', header: 's' } as const;
    await expect(verify(plain, await delivery({ headers: stamp('sha256') }))).rejects.toMatchObject(
        {
            kind: 'malformed',
        },
    );
    for (const label of ['', 't', 'v1,v2', 'v1=v2']) {
        await expect(
            verify(
                { kind: 'stamped', header: 's', label },
                await delivery({ headers: stamp(label) }),
            ),
        ).rejects.toMatchObject({ kind: 'malformed' });
    }
});

test('a time is digits, and one that can be named', async () => {
    const at = `${now.getTime() / 1000}.0`;
    const signed = new TextEncoder().encode(`${at}.{"id":1}`);
    const headers: [string, string][] = [['s', `t=${at},v1=${await signature(signed)}`]];
    await expect(
        verify({ kind: 'stamped', header: 's' }, await delivery({ headers })),
    ).rejects.toMatchObject({ kind: 'malformed' });

    const last = 253_402_207_200_999;
    for (const [time, message] of [
        [last, 'no key verifies the delivery'],
        [last + 1, "the delivery's x-hubspot-request-timestamp is not in its form"],
    ] as const) {
        const headers: [string, string][] = [
            ['x-hubspot-signature-v3', 'YWJj'],
            ['x-hubspot-request-timestamp', String(time)],
        ];
        const sent = { method: 'POST', url: 'https://hooks.example.com/' };
        await expect(verify('hubspot', await delivery({ headers, sent }))).rejects.toThrow(message);
    }
});

test('a name that is no vendor verifies nothing', async () => {
    for (const name of ['nobody', 'constructor', '__proto__']) {
        await expect(verify(name as Vendor, await delivery())).rejects.toThrow(
            `${name} is no vendor of the catalogue`,
        );
    }
    expect(vendors).toHaveLength(31);
});

test('the catalogue and the refusals are the Rust crate’s, and say what it says', () => {
    const rust = tables('webhook');
    expect([MOST_TOLERANCE, MOST_SIGNATURES]).toEqual([
        rust['MOST_TOLERANCE'],
        rust['MOST_SIGNATURES'],
    ]);
    const refusals = rust['REFUSALS'] as [Kind, string][];
    expect([...vendors].sort()).toEqual((rust['VENDORS'] as string[]).toSorted());
    expect(KINDS).toEqual(refusals.map(([kind]) => kind));
    const timings = rust['TIMINGS'] as [Timing, string][];
    expect(TIMING_NAMES).toEqual(timings.map(([timing]) => timing));
    for (const [kind, said] of refusals) {
        // The Rust crate's sentence holds `{what}`, or `{reason}` for what a store said, and
        // `{timing}` for the end of the sentence of a time that is not accepted.
        const what = said.includes('{reason}') ? '{reason}' : '{what}';
        for (const [timing, ends] of timings) {
            const refused = new Refused(kind, what, timing);
            expect(refused.message, kind).toBe(said.replace('{timing}', ends));
            expect(refused.timing).toBe(kind === 'outside_tolerance' ? timing : undefined);
        }
    }
    // One given nothing to name names nothing, and a time that is not accepted for no reason given
    // has expired.
    expect(new Refused('missing').message).toBe('the delivery carries no ');
    const expired = new Refused('outside_tolerance');
    expect([expired.message, expired.timing]).toEqual([
        new Refused('outside_tolerance', '', 'expired').message,
        'expired',
    ]);
});

test('fields are sorted by their bytes and not by their units', async () => {
    // U+FF21 comes before U+1F600, whose first unit comes before it.
    const form = new URLSearchParams([
        ['\u{1f600}', 'b'],
        ['Ａ', 'a'],
        ['Ａ', 'a'],
        ['', '?'],
    ]).toString();
    const url = 'https://hooks.example.com/?at=%3A';
    const algorithm = { name: 'HMAC', hash: 'SHA-1' };
    const raw = new TextEncoder().encode('hunter2');
    const key = await crypto.subtle.importKey('raw', raw, algorithm, false, ['sign']);
    const content = new TextEncoder().encode(`${url}?Ａa\u{1f600}b`);
    const signed = Buffer.from(await crypto.subtle.sign('HMAC', key, content)).toString('base64');
    const given = {
        headers: [['x-twilio-signature', signed]] as [string, string][],
        sent: { method: 'POST', url },
        body: new TextEncoder().encode(form),
    };
    await expect(verify('twilio', await delivery(given))).resolves.toMatchObject({
        proof: 'signed',
    });
    // A question mark in front is part of the first name.
    const marked = new TextEncoder().encode(`?${form}`);
    await expect(
        verify('twilio', await delivery({ ...given, body: marked })),
    ).rejects.toMatchObject({ kind: 'wrong_signature' });
});

test('a key that a runtime refuses does not keep another from being tried', async () => {
    const pair = await crypto.subtle.generateKey('Ed25519', true, ['sign', 'verify']);
    const hex = (bytes: ArrayBuffer) => Buffer.from(bytes).toString('hex');
    const secret = hex(await crypto.subtle.exportKey('raw', pair.publicKey));
    const time = String(now.getTime() / 1000);
    const content = new TextEncoder().encode(`${time}{"id":1}`);
    const headers: [string, string][] = [
        ['x-signature-ed25519', hex(await crypto.subtle.sign('Ed25519', pair.privateKey, content))],
        ['x-signature-timestamp', time],
    ];
    const given = await delivery({
        headers,
        keys: [{ secret: Secret.of('ab'.repeat(32)) }, { secret: Secret.of(secret) }],
    });
    vi.spyOn(crypto.subtle, 'importKey').mockRejectedValueOnce(new Error('no key'));
    await expect(verify('discord', given)).resolves.toMatchObject({ proof: 'signed' });
});

test.each([
    '0000000000000000000000000000000000000000000000000000000000000000',
    '0100000000000000000000000000000000000000000000000000000000000080',
    'ecffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff',
    'edffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f',
    'ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff7f',
    '26e8958fc2b227b045c3f489f2ef98f0d5dfac05d3c63339b13802886d53fc85',
    'c7176a703d4dd84fba3c0b760d10670f2a2053fa2c39ccc64ec7fd7792ac037a',
])('%s is a key for more than one message, and is not tried', async (secret) => {
    const tried = vi.spyOn(crypto.subtle, 'verify').mockResolvedValue(true);
    const given = {
        headers: [
            ['x-signature-ed25519', 'ab'.repeat(64)],
            ['x-signature-timestamp', String(now.getTime() / 1000)],
        ] as [string, string][],
    };
    const refused = verify(
        'discord',
        await delivery({ ...given, keys: [{ secret: Secret.of(secret) }] }),
    );
    await expect(refused).rejects.toMatchObject({ kind: 'wrong_signature' });
    expect(tried).not.toHaveBeenCalled();
    const other = `${secret.slice(0, 30)}a5${secret.slice(32)}`;
    await expect(
        verify('discord', await delivery({ ...given, keys: [{ secret: Secret.of(other) }] })),
    ).resolves.toBeDefined();
});

test('no key can be taken out again', async () => {
    const imported = vi.spyOn(crypto.subtle, 'importKey');
    const headers: [string, string][] = [
        ['x-sig', 'ab'],
        ['x-signature-ed25519', 'ab'.repeat(64)],
        ['x-signature-timestamp', '1'],
    ];
    const given = await delivery({ headers, keys: [{ secret: Secret.of('ab'.repeat(32)) }] });
    imported.mockClear();
    await expect(verify(github, given)).rejects.toThrow('no key verifies the delivery');
    await expect(verify('discord', given)).rejects.toThrow(/^no key verifies the delivery$/);
    expect(imported.mock.calls.map(([, , , extractable]) => extractable)).toEqual([false, false]);
});

test('a refusal shows nothing that was presented', async () => {
    const given = await delivery({ headers: [['x-sig', 'hunter3']] });
    const refused: unknown = await verify(github, given).catch((error: unknown) => error);
    expect(refused).toBeInstanceOf(Refused);
    expect(String(refused)).toBe("Refused: the delivery's X-Sig is not in its form");
    for (const shown of [inspect(refused, { showHidden: true }), JSON.stringify(refused)]) {
        expect(shown).toContain('malformed');
        expect(shown).not.toContain('hunter');
    }
});

test('Forgejo and Gitea are refused by the header that was read', async () => {
    const sent = (headers: [string, string][]) =>
        verify('forgejo_gitea', { headers, body, keys, clock: new StoppedClock(now) });
    await expect(sent([['X-Hub-Signature-256', 'sha256=00']])).rejects.toThrow(
        new Refused('missing', 'x-forgejo-signature or x-gitea-signature'),
    );
    await expect(sent([['X-Gitea-Signature', 'z']])).rejects.toThrow(
        new Refused('malformed', 'x-gitea-signature'),
    );
    const both: [string, string][] = [
        ['X-Forgejo-Signature', 'z'],
        ['X-Gitea-Signature', '00'],
    ];
    await expect(sent(both)).rejects.toThrow(new Refused('malformed', 'x-forgejo-signature'));
    for (const header of ['X-Forgejo-Signature', 'X-Gitea-Signature']) {
        const verified = await sent([[header, await signature(body)]]);
        expect(verified.id).toMatch(/^forgejo_gitea:[0-9a-f]{64}$/);
    }
});

test('a header is named in any case of ASCII, and only of ASCII', () => {
    const headers: [string, string][] = [
        ['X-Hub-Signature', 'a'],
        ['x-hub-signature', 'b'],
        ['\u212a-Signature', 'c'],
    ];
    expect(all(headers, 'x-HUB-signature')).toEqual(['a', 'b']);
    // A Kelvin sign is no `k`, which JavaScript's own case would make it.
    expect(all(headers, 'k-signature')).toEqual([]);
});

test('what a refusal says keeps the words of a store private', () => {
    const said = (refused: Refused) => JSON.stringify(refused.said);
    expect(said(new Refused('missing', 'x-signature'))).toBe(
        '{"id":"webhook.refused.missing","arguments":{"what":"x-signature"}}',
    );
    expect(said(new Refused('outside_tolerance', undefined, 'not_yet'))).toBe(
        '{"id":"webhook.refused.outside_tolerance","arguments":' +
            '{"timing":{"id":"webhook.timing.not_yet","arguments":{}}}}',
    );
    expect(said(new Refused('unkept', 'no route to 10.0.0.7'))).toBe(
        '{"id":"webhook.refused.unkept","arguments":' +
            '{"reason":{"id":"webhook.seen.failed","arguments":{"reason":null}}}}',
    );
});
