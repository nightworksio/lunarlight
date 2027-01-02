// What the vectors cannot hold of what is read: how an endpoint, a subscription, a message and an
// answer are shown, and the bounds at their edges.
import { utf8 } from '@nightworksio/lunarlight-shared';
import { AgreementPublicKey, KeyError } from '@nightworksio/lunarlight-crypto';
import { Base } from '@nightworksio/lunarlight-http';
import { Secret } from '@nightworksio/lunarlight-secret';
import { inspect } from 'node:util';
import { expect, test, vi } from 'vitest';

import {
    ANSWER_KINDS,
    Answer,
    Endpoint,
    MOST_ENDPOINT_BYTES,
    MOST_SUBSCRIPTION_BYTES,
    MOST_TOPIC_CHARS,
    Message,
    Subscription,
    Topic,
    URGENCIES,
    WebPushError,
} from '../src/index.ts';
import { serviceAt } from '../src/service.ts';

const ENDPOINT = 'https://push.example.net/push/JzLQ3raZJfFBR0aqvOMsLrt54w4rJUsV';
const P256DH =
    'BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4';
const AUTH = 'BTBZMqHH6r4Tts7J_aSIgg';

/** The kind of what `make` throws. */
function refusal(make: () => unknown): string {
    try {
        make();
    } catch (error) {
        return error instanceof WebPushError ? error.kind : String(error);
    }
    return 'read';
}

test('every push service’s endpoint is taken as it was given', () => {
    for (const text of [
        'https://fcm.googleapis.com/fcm/send/dpH5lCsTSSM:APA91bHqjZxM0VImWWqDRN7U0a3AycjUf4O-byuxb_wJsKRaKvV_iKw',
        'https://updates.push.services.mozilla.com/wpush/v2/gAAAAABk',
        'https://web.push.apple.com/QGuQyavXutnMkR-Hb8MEp9Wcp0UxRQRwXEUZXF6fsl0',
        'https://wns2-par02p.notify.windows.com/w/?token=BQYAAAB',
    ]) {
        expect(Endpoint.of(text).expose()).toBe(text);
    }
});

test('its origin and host are written one way', () => {
    const read = Endpoint.of('https://Push.Example.NET:443/push/abc');
    expect([read.origin(), read.host()]).toEqual(['https://push.example.net', 'push.example.net']);
    const port = Endpoint.of('https://push.example.net:8443/push');
    expect([port.origin(), port.host()]).toEqual([
        'https://push.example.net:8443',
        'push.example.net',
    ]);
    const literal = Endpoint.of('https://[2001:db8::1]:8443/push');
    expect([literal.origin(), literal.host()]).toEqual([
        'https://[2001:db8::1]:8443',
        '[2001:db8::1]',
    ]);
    expect(Endpoint.of('https://[2001:db8::1]/push').host()).toBe('[2001:db8::1]');
    // The colons that end a literal are its own as well.
    expect(Endpoint.of('https://[2001:db8::]:8443/push').host()).toBe('[2001:db8::]');
});

test('an endpoint is an https URL with a host and no login or fragment, its bytes counted in UTF-8', () => {
    const longest = `https://push.example.net/${'a'.repeat(MOST_ENDPOINT_BYTES - 25)}`;
    expect(Endpoint.of(longest).expose()).toBe(longest);
    const wide = `https://push.example.net/a${'é'.repeat((MOST_ENDPOINT_BYTES - 26) / 2)}`;
    expect(utf8(wide)).toHaveLength(MOST_ENDPOINT_BYTES);
    expect(refusal(() => Endpoint.of(`${wide}a`))).toBe('endpoint');
    for (const text of [
        `${longest}a`,
        'http://push.example.net/push',
        'https://user:pass@push.example.net/push',
        'https://push.example.net/push#here',
        'https:///push',
        'push.example.net/push',
        '',
    ]) {
        expect(
            refusal(() => Endpoint.of(text)),
            text,
        ).toBe('endpoint');
    }
});

