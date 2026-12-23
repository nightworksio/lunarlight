// What this package answers for a vector of `vectors/http/bound/`: a request that carries secrets
// bound to hosts, held to them at its own URL and at the URL a redirect leads to, as the Rust
// crate's `tests/vectors.rs` describes them.

import { Bound, Secret, SecretText } from '@nightworksio/lunarlight-secret';

import { type Fields, fields, list, text } from '../../tools/vectors.ts';
import {
    Authorization,
    Credential,
    type HttpRequest,
    httpRequest,
    misdirected,
    misdirectedTo,
    sealedFrom,
    unsendable,
    withHeader,
} from '../src/index.ts';

/** The secret of the value `value` that `held` describes: its name, its hosts and whether they take plain `http`. */
function secretOf(held: Fields, value: string): Secret {
    const { name, hosts, plain } = held;
    const secret = new Secret(value, name === null ? undefined : text(name));
    if (hosts === null) {
        return secret;
    }
    const bound = Bound.of(list(hosts).map(text));
    return secret.boundTo(plain === true ? bound.overPlain() : bound);
}

/** The `Authorization` of the user `user` with the password `password`. */
function basic(password: Secret): SecretText {
    const written = Authorization.basicHeader('user', password);
    if (written === undefined) {
        throw new TypeError('the vector’s value is no password of basic credentials');
    }
    return written;
}

/** `text` with each of `secrets` after it, the first after `first` and each other after `next`. */
function withEach(
    text: SecretText,
    secrets: readonly Secret[],
    first: string,
    next: string,
): SecretText {
    return secrets.reduce(
        (written, secret, at) => written.and(at === 0 ? first : next).andSecret(secret),
        text,
    );
}

/**
 * The request of a case: its URL with each secret held `in` its `query` after it, then each secret
 * in a header in the order given, and a body sealed from the secrets held in it.
 */
function requestOf(url: string, value: string, carried: readonly Fields[]): HttpRequest {
    const held = (place: string): Secret[] =>
        carried.filter((one) => one['in'] === place).map((one) => secretOf(one, value));
    let request = httpRequest({
        method: 'GET',
        url: withEach(SecretText.of(url), held('query'), '?key=', '&key='),
    });
    for (const one of carried) {
        const secret = secretOf(one, value);
        switch (one['in']) {
            case 'bearer':
                request = withHeader(
                    request,
                    'Authorization',
                    Credential.of(secret).under('Bearer'),
                );
                break;
            case 'header':
                request = withHeader(request, 'X-Api-Key', SecretText.of(secret));
                break;
            case 'basic':
                request = withHeader(request, 'Authorization', basic(secret));
                break;
            case 'query':
            case 'body':
                break;
            default:
                throw new TypeError(
                    `${JSON.stringify(one['in'])} is no place a vector’s secret is held in`,
                );
        }
    }
    const sealed = held('body');
    return sealed.length === 0
        ? request
        : sealedFrom(request, withEach(SecretText.empty(), sealed, 'key=', '&key='));
}

/** The answer to a vector below `bound/`. */
export function bound(input: Fields): unknown {
    const given = fields(input, ['case', 'url', 'to', 'value', 'carried']);
    const value = text(given['value']);
    const carried = list(given['carried']).map((one) =>
        fields(one, ['name', 'hosts', 'plain', 'in']),
    );
    const request = requestOf(text(given['url']), value, carried);
    const refused =
        given['to'] === undefined
            ? misdirected(request)
            : misdirectedTo(request, SecretText.of(text(given['to'])));
    const refusal = unsendable(request);
    const shown = [
        JSON.stringify(request),
        JSON.stringify(Object.entries(request)),
        JSON.stringify(structuredClone(request)),
        JSON.stringify([refused, refusal]),
        `${refused?.toString() ?? ''} ${refusal?.message ?? ''} ${refusal?.stack ?? ''}`,
    ];
    return {
        refused:
            refused === undefined
                ? null
                : {
                      kind: refused.kind,
                      secret: refused.secretName ?? null,
                      host: refused.host ?? null,
                  },
        unsendable: refusal?.kind ?? null,
        printed: shown.some((one) => one.includes(value)),
    };
}
