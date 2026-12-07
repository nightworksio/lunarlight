import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { Secret } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import {
    BOUNDS,
    COVERED,
    Ids,
    Inbox,
    MOST_DIGEST,
    Owned,
    PublicKey,
    Request,
    answered,
    outbox,
    rules,
    signingJwk,
} from '../src/index.ts';

// The Ed25519 key of RFC 8037, as a JWK and as an actor publishes it.
const JWK = JSON.stringify({
    kty: 'OKP',
    crv: 'Ed25519',
    d: 'nWGxne_9WmC6hEr0kuwsxERJxWl7MmkZcDusAxyuf2A',
    x: '11qYAYKxCrfVS_7TyWQHOg7hcvPapiMlrwIaaPcHURo',
});
const PEM =
    '-----BEGIN PUBLIC KEY-----\nMCowBQYDK2VwAyEA11qYAYKxCrfVS/7TyWQHOg7hcvPapiMlrwIaaPcHURo=\n-----END PUBLIC KEY-----\n';
const KEY = 'https://social.example/users/ana#main-key';
const ACTOR = 'https://social.example/users/ana';
const NOW = new Date('2027-01-15T08:00:00Z');
const clock = new StoppedClock(NOW);
const FOLLOW = JSON.stringify({
    '@context': 'https://www.w3.org/ns/activitystreams',
    id: `${ACTOR}#follows/1`,
    type: 'Follow',
    actor: ACTOR,
    object: 'https://inbox.example/users/bo',
});

async function delivered(body = FOLLOW, keyId = KEY): Promise<Request> {
    const request = outbox.delivery('https://inbox.example/inbox', body, new Ids(), 'tester/1.0');
    return outbox.sign(request, keyId, await signingJwk(Secret.of(JWK)), clock);
}

function received(request: Request): {
    method: string;
    path: string;
    headers: [string, string][];
    body: Uint8Array;
} {
    return {
        method: request.method,
        path: '/inbox',
        headers: [
            ['Host', 'inbox.example'],
            ...request.headers.map(([name, value]) => [name, value] as [string, string]),
        ],
        body: request.body,
    };
}

const owned = new Owned(KEY, ACTOR, PublicKey.fromPem(PEM));

test('a delivery signed by the outbox is taken by the inbox as its sender’s', async () => {
    const inbox = new Inbox('inbox.example');
    const signed = await inbox.check(received(await delivered()), clock);
    expect(signed.keyId()).toBe(KEY);
    expect(signed.presented.covered).toEqual([...COVERED, 'digest', 'content-type']);
    const verified = await signed.verify(owned, rules());
    expect([verified.actor, verified.activity.kind]).toEqual([ACTOR, 'Follow']);
    expect(inbox.host()).toBe('inbox.example');
    expect(MOST_DIGEST).toBe(1024);
    expect(BOUNDS).toEqual({ most: 8192, covered: 16 });
});

test('an inbox demands what it is told, within the window it is told', async () => {
    const delivery = received(await delivered());
    const inbox = new Inbox('inbox.example');
    await expect(
        inbox.covering(['(Request-Target)', 'Host', 'Date', 'Accept']).check(delivery, clock),
    ).rejects.toMatchObject({
        kind: 'uncovered',
    });
    const later = new StoppedClock(new Date(NOW.getTime() + 600_000));
    await expect(inbox.check(delivery, later)).rejects.toMatchObject({ kind: 'stale' });
    await expect(inbox.within(-900_000).check(delivery, later)).resolves.toBeDefined();
    await expect(
        inbox.bounded({ most: 64, covered: 16 }).check(delivery, clock),
    ).rejects.toMatchObject({
        kind: 'too_long',
    });
    await expect(new Inbox('other.example').check(delivery, clock)).rejects.toMatchObject({
        kind: 'misdirected',
    });
    const hostless = { ...delivery, headers: delivery.headers.filter(([name]) => name !== 'Host') };
    await expect(inbox.covering(['date']).check(hostless, clock)).rejects.toMatchObject({
        kind: 'missing',
    });
    const hmac = {
        ...delivery,
        headers: delivery.headers.map(([name, value]): [string, string] => [
            name,
            name === 'Signature' ? value.replace('hs2019', 'hmac-sha256') : value,
        ]),
    };
    await expect(inbox.check(hmac, clock)).rejects.toMatchObject({ kind: 'algorithm' });
});