test('it shows its origin and not the path that names the browser', () => {
    const read = Endpoint.of('https://push.example.net/push/s3cr3t');
    expect(JSON.stringify(read)).toBe('{"origin":"https://push.example.net"}');
    expect(inspect(read)).not.toContain('s3cr3t');
    expect(read.url().redacted()).toBe("https://push.example.net[REDACTED:a push endpoint's path]");
    expect(read.url().expose()).toBe('https://push.example.net/push/s3cr3t');
    for (const [text, redacted] of [
        ['https://Push.Example.NET/push/s3cr3t', "[REDACTED:a push endpoint's path]"],
        [
            'https://push.example.net:443/push/s3cr3t',
            "https://push.example.net[REDACTED:a push endpoint's path]",
        ],
    ] as const) {
        expect(Endpoint.of(text).url().expose()).toBe(text);
        expect(Endpoint.of(text).url().redacted()).toBe(redacted);
    }
});

test('each urgency is written as RFC 8030 names it', () => {
    expect(URGENCIES).toEqual(['very-low', 'low', 'normal', 'high']);
});

test('a topic is up to 32 characters of base64url', () => {
    for (const text of ['a', 'Az09-_', 'x'.repeat(MOST_TOPIC_CHARS)]) {
        expect(Topic.of(text).text()).toBe(text);
    }
    for (const text of [
        '',
        'x'.repeat(MOST_TOPIC_CHARS + 1),
        'a b',
        'a+b',
        'a/b',
        'a=',
        'é',
        'a\n',
    ]) {
        expect(
            refusal(() => Topic.of(text)),
            text,
        ).toBe('topic');
    }
});

test('a message is of normal urgency under no topic and not padded', () => {
    const payload = utf8('hello');
    const message = Message.of(payload, 60);
    expect([
        message.payload(),
        message.ttl(),
        message.urgency(),
        message.topic(),
        message.padding(),
    ]).toEqual([payload, 60, 'normal', undefined, 0]);
    const asked = message.withUrgency('high').withTopic(Topic.of('news')).padded(7);
    expect([asked.urgency(), asked.topic()?.text(), asked.padding(), asked.ttl()]).toEqual([
        'high',
        'news',
        7,
        60,
    ]);
    const turned = message.padded(3).withTopic(Topic.of('t')).withUrgency('low');
    expect([turned.padding(), turned.topic()?.text(), turned.urgency()]).toEqual([3, 't', 'low']);
});

test('a wake has no payload, and a message shows its payload by its length', () => {
    expect(Message.wake(30).payload()).toBeUndefined();
    expect(JSON.stringify(Message.wake(30))).toBe(
        '{"payload":null,"ttl":30,"urgency":"normal","topic":null,"padding":0}',
    );
    const shown = Message.of(utf8('s3cr3t'), 60).withTopic(Topic.of('news'));
    expect(JSON.stringify(shown)).toBe(
        '{"payload":6,"ttl":60,"urgency":"normal","topic":"news","padding":0}',
    );
    expect(inspect(shown)).not.toContain('s3cr3t');
});

test('a subscription is its endpoint and its keys, a key written with its padding the same key', () => {
    const read = Subscription.fromBase64url(ENDPOINT, P256DH, Secret.named('auth', AUTH));
    expect([read.endpoint.expose(), read.keys.public.base64url(), read.keys.auth.name()]).toEqual([
        ENDPOINT,
        P256DH,
        'auth',
    ]);
    expect(new Subscription(Endpoint.of(ENDPOINT), read.keys).keys).toBe(read.keys);
    const padded = Subscription.fromBase64url(ENDPOINT, `${P256DH}=`, Secret.of(`${AUTH}==`));
    expect([padded.keys.public.base64url(), padded.keys.auth.name()]).toEqual([P256DH, undefined]);
});

test('an auth secret read from a bound secret keeps the hosts it is bound to', () => {
    const auth = Secret.named('auth', `${AUTH}==`).onlyTo(['push.example.net']);
    const read = Subscription.fromBase64url(ENDPOINT, P256DH, auth);
    expect(read.keys.auth.bound()?.hosts().map(String)).toEqual(['push.example.net']);
    expect(
        Subscription.fromBase64url(ENDPOINT, P256DH, Secret.of(AUTH)).keys.auth.bound(),
    ).toBeUndefined();
});

