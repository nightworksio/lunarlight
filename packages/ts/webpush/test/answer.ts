// What this package answers for a vector of `vectors/webpush/`, here and inside workerd, as the
// Rust crate's `tests/vectors.rs` describes it. An ECDSA signature is random, so a token's is
// checked by the key's public half and not compared, and a token whose signature does not hold is
// answered as one whose header is `unverified`.

import { utf8 } from '@nightworksio/lunarlight-shared';
import { base64, fromBase64 } from '@nightworksio/lunarlight-encoding';
import { StoppedClock } from '@nightworksio/lunarlight-clock';
import {
    Compact,
    Subject,
    type Subscription as Keys,
    VAPID_LIFETIME,
    VapidKey,
    fromBase64url,
} from '@nightworksio/lunarlight-crypto';
import { sealPush, verify } from '@nightworksio/lunarlight-crypto-rustcrypto';
import { exposedBody } from '@nightworksio/lunarlight-http';
import { Secret } from '@nightworksio/lunarlight-secret';
import { wholeMilliseconds } from '@nightworksio/lunarlight-units';

import { type Fields, drawing, fields, list, optional, text } from '../../tools/vectors.ts';
import {
    Answer,
    Endpoint,
    Message,
    Sender,
    Subscription,
    Topic,
    URGENCIES,
    type Urgency,
} from '../src/index.ts';

/** What this package answers for `input`, by its kind. */
export async function answer(input: Fields): Promise<unknown> {
    const { kind, ...rest } = input;
    switch (kind) {
        case 'endpoint':
            return endpoint(fields(rest, ['endpoint']));
        case 'topic':
            return Topic.of(text(fields(rest, ['topic'])['topic'])).text();
        case 'subscription':
            return subscription(fields(rest, ['json', 'endpoint', 'p256dh', 'auth', 'known']));
        case 'request':
            return request(rest);
        case 'answer':
            return answered(fields(rest, ['status', 'headers']));
        default:
            throw new TypeError(`no kind of case ${String(kind)}`);
    }
}

function endpoint(input: Fields): unknown {
    const read = Endpoint.of(text(input['endpoint']));
    return { origin: read.origin(), host: read.host(), service: read.service() ?? null };
}

function subscription(input: Fields): unknown {
    const json = optional(input['json']);
    const read =
        json === undefined
            ? Subscription.fromBase64url(
                  text(input['endpoint']),
                  text(input['p256dh']),
                  Secret.named('auth', text(input['auth'])),
              )
            : Subscription.fromJson(json);
    const held = input['known'] === true ? read.known() : read;
    return { endpoint: held.endpoint.expose(), p256dh: held.keys.public.base64url() };
}

async function request(input: Fields): Promise<unknown> {
    // Every field is read before any is made into a value, so one refused first leaves none unread.
    const read = fields(input, [
        'key',
        'subject',
        'now',
        'lifetime',
        'subscription',
        'message',
        'drawn',
    ]);
    const pair = fields(read['key'], ['public', 'private']);
    const to = fields(read['subscription'], ['endpoint', 'p256dh', 'auth']);
    const asked = fields(read['message'], ['payload', 'ttl', 'urgency', 'topic', 'padding']);
    const [point, scalar, contact, now] = [
        pair['public'],
        pair['private'],
        read['subject'],
        read['now'],
    ].map(text);
    const lifetime = read['lifetime'] === undefined ? VAPID_LIFETIME : Number(read['lifetime']);
    const [endpoint, p256dh, auth] = [to['endpoint'], to['p256dh'], to['auth']].map(text);
    const payload = optional(asked['payload']);
    const urgency = optional(asked['urgency']);
    const topic = optional(asked['topic']);
    const padding = asked['padding'] === undefined ? 0 : Number(asked['padding']);
    const drawn = text(read['drawn']);

    const key = VapidKey.fromBase64url(String(point), Secret.named('vapid', String(scalar)));
    const sender = new Sender(
        new StoppedClock(new Date(String(now))),
        key,
        Subject.of(String(contact)),
        {
            lifetime,
            seal: (keys: Keys, plain: Uint8Array, pad: number) =>
                sealPush(keys, plain, pad, drawing(drawn)),
        },
    );
    const subscription = Subscription.fromBase64url(
        String(endpoint),
        String(p256dh),
        Secret.of(String(auth)),
    );
    let message =
        payload === undefined
            ? Message.wake(Number(asked['ttl']))
            : Message.of(fromBase64(payload) ?? new Uint8Array(), Number(asked['ttl']));
    if (urgency !== undefined) {
        message = message.withUrgency(urgencyOf(urgency));
    }
    if (topic !== undefined) {
        message = message.withTopic(Topic.of(topic));
    }
    const pushed = await sender.request(subscription, message.padded(padding));

    let token: unknown = null;
    const headers: (readonly [string, string])[] = [];
    for (const [name, value] of pushed.headers) {
        let shown = value.expose();
        const parts = /^vapid t=([^,]+), k=(.+)$/.exec(shown);
        if (name === 'Authorization' && parts !== null) {
            token = await signed(parts[1] ?? '', key);
            shown = `vapid t=<token>, k=${parts[2] ?? ''}`;
        }
        headers.push([name, shown]);
    }
    const sent = exposedBody(pushed);
    if (sent !== undefined && !(sent instanceof Uint8Array)) {
        throw new TypeError('a push is sent as bytes');
    }
    return {
        method: pushed.method,
        url: pushed.url.expose(),
        headers,
        token,
        body: base64(sent instanceof Uint8Array ? sent : new Uint8Array()),
    };
}

/** The texts `token` signs, where its signature holds by `key`'s public half. */
async function signed(token: string, key: VapidKey): Promise<unknown> {
    const read = Compact.read(token);
    const holds = await verify(
        'EcdsaP256Sha256',
        key.public(),
        utf8(read.signingInput()),
        read.signature(),
    );
    const [header] = read.signingInput().split('.');
    return {
        header: holds ? new TextDecoder().decode(fromBase64url(header ?? '')) : 'unverified',
        claims: new TextDecoder().decode(read.payload()),
    };
}

function answered(input: Fields): unknown {
    const headers = list(input['headers']).map((pair) => {
        const [name, value] = list(pair);
        return [text(name), text(value)] as const;
    });
    const read = Answer.read({ status: Number(input['status']), headers, body: null });
    return {
        answer: read.kind,
        retry_after_ms: read.retryAfter === undefined ? null : wholeMilliseconds(read.retryAfter),
    };
}

function urgencyOf(name: string): Urgency {
    const found = URGENCIES.find((urgency) => urgency === name);
    if (found === undefined) {
        throw new TypeError(`no urgency ${name}`);
    }
    return found;
}
