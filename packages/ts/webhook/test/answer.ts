import { StoppedClock } from '@nightworksio/lunarlight-clock';
import { Secret } from '@nightworksio/lunarlight-secret';

import { presented as checked } from '../../openid/test/answer.ts';

import {
    type Fields,
    type Places,
    fields,
    list,
    optional,
    placesNamed,
    text,
} from '../../tools/vectors.ts';
import {
    type Scheme,
    type Verified,
    botFrameworkEndorsement,
    once,
    sign,
    vendors,
    verifiedToken,
    verify,
    verifyBotFramework,
    verifyToken,
} from '../src/index.ts';

const KNOWN = [
    'vendor',
    'scheme',
    'headers',
    'body',
    'body_base64',
    'keys',
    'now',
    'tolerance',
    'most_signatures',
    'method',
    'url',
];

/** The places a refusal names beside its kind: which time is not accepted. */
export const places: Places = placesNamed('timing');

/** What this package answers for the `input` of a vector. */
export async function answer(input: Fields): Promise<unknown> {
    fields(input, [...KNOWN, 'seen', 'openid', 'id_token', 'bot_framework', 'endorsement', 'sign']);
    if (input['sign'] !== undefined) {
        return signed(input['sign']);
    }
    if (input['endorsement'] !== undefined) {
        return endorsement(input['endorsement']);
    }
    const answered =
        input['id_token'] !== undefined
            ? presented(input)
            : input['bot_framework'] !== undefined
              ? framed(input)
              : input['openid'] === undefined
                ? delivered(input)
                : pushed(input);
    const { proof, id, key, digest } = await answered;
    return { proof, id, key, digest };
}

/** The headers that sign the delivery a vector of `sign/` describes. */
function signed(given: unknown): Promise<unknown> {
    const delivery = fields(given, [
        'vendor',
        'scheme',
        'key',
        'body',
        'body_base64',
        'at',
        'id',
        'method',
        'url',
    ]);
    const { secret, id } = fields(delivery['key'], ['secret', 'id']);
    const [method, url] = [optional(delivery['method']), optional(delivery['url'])];
    return sign(
        scheme(delivery),
        { secret: Secret.of(text(secret)), id: optional(id) },
        {
            body: body(delivery),
            at: new Date(text(delivery['at'])),
            id: optional(delivery['id']),
            sent: method === undefined || url === undefined ? undefined : { method, url },
        },
    );
}

/**
 * The ID token an input presents, held to the rules it states and checked by openid as a vector of
 * `vectors/openid/` is, and then the delivery it is taken once as.
 */
async function presented(input: Fields): Promise<Verified> {
    const given = fields(input['id_token'], [
        'token',
        'jwks',
        'issuers',
        'audiences',
        'profile',
        'leeway',
        'lifetime',
        'screen',
    ]);
    const now = new Date(text(input['now']));
    return seenOnce(input, verifiedToken(await checked(given, now)), now);
}

/** The token the Bot Framework sent with a delivery, held to its cloud's rules for the bot. */
async function framed(input: Fields): Promise<Verified> {
    const given = fields(input['bot_framework'], ['cloud', 'app_id', 'channel', 'jwks']);
    const now = new Date(text(input['now']));
    const cloud = optional(given['cloud']);
    const checked = await verifyBotFramework({
        headers: headers(input),
        clock: new StoppedClock(now),
        jwks: given['jwks'],
        channel: text(given['channel']),
        appId: text(given['app_id']),
        cloud: cloud === undefined ? undefined : (cloud as 'public' | 'us_government'),
    });
    return seenOnce(input, verifiedToken(checked), now);
}

/** The ids of the keys of a set endorsed for a channel, and of those passed over. */
function endorsement(given: unknown): unknown {
    const { jwks, channel } = fields(given, ['jwks', 'channel']);
    const sorted = botFrameworkEndorsement(jwks, text(channel));
    return { endorsed: sorted.endorsed, passed_over: sorted.passedOver };
}

/** `verified`, asked to be new where the input lists what was seen. */
function seenOnce(input: Fields, verified: Verified, now: Date): Promise<Verified> | Verified {
    if (input['seen'] === undefined) {
        return verified;
    }
    const seen = list(input['seen']);
    return once(verified, { insert: (id) => Promise.resolve(!seen.includes(id)) }, now);
}

async function delivered(input: Fields): Promise<Verified> {
    const now = new Date(text(input['now']));
    const [method, url] = [optional(input['method']), optional(input['url'])];
    const verified = await verify(scheme(input), {
        headers: headers(input),
        body: body(input),
        keys: list(input['keys']).map((given) => {
            const { secret, id } = fields(given, ['secret', 'id']);
            return { secret: Secret.of(text(secret)), id: optional(id) };
        }),
        clock: new StoppedClock(now),
        sent: method === undefined || url === undefined ? undefined : { method, url },
        tolerance: numberOf(input['tolerance']),
        mostSignatures: numberOf(input['most_signatures']),
    });
    return seenOnce(input, verified, now);
}

function pushed(input: Fields): Promise<Verified> {
    const { jwks, audience, email } = fields(input['openid'], ['jwks', 'audience', 'email']);
    return verifyToken({
        headers: headers(input),
        clock: new StoppedClock(new Date(text(input['now']))),
        jwks,
        audience: text(audience),
        email: text(email),
    });
}

export function headers(input: Fields): [string, string][] {
    return list(input['headers']).map((header) => {
        const [name, value] = list(header);
        return [text(name), text(value)];
    });
}

export function body(input: Fields): Uint8Array {
    return input['body_base64'] === undefined
        ? new TextEncoder().encode(text(input['body']))
        : Uint8Array.from(atob(text(input['body_base64'])), (byte) => byte.charCodeAt(0));
}

export function scheme(input: Fields): (typeof vendors)[number] | Scheme {
    const vendor = vendors.find((name) => name === input['vendor']);
    if (vendor) {
        return vendor;
    }
    const given = fields(input['scheme'], [
        'kind',
        'header',
        'prefix',
        'hash',
        'encoding',
        'label',
    ]);
    const [kind, header, hash] = [given['kind'], text(given['header']), given['hash']];
    const encoding = given['encoding'];
    if (kind === 'stamped' && given['label'] !== undefined) {
        return { kind, header, label: text(given['label']) };
    }
    if (kind === 'stamped' || kind === 'token') {
        return { kind, header };
    }
    if (
        kind === 'body' &&
        (hash === 'sha1' || hash === 'sha256') &&
        (encoding === 'hex' || encoding === 'base64')
    ) {
        return { kind, header, prefix: text(given['prefix']), hash, encoding };
    }
    throw new TypeError(`${JSON.stringify(given)} is no scheme`);
}

/** The number `value` is, or nothing where it is absent. */
function numberOf(value: unknown): number | undefined {
    if (value !== undefined && typeof value !== 'number') {
        throw new TypeError(`${JSON.stringify(value)} is no number`);
    }
    return value;
}