test('the endpoint is read before the keys, and a key’s refusal is kept', () => {
    expect(
        refusal(() =>
            Subscription.fromBase64url('http://push.example.net/push', 'no key', Secret.of('')),
        ),
    ).toBe('endpoint');
    for (const [p256dh, auth] of [
        ['no key', AUTH],
        [P256DH, 'AAAA'],
    ] as const) {
        try {
            Subscription.fromBase64url(ENDPOINT, p256dh, Secret.named('auth', auth));
            expect.unreachable();
        } catch (error) {
            expect(error).toBeInstanceOf(WebPushError);
            const refused = error as WebPushError;
            expect(refused.kind).toBe('keys');
            expect(refused.key).toBeInstanceOf(KeyError);
            expect(refused.cause).toBe(refused.key);
        }
    }
});

test('what is neither the URL’s refusal nor a key’s is not taken for one', () => {
    const failure = new TypeError('no');
    const fail = (): never => {
        throw failure;
    };
    const url = vi.spyOn(Base, 'endpoint').mockImplementationOnce(fail);
    expect(() => Endpoint.of(ENDPOINT)).toThrow(failure);
    url.mockRestore();
    const key = vi.spyOn(AgreementPublicKey, 'fromBase64url').mockImplementationOnce(fail);
    expect(() => Subscription.fromBase64url(ENDPOINT, P256DH, Secret.of(AUTH))).toThrow(failure);
    key.mockRestore();
});

test('the JSON a browser writes is read, within its bytes and its depth', () => {
    const json = JSON.stringify({
        endpoint: ENDPOINT,
        expirationTime: null,
        keys: { p256dh: P256DH, auth: AUTH },
    });
    const read = Subscription.fromJson(json);
    expect([read.endpoint.expose(), read.keys.auth.name()]).toEqual([ENDPOINT, 'auth']);
    const longest = json + ' '.repeat(MOST_SUBSCRIPTION_BYTES - json.length);
    expect(Subscription.fromJson(longest).endpoint.expose()).toBe(ENDPOINT);
    expect(refusal(() => Subscription.fromJson(`${longest} `))).toBe('subscription');
});

test('JSON that is no subscription is refused', () => {
    const keys = `"keys":{"p256dh":"${P256DH}","auth":"${AUTH}"}`;
    for (const json of [
        'not json',
        '[]',
        '"text"',
        'null',
        '{}',
        `{${keys}}`,
        `{"endpoint":7,${keys}}`,
        `{"endpoint":"${ENDPOINT}"}`,
        `{"endpoint":"${ENDPOINT}","keys":"text"}`,
        `{"endpoint":"${ENDPOINT}","keys":[]}`,
        `{"endpoint":"${ENDPOINT}","keys":{"auth":"${AUTH}"}}`,
        `{"endpoint":"${ENDPOINT}","keys":{"p256dh":"${P256DH}"}}`,
        `{"endpoint":"${ENDPOINT}","keys":{"p256dh":"${P256DH}","auth":12}}`,
        // Only its own members are read, and none it inherits.
        `{"__proto__":{"endpoint":"${ENDPOINT}",${keys}}}`,
        // Of two values under one name, at any depth, another reader may keep the first.
        `{"endpoint":"${ENDPOINT}","endpoint":"${ENDPOINT}",${keys}}`,
        `{"endpoint":"${ENDPOINT}","keys":{"p256dh":"${P256DH}","auth":"${AUTH}","auth":"${AUTH}"}}`,
    ]) {
        expect(
            refusal(() => Subscription.fromJson(json)),
            json,
        ).toBe('subscription');
    }
});

test('it shows neither the endpoint’s path nor the secret', () => {
    const read = Subscription.fromBase64url(ENDPOINT, P256DH, Secret.named('auth', AUTH));
    for (const shown of [JSON.stringify(read), inspect(read, { depth: 10 })]) {
        expect(shown).not.toContain('JzLQ3raZ');
        expect(shown).not.toContain(AUTH);
    }
});

