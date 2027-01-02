// What the vectors cannot hold of a push: the order things are checked in, the ports that refuse,
// and that a sender never shows its private key.
import { utf8 } from '@nightworksio/lunarlight-shared';
import { StoppedClock } from '@nightworksio/lunarlight-clock';
import {
    Compact,
    CryptoError,
    MOST_PUSH_BYTES,
    Subject,
    type Subscription as Keys,
    VAPID_MOST_LIFETIME,
    VapidKey,
} from '@nightworksio/lunarlight-crypto';
import { sealPush, verify } from '@nightworksio/lunarlight-crypto-rustcrypto';
import type { HttpRequest } from '@nightworksio/lunarlight-http';
import { Secret } from '@nightworksio/lunarlight-secret';
import { inspect } from 'node:util';
import { expect, test } from 'vitest';

import { drawing } from '../../tools/vectors.ts';
import {
    MOST_ANSWER_BYTES,
    MOST_TTL,
    Message,
    type Options,
    Sender,
    Subscription,
    Topic,
    WebPushError,
} from '../src/index.ts';
import { fromBase64url } from '@nightworksio/lunarlight-encoding';

const ENDPOINT = 'https://push.example.net/push/JzLQ3raZJfFBR0aqvOMsLrt54w4rJUsV';
/** RFC 8291's section 5: the receiver's key and secret, the message, what was drawn, and the body. */
const P256DH =
    'BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4';
const AUTH = 'BTBZMqHH6r4Tts7J_aSIgg';
const PLAIN = utf8('When I grow up, I want to be a watermelon');
const DRAWN =
    'c9f58f89813e9f8e872e71f42aa64e1757c9254dcc62b72ddc010bb4043ea11c0c6bfaadad67958803092d454676f397';
const BODY =
    'DGv6ra1nlYgDCS1FRnbzlwAAEABBBP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A_yl95bQpu6cVPTpK4Mqgkf1CXztLVBSt2Ks3oZwbuwXPXLWyouBWLVWGNWQexSgSxsj_Qulcy4a-fN';
/** RFC 7515 A.3's key, as the pair of base64url texts. */
const POINT =
    'BH_Nzidw9sRdQYPL7m_bS3tYBzM1e-nvE7rPbjx70VRFx_FEzRu9m36HLN_tue659LNpXW6pCyStikYjKIWI5a0';
const SCALAR = 'jpsQnnGQmL-YBIffH1136cspYG6-0iY7X1fCE9-E9LI';
/** RFC 8292's time less 12 hours, in seconds. */
const NOW = 1_453_480_568;

const to = (endpoint = ENDPOINT): Subscription =>
    Subscription.fromBase64url(endpoint, P256DH, Secret.of(AUTH));

function sender(options: Options = {}, point = POINT): Sender {
    return new Sender(
        new StoppedClock(new Date(NOW * 1000)),
        VapidKey.fromBase64url(point, Secret.named('vapid', SCALAR)),
        Subject.of('mailto:push@example.com'),
        options,
    );
}

/** The sender that seals as RFC 8291 drew, and signs as the package does. */
function rfc8291(): Sender {
    const drawn = drawing(DRAWN);
    return sender({ seal: (keys: Keys, plain, padding) => sealPush(keys, plain, padding, drawn) });
}

const names = (request: HttpRequest): string[] => request.headers.map(([name]) => name);
const header = (request: HttpRequest, name: string): string | undefined =>
    request.headers.find(([held]) => held === name)?.[1].expose();

/** The kind of what `writing` throws. */
async function refusal(writing: Promise<unknown>): Promise<WebPushError> {
    try {
        await writing;
    } catch (error) {
        if (error instanceof WebPushError) {
            return error;
        }
        throw error;
    }
    throw new Error('it was written');
}

