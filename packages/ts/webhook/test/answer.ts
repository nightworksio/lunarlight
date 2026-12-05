import { type Fields, fields, list, optional, text } from '../../tools/vectors.ts';
import { type Scheme, type Verified, once, vendors, verify, verifyToken } from '../src/index.ts';

const KNOWN = [
    'vendor',
    'scheme',
    'headers',
    'body',
    'body_base64',
    'keys',
    'now',
    'method',
    'url',
];

/** What this package answers for the `input` of a vector. */
export async function answer(input: Fields): Promise<unknown> {
    fields(input, [...KNOWN, 'seen', 'openid']);
    const { proof, id } = await (input['openid'] === undefined ? delivered(input) : pushed(input));
    return { proof, id };
}

async function delivered(input: Fields): Promise<Verified> {
    const now = new Date(text(input['now']));
    const [method, url] = [optional(input['method']), optional(input['url'])];
    const verified = await verify(scheme(input), {
        headers: headers(input),
        body: body(input),
        keys: list(input['keys']).map((given) => {
            const { secret, id } = fields(given, ['secret', 'id']);
            return { secret: text(secret), id: optional(id) };
        }),
        now,
        sent: method === undefined || url === undefined ? undefined : { method, url },
    });
    if (input['seen'] === undefined) {
        return verified;
    }
    const seen = list(input['seen']);
    return once(verified, { insert: (id) => Promise.resolve(!seen.includes(id)) }, now);
}

function pushed(input: Fields): Promise<Verified> {
    const { jwks, audience, email } = fields(input['openid'], ['jwks', 'audience', 'email']);
    return verifyToken({
        headers: headers(input),
        now: new Date(text(input['now'])),
        jwks,
        audience: text(audience),
        email: text(email),
    });
}

function headers(input: Fields): [string, string][] {
    return list(input['headers']).map((header) => {
        const [name, value] = list(header);
        return [text(name), text(value)];
    });
}

function body(input: Fields): Uint8Array {
    return input['body_base64'] === undefined
        ? new TextEncoder().encode(text(input['body']))
        : Uint8Array.from(atob(text(input['body_base64'])), (byte) => byte.charCodeAt(0));
}

function scheme(input: Fields): (typeof vendors)[number] | Scheme {
    const vendor = vendors.find((name) => name === input['vendor']);
    if (vendor) {
        return vendor;
    }
    const given = fields(input['scheme'], ['kind', 'header', 'prefix', 'hash', 'encoding']);
    const [kind, header, hash] = [given['kind'], text(given['header']), given['hash']];
    const encoding = given['encoding'];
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