/** The answer to a push of `status`, with `headers`. */
function answered(status: number, headers: readonly (readonly [string, string])[] = []): Answer {
    return Answer.read({ status, headers, body: null });
}

test('a push taken is created, and a subscription that is no more is gone', () => {
    for (const status of [200, 201, 202, 204, 299]) {
        const answer = answered(status, [['Retry-After', '5']]);
        expect([answer.kind, answer.status, answer.retryAfter, answer.isGone()]).toEqual([
            'created',
            status,
            undefined,
            false,
        ]);
    }
    for (const status of [404, 410]) {
        expect([answered(status).kind, answered(status).isGone()]).toEqual(['gone', true]);
    }
});

test('each status a push service answers is read, and a rate limit and a failure say how long to wait', () => {
    const kinds = Object.fromEntries(
        [199, 300, 400, 401, 403, 405, 411, 413, 429, 500, 503].map((status) => [
            status,
            answered(status, [['Retry-After', '9']]).kind,
        ]),
    );
    expect(kinds).toEqual({
        199: 'other',
        300: 'other',
        400: 'other',
        401: 'unauthorized',
        403: 'rate_limited',
        405: 'other',
        411: 'other',
        413: 'too_large',
        429: 'rate_limited',
        500: 'other',
        503: 'other',
    });
    for (const status of [413, 401, 410]) {
        expect(answered(status, [['Retry-After', '9']]).retryAfter).toBeUndefined();
    }
    expect(answered(429, [['retry-after', '30']]).retryAfter).toBe(30_000_000_000n);
    expect(answered(429).retryAfter).toBeUndefined();
    expect(answered(403).kind).toBe('unauthorized');
    expect(answered(503, [['Retry-After', '120']]).retryAfter).toBe(120_000_000_000n);
    expect(answered(503, [['Retry-After', 'soon']]).retryAfter).toBeUndefined();
    expect(ANSWER_KINDS).toEqual([
        'created',
        'gone',
        'too_large',
        'rate_limited',
        'unauthorized',
        'other',
    ]);
});

test('an endpoint says which push service it is at, and a known subscription is at one', () => {
    const cases: [string, string | undefined][] = [
        ['https://fcm.googleapis.com/fcm/send/a', 'fcm'],
        ['https://updates.push.services.mozilla.com/wpush/v2/a', 'mozilla'],
        ['https://wns2-par02p.notify.windows.com/w/?token=a', 'windows'],
        ['https://a.b.notify.windows.com/w/?token=a', 'windows'],
        ['https://web.push.apple.com/a', 'apple'],
        ['https://FCM.googleapis.com:443/fcm/send/a', 'fcm'],
        // A port of its own is no service's, nor is the name a `*.` stands under.
        ['https://fcm.googleapis.com:8443/fcm/send/a', undefined],
        ['https://notify.windows.com/w/?token=a', undefined],
        ['https://evilnotify.windows.com/w/?token=a', undefined],
        ['https://evil.fcm.googleapis.com/fcm/send/a', undefined],
        ['https://fcm.googleapis.com.evil.example/fcm/send/a', undefined],
        [ENDPOINT, undefined],
        ['https://[::1]:8443/push', undefined],
    ];
    for (const [text, service] of cases) {
        expect(Endpoint.of(text).service(), text).toBe(service);
        const at = Subscription.fromBase64url(text, P256DH, Secret.named('auth', AUTH));
        expect(
            refusal(() => at.known()),
            text,
        ).toBe(service === undefined ? 'service' : 'read');
    }
    const known = Subscription.fromBase64url(
        'https://web.push.apple.com/a',
        P256DH,
        Secret.named('auth', AUTH),
    );
    expect(known.known()).toBe(known);
});

test('a name a `*.` stands under is none of its own, even written with its dot', () => {
    expect(serviceAt('.notify.windows.com')).toBeUndefined();
    expect(serviceAt('notify.windows.com')).toBeUndefined();
    expect(serviceAt('a.notify.windows.com')).toBe('windows');
});
