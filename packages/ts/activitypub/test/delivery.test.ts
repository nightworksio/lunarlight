import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { type HttpRequest, exposedBody, headerIn } from '@nightworksio/lunarlight-http';
import { Secret, SecretText } from '@nightworksio/lunarlight-secret';
import { expect, test } from 'vitest';

import {
    BOUNDS,
    COVERED,
    Ids,
    Inbox,
    MOST_DIGEST,
    Owned,
    Presented,
    PublicKey,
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

async function delivered(body = FOLLOW, keyId = KEY): Promise<HttpRequest> {
    const request = outbox.delivery('https://inbox.example/inbox', body, new Ids(), 'tester/1.0');
    return outbox.sign(request, keyId, await signingJwk(Secret.of(JWK)), clock);
}

function received(request: HttpRequest): {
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
            ...request.headers.map(([name, value]) => [name, value.expose()] as [string, string]),
        ],
        body: bytesOf(exposedBody(request)),
    };
}

/** A request's body as the bytes it is sent as: a text as its UTF-8, bytes as they are. */
function bytesOf(body: string | Uint8Array | undefined): Uint8Array {
    return typeof body === 'string' ? new TextEncoder().encode(body) : (body ?? new Uint8Array());
}

const owned = new Owned(KEY, ACTOR, PublicKey.fromPem(PEM));

/** A request of `method` to `url` with no headers, sending `body`, reading one byte of the answer. */
function asked(method: string, url: string, body?: string): HttpRequest {
    return { method, url: SecretText.of(url), headers: [], body, mostBytes: 1 };
}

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
    expect(signed.fetch(rules(), 'tester/1.0').url.expose()).toBe(ACTOR);
});

test('a key of a kind no delivery is signed with is refused before its id is written', async () => {
    const key = { ...(await signingJwk(Secret.of(JWK))), kind: 'ml_dsa_65' } as const;
    const post = asked('POST', 'https://social.example/inbox', FOLLOW);
    await expect(outbox.sign(post, '', key, clock)).rejects.toMatchObject({ kind: 'algorithm' });
    // A request that names no id is refused before its key.
    await expect(outbox.sign(asked('POST', 'not a url'), KEY, key, clock)).rejects.toMatchObject({
        kind: 'bad_id',
    });
});

test('a fetch is signed with no digest, and a request that names no id is not signed', async () => {
    const key = await signingJwk(Secret.of(JWK));
    const get = asked('GET', 'https://social.example:8443/users/bo');
    const signed = await outbox.sign(get, KEY, key, clock);
    expect(headerIn(signed, 'digest')?.expose()).toBeUndefined();
    expect(headerIn(signed, 'signature')?.expose()).toContain(
        'headers="(request-target) host date"',
    );
    const untyped = asked('POST', 'https://social.example/inbox', '\x01');
    expect(headerIn(await outbox.sign(untyped, KEY, key, clock), 'signature')?.expose()).toContain(
        'headers="(request-target) host date digest"',
    );
    const other = await outbox.sign(
        asked('POST', 'foo://Social.Example:8443/in/../inbox', '\x01'),
        KEY,
        key,
        clock,
    );
    expect(headerIn(other, 'signature')?.expose()).toContain(
        'headers="(request-target) host date digest"',
    );
    expect(other.url.expose()).toBe('foo://Social.Example:8443/in/../inbox');
    for (const url of ['mailto:ana@social.example', 'not a url', 'foo:///inbox']) {
        await expect(outbox.sign(asked('POST', url), KEY, key, clock)).rejects.toMatchObject({
            kind: 'bad_id',
        });
    }
    expect(() => outbox.delivery('http://inbox.example/inbox', '{}', new Ids(), 'a')).toThrow(
        expect.objectContaining({ kind: 'bad_id' }),
    );
    const bytes = new Uint8Array([0x7b, 0xff, 0x7d]);
    expect(outbox.delivery('https://inbox.example/inbox', bytes, new Ids(), 'a').body).toBe(
        '{\uFFFD}',
    );
    expect(outbox.MOST_ANSWER_BYTES).toBe(65_536);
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
        after: BigInt('1'.repeat(19)) * 1_000_000_000n,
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
    const unquoted: [string, string][] = [
        ['Content-Type', 'application/ld+json; profile=https://www.w3.org/ns/activitystreams'],
    ];
    expect(() => answered({ status: 200, headers: unquoted, body })).toThrow(
        expect.objectContaining({ kind: 'not_activity_json' }),
    );
    expect(answered({ status: 200, headers: unquoted, body }, rules({ media: 'lenient' }))).toEqual(
        body,
    );
});