test('the message of RFC 8291 is pushed whole', async () => {
    const request = await rfc8291().request(to(), Message.of(PLAIN, 10));
    expect([request.method, request.url.expose(), request.mostBytes]).toEqual([
        'POST',
        ENDPOINT,
        MOST_ANSWER_BYTES,
    ]);
    expect(names(request)).toEqual([
        'TTL',
        'Urgency',
        'Content-Encoding',
        'Content-Type',
        'Authorization',
    ]);
    expect(
        ['TTL', 'Urgency', 'Content-Encoding', 'Content-Type'].map((name) => header(request, name)),
    ).toEqual(['10', 'normal', 'aes128gcm', 'application/octet-stream']);
    expect(request.body).toEqual(fromBase64url(BODY));
});

test('the authorization names the push service and holds by the key', async () => {
    const pushing = rfc8291();
    const request = await pushing.request(to(), Message.of(PLAIN, 10));
    const [, token, named] =
        /^vapid t=([^,]+), k=(.+)$/.exec(header(request, 'Authorization') ?? '') ?? [];
    expect(named).toBe(POINT);
    const read = Compact.read(token ?? '');
    expect(new TextDecoder().decode(read.payload())).toBe(
        '{"aud":"https://push.example.net","exp":1453523768,"sub":"mailto:push@example.com"}',
    );
    expect(
        await verify(
            'EcdsaP256Sha256',
            pushing.key().public(),
            utf8(read.signingInput()),
            read.signature(),
        ),
    ).toBe(true);
    expect(inspect(request, { depth: 10 })).not.toContain(token);
    expect(JSON.stringify(request)).not.toContain(token);
});

test('a topic and an urgency are named, and a TTL is sent in whole seconds', async () => {
    const message = Message.of(PLAIN, 600.9).withUrgency('high').withTopic(Topic.of('upd'));
    const request = await rfc8291().request(to(), message);
    expect(names(request)).toEqual([
        'TTL',
        'Urgency',
        'Topic',
        'Content-Encoding',
        'Content-Type',
        'Authorization',
    ]);
    expect(['TTL', 'Urgency', 'Topic'].map((name) => header(request, name))).toEqual([
        '600',
        'high',
        'upd',
    ]);
});

test('a wake carries no body and says no coding', async () => {
    let sealed = false;
    const waking = sender({
        seal: () => {
            sealed = true;
            return Promise.resolve(new Uint8Array());
        },
    });
    const request = await waking.request(to(), Message.wake(43_200).padded(Number.MAX_VALUE));
    expect(names(request)).toEqual(['TTL', 'Urgency', 'Authorization']);
    expect([request.body, sealed]).toEqual([undefined, false]);
});

test('what the caller asks is checked before anything is sealed or signed', async () => {
    const failing = sender({ seal: () => Promise.reject(new CryptoError('unsealable')) });
    const kind = async (message: Message): Promise<string> =>
        (await refusal(failing.request(to(), message))).kind;
    const day = 86_400;
    const longest = new Uint8Array(MOST_PUSH_BYTES);
    expect(await kind(Message.wake(MOST_TTL + 1))).toBe('ttl');
    expect(await kind(Message.wake(-1))).toBe('ttl');
    expect(await kind(Message.wake(Number.NaN))).toBe('ttl');
    expect(await kind(Message.wake(Number.POSITIVE_INFINITY))).toBe('ttl');
    expect(await kind(Message.of(new Uint8Array(MOST_PUSH_BYTES + 1), day))).toBe('too_long');
    expect(await kind(Message.of(longest.subarray(1), day).padded(2))).toBe('too_long');
    expect(await kind(Message.of(utf8('a'), day).padded(Number.MAX_SAFE_INTEGER + 1))).toBe(
        'too_long',
    );
    expect(await kind(Message.of(utf8('a'), day).padded(-1))).toBe('too_long');
    expect(await kind(Message.of(utf8('a'), day).padded(0.5))).toBe('too_long');
    // Only the sealer refuses what is left.
    expect(await kind(Message.of(longest, day))).toBe('sealing');
    expect(await kind(Message.of(longest.subarray(1), MOST_TTL + 0.5).padded(1))).toBe('sealing');
    expect(await kind(Message.of(utf8('a'), 0))).toBe('sealing');
});