test('a delivery is verified only with the key it names, of the algorithm it names, for its own actor', async () => {
    const inbox = new Inbox('inbox.example');
    const signed = await inbox.check(received(await delivered()), clock);
    await expect(
        signed.verify(new Owned(`${ACTOR}#other`, ACTOR, owned.key), rules()),
    ).rejects.toMatchObject({
        kind: 'misnamed',
    });
    await expect(
        signed.verify(new Owned(KEY, 'https://social.example/users/bo', owned.key), rules()),
    ).rejects.toMatchObject({
        kind: 'impersonated',
    });
    const renamed = received(await delivered());
    const named = {
        ...renamed,
        headers: renamed.headers.map(([name, value]): [string, string] => [
            name,
            name === 'Signature' ? value.replace('hs2019', 'rsa-sha256') : value,
        ]),
    };
    const misnamed = await inbox.check(named, clock);
    await expect(misnamed.verify(owned, rules())).rejects.toMatchObject({ kind: 'algorithm' });
    const elsewhere = await inbox.check(
        received(await delivered(FOLLOW.replace(`${ACTOR}#follows/1`, 'https://other.example/1'))),
        clock,
    );
    await expect(elsewhere.verify(owned, rules())).rejects.toMatchObject({ kind: 'impersonated' });
    const unsigned = received(await delivered());
    const forged = {
        ...unsigned,
        headers: unsigned.headers.map(([name, value]): [string, string] => [
            name,
            name === 'Signature' ? value.replace(/signature="./, 'signature="A') : value,
        ]),
    };
    const checked = await inbox.check(forged, clock).catch(() => undefined);
    if (checked !== undefined) {
        await expect(checked.verify(owned, rules())).rejects.toMatchObject({ kind: 'forged' });
    }
    expect(signed.fetch(rules(), 'tester/1.0').url).toBe(ACTOR);
});

test('a fetch is signed with no digest, and a request that names no id is not signed', async () => {
    const key = await signingJwk(Secret.of(JWK));
    const get = new Request('GET', 'https://social.example:8443/users/bo', [], new Uint8Array(), 1);
    const signed = await outbox.sign(get, KEY, key, clock);
    expect(signed.header('digest')).toBeUndefined();
    expect(signed.header('signature')).toContain('headers="(request-target) host date"');
    const untyped = new Request('POST', 'https://social.example/inbox', [], new Uint8Array([1]), 1);
    expect((await outbox.sign(untyped, KEY, key, clock)).header('signature')).toContain(
        'headers="(request-target) host date digest"',
    );
    const other = await outbox.sign(
        new Request('POST', 'foo://Social.Example:8443/in/../inbox', [], new Uint8Array([1]), 1),
        KEY,
        key,
        clock,
    );
    expect(other.header('signature')).toContain('headers="(request-target) host date digest"');
    expect(other.url).toBe('foo://Social.Example:8443/in/../inbox');
    for (const url of ['mailto:ana@social.example', 'not a url', 'foo:///inbox']) {
        await expect(
            outbox.sign(new Request('POST', url, [], new Uint8Array(), 1), KEY, key, clock),
        ).rejects.toMatchObject({
            kind: 'bad_id',
        });
    }
    expect(() => outbox.delivery('http://inbox.example/inbox', '{}', new Ids(), 'a')).toThrow(
        expect.objectContaining({ kind: 'bad_id' }),
    );
    expect(outbox.MOST_ANSWER).toBe(65_536);
});

test('an inbox’s answer says whether to deliver again, and after how long', () => {
    const answer = (status: number, headers: [string, string][] = []): outbox.Outcome =>
        outbox.outcome({ status, headers, body: new Uint8Array() });
    expect(answer(202)).toEqual({ kind: 'delivered' });
    expect(answer(410)).toEqual({ kind: 'gone' });
    expect(answer(599)).toEqual({ kind: 'later', after: undefined });
    expect(answer(404)).toEqual({ kind: 'refused', status: 404 });
    expect(answer(429, [['Retry-After', '1'.repeat(65)]])).toEqual({
        kind: 'later',
        after: undefined,
    });
    expect(answer(429, [['Retry-After', '1'.repeat(25)]])).toEqual({
        kind: 'later',
        after: undefined,
    });
    expect(answer(429, [['Retry-After', '1'.repeat(19)]])).toEqual({
        kind: 'later',
        after: Number('1'.repeat(19)),
    });
});

test('a document is taken from an answer only where it succeeded as ActivityPub JSON, whole', () => {
    const typed: [string, string][] = [['Content-Type', 'application/activity+json']];
    const body = new Uint8Array([123, 125]);
    expect(answered({ status: 200, headers: typed, body })).toEqual(body);
    expect(() => answered({ status: 410, headers: typed, body })).toThrow(
        expect.objectContaining({
            kind: 'status',
            status: 410,
            message: expect.stringContaining('(410)') as unknown,
        }),
    );
    expect(() => answered({ status: 200, headers: [], body })).toThrow(
        expect.objectContaining({ kind: 'not_activity_json' }),
    );
    expect(() => answered({ status: 200, headers: typed, body: null })).toThrow(
        expect.objectContaining({ kind: 'too_large' }),
    );
    const request = new Request(
        'GET',
        'https://a.example/',
        [
            ['Accept', 'x'],
            ['accept', 'y'],
        ],
        body,
        1,
    );
    expect(request.replacing('ACCEPT', 'z').headers).toEqual([['ACCEPT', 'z']]);
});