/** Why `run` throws, or `ok`. */
function why(run: () => unknown): string {
    try {
        run();
        return 'ok';
    } catch (error) {
        return (error as { kind: string }).kind;
    }
}

/** The signature the one `Signature` header `value` writes. */
const presented = (value: string): Presented => Presented.find([['Signature', value]], BOUNDS);

test('a Signature header is read only where it is a list of parameters, once, in its form', () => {
    const signed = 'keyId="k",signature="AQ=="';
    expect(why(() => Presented.find([], BOUNDS))).toBe('unsigned');
    expect(
        why(() =>
            Presented.find(
                [
                    ['Signature', signed],
                    ['Signature', signed],
                ],
                BOUNDS,
            ),
        ),
    ).toBe('malformed');
    for (const [wrong, kind] of [
        ['', 'malformed'],
        ['keyId', 'malformed'],
        ['key-id="k",signature="AQ=="', 'malformed'],
        ['keyId="k",keyId="l",signature="AQ=="', 'malformed'],
        ['keyId="k', 'malformed'],
        ['keyId=,signature="AQ=="', 'malformed'],
        ['keyId=k"l,signature="AQ=="', 'malformed'],
        ['keyId="k" x', 'malformed'],
        ['keyId="k"', 'malformed'],
        [`${signed},algorithm="rsa-sha512"`, 'algorithm'],
        [`${signed},created=1.2.3`, 'malformed'],
        [`${signed},created=x`, 'malformed'],
        [`${signed},created=.5`, 'malformed'],
        [`${signed},created=99999999999999`, 'malformed'],
        [`${signed},created=253402207201`, 'malformed'],
        [`${signed},headers="${'a '.repeat(17)}"`, 'too_many'],
        [`${signed},headers=""`, 'nothing'],
        [`${signed},headers="(foo)"`, 'component'],
        [`${signed},headers="a/b"`, 'malformed'],
    ] as const) {
        expect(
            why(() => presented(wrong)),
            wrong,
        ).toBe(kind);
    }
    const stamped = presented(' keyId=k, signature="AQ==" ,created=1700000000.5 ');
    expect([stamped.keyId, stamped.covered]).toEqual(['k', ['(created)']]);
    expect(presented(signed).covered).toEqual(['date']);
    // The last second a moment is held to is a time, and the one after it is none.
    expect(presented(`${signed},created=253402207200`).keyId).toBe('k');
});

test('a signature meets what is demanded only when it was made, and until it expires', () => {
    const target = {
        method: 'POST',
        target: 'https://a.example/inbox',
        headers: [] as [string, string][],
    };
    const timed = presented(
        'keyId="k",signature="AQ==",created=100,expires=200,headers="(created) (expires)"',
    );
    const meets = (one: Presented, now: number, request = target): string =>
        why(() => {
            one.meets([], 0, Infinity, request, now);
        });
    expect(meets(timed, 50_000)).toBe('early');
    expect(meets(timed, 300_000)).toBe('expired');
    expect(meets(timed, 150_000)).toBe('ok');
    expect(timed.signingString(target)).toBe('(created): 100\n(expires): 200');
    expect(meets(presented('keyId="k",signature="AQ==",headers="host"'), 0)).toBe('undated');
    const dated = presented('keyId="k",signature="AQ=="');
    const on = (date: string): typeof target => ({ ...target, headers: [['Date', date]] });
    const at = Date.UTC(2027, 0, 15, 8);
    expect(meets(dated, at)).toBe('missing');
    expect(meets(dated, at, on('nonsense'))).toBe('malformed');
    expect(meets(dated, at, on('Fri, 15 Jan 2027 08:00:00 GMT'))).toBe('ok');
});