test('a token lasts from a second to a day, counted from the clock', async () => {
    const lasting = async (seconds: number): Promise<string> => {
        try {
            await sender().lasting(seconds).request(to(), Message.wake(60));
            return 'written';
        } catch (error) {
            return error instanceof WebPushError ? error.kind : String(error);
        }
    };
    expect(await lasting(1)).toBe('written');
    expect(await lasting(VAPID_MOST_LIFETIME)).toBe('written');
    expect(await lasting(0)).toBe('lifetime');
    expect(await lasting(VAPID_MOST_LIFETIME + 1)).toBe('lifetime');
    const request = await sender().lasting(60).request(to(), Message.wake(1));
    const [, token] = /^vapid t=([^,]+),/.exec(header(request, 'Authorization') ?? '') ?? [];
    expect(new TextDecoder().decode(Compact.read(token ?? '').payload())).toContain(
        `"exp":${NOW + 60},`,
    );
});

test('an origin longer than a token names is no endpoint', async () => {
    const far = to(`https://${'a'.repeat(600)}.example/push`);
    expect((await refusal(sender().request(far, Message.wake(1)))).kind).toBe('endpoint');
});

test('a port that refuses is named with its reason, and what is no refusal is thrown as it is', async () => {
    const refused = new CryptoError('refused');
    const sealing = await refusal(
        sender({ seal: () => Promise.reject(refused) }).request(to(), Message.of(PLAIN, 1)),
    );
    expect([sealing.kind, sealing.crypto, sealing.cause]).toEqual(['sealing', refused, refused]);
    const signing = await refusal(
        sender({ sign: () => Promise.reject(refused) }).request(to(), Message.of(PLAIN, 1)),
    );
    expect([signing.kind, signing.crypto]).toEqual(['signing', refused]);
    const broken = new RangeError('broken');
    await expect(
        sender({ seal: () => Promise.reject(broken) }).request(to(), Message.of(PLAIN, 1)),
    ).rejects.toBe(broken);
    await expect(
        sender({ sign: () => Promise.reject(broken) }).request(to(), Message.wake(1)),
    ).rejects.toBe(broken);
});

test('a clock that reads no time is thrown as it is, as no refusal of the push', async () => {
    const lost = new Sender(
        { now: () => new Date(Number.NaN) },
        VapidKey.fromBase64url(POINT, Secret.named('vapid', SCALAR)),
        Subject.of('mailto:push@example.com'),
    );
    await expect(lost.request(to(), Message.wake(1))).rejects.toThrow(RangeError);
});

test('a key whose halves differ is refused when it signs, naming its secret', async () => {
    const error = await refusal(sender({}, P256DH).request(to(), Message.wake(1)));
    expect([error.kind, error.crypto?.secretName]).toEqual(['signing', 'vapid']);
});

test('a source of bytes that gives none is refused as sealing', async () => {
    const dry = sender({
        seal: (keys: Keys, plain, padding) =>
            sealPush(keys, plain, padding, () => {
                throw new RangeError('no bytes');
            }),
    });
    expect((await refusal(dry.request(to(), Message.of(utf8('a'), 1)))).kind).toBe('sealing');
});

test('a sender shows its key’s public half and never its private one', () => {
    const pushing = rfc8291();
    expect(pushing.key().applicationServerKey()).toBe(POINT);
    expect(JSON.stringify(pushing)).toBe(
        `{"key":"${POINT}","contact":"mailto:push@example.com","lifetime":43200}`,
    );
    for (const shown of [JSON.stringify(pushing), inspect(pushing, { depth: 10 })]) {
        expect(shown).not.toContain(SCALAR);
    }
});