test('a signing string is made only of what is there, on one line, for a target it can name', () => {
    const target = {
        method: 'POST',
        target: 'https://a.example',
        headers: [] as [string, string][],
    };
    const string = (value: string, request = target): string =>
        presented(`keyId="k",signature="AQ==",${value}`).signingString(request);
    expect(why(() => string('algorithm="rsa-sha256",created=1,headers="(created)"'))).toBe(
        'legacy',
    );
    expect(why(() => string('headers="(expires)"'))).toBe('missing');
    expect(string('headers="(request-target)"')).toBe('(request-target): post /');
    expect(why(() => string('headers="(request-target)"', { ...target, target: 'inbox' }))).toBe(
        'target',
    );
    const valued = (value: string): string =>
        string('headers="x-a"', { ...target, headers: [['X-A', value]] });
    expect(valued('a \r\n\t b')).toBe('x-a: a b');
    expect(why(() => valued('a\nb'))).toBe('broken');
    expect(why(() => valued('a\rb'))).toBe('broken');
    expect(
        why(() => new Presented('k', undefined, [], new Uint8Array([1])).signingString(target)),
    ).toBe('nothing');
});

test('a delivery with no body is checked with no digest', async () => {
    const get = asked('GET', 'https://inbox.example/inbox');
    const signed = await outbox.sign(get, KEY, await signingJwk(Secret.of(JWK)), clock);
    const checked = await new Inbox('inbox.example').check(received(signed), clock);
    expect(checked.presented.covered).toEqual([...COVERED]);
});

test('a digest is read within its bounds and in its form', async () => {
    const delivery = received(await delivered());
    const inbox = new Inbox('inbox.example');
    const digested = (name: string, value: string): Promise<unknown> =>
        inbox.check(
            {
                ...delivery,
                headers: [...delivery.headers.filter(([held]) => held !== name), [name, value]],
            },
            clock,
        );
    await expect(digested('Digest', 'x'.repeat(1025))).rejects.toMatchObject({
        kind: 'digest_too_long',
    });
    await expect(digested('Digest', 'SHA-256')).rejects.toMatchObject({
        kind: 'digest_malformed',
    });
    await expect(digested('Content-Digest', 'sha-256=abc')).rejects.toMatchObject({
        kind: 'digest_malformed',
    });
});

test('a signature by an ECDSA key is checked where it names the algorithm, and only for that key', async () => {
    const pair = await crypto.subtle.generateKey({ name: 'ECDSA', namedCurve: 'P-256' }, true, [
        'sign',
        'verify',
    ]);
    const jwk = await crypto.subtle.exportKey('jwk', pair.privateKey);
    const spki = new Uint8Array(await crypto.subtle.exportKey('spki', pair.publicKey));
    const pem = `-----BEGIN PUBLIC KEY-----\n${btoa(String.fromCharCode(...spki))}\n-----END PUBLIC KEY-----\n`;
    const request = outbox.delivery('https://inbox.example/inbox', FOLLOW, new Ids(), 'tester/1.0');
    const renamed = (sent: HttpRequest): ReturnType<typeof received> => {
        const delivery = received(sent);
        return {
            ...delivery,
            headers: delivery.headers.map(([name, value]): [string, string] => [
                name,
                name === 'Signature' ? value.replace('hs2019', 'ecdsa-sha256') : value,
            ]),
        };
    };
    const inbox = new Inbox('inbox.example');
    const ec = await outbox.sign(
        request,
        KEY,
        await signingJwk(Secret.of(JSON.stringify(jwk))),
        clock,
    );
    const signed = await inbox.check(renamed(ec), clock);
    const verified = await signed.verify(new Owned(KEY, ACTOR, PublicKey.fromPem(pem)), rules());
    expect(verified.actor).toBe(ACTOR);
    const ed = await inbox.check(renamed(await delivered()), clock);
    await expect(ed.verify(owned, rules())).rejects.toMatchObject({ kind: 'algorithm' });
});
