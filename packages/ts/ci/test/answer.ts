// What this package answers for a vector of `vectors/ci/id-token/`, here and inside workerd, as the
// Rust crate's `tests/vectors.rs` describes it.

import { exposedBody, type HttpRequest, type HttpResponse } from '@nightworksio/lunarlight-http';
import { Secret } from '@nightworksio/lunarlight-secret';

import { type Fields, fields, list, optional, text } from '../../tools/vectors.ts';
import { type Ask, idToken } from '../src/index.ts';

/** What this package answers for `input`, by its kind. */
export function answer(input: Fields): unknown {
    const { kind, ...rest } = input;
    if (kind !== 'id-token') {
        throw new TypeError(`no kind of case ${String(kind)}`);
    }
    const read = fields(rest, ['variables', 'ask', 'answer']);
    const variables = Object.fromEntries(
        Object.entries(fields(read['variables'])).map(([name, value]) => [name, text(value)]),
    );
    const asked = fields(read['ask'] ?? {}, ['audience', 'variable', 'service_connection']);
    const ask: Ask = {
        ...defined('audience', optional(asked['audience'])),
        ...defined('variable', optional(asked['variable'])),
        ...defined('serviceConnection', optional(asked['service_connection'])),
    };
    const found = idToken(variables, ask);
    if (found instanceof Secret) {
        return { held: found.expose() };
    }
    const shown = request(found.request);
    if (read['answer'] === undefined) {
        return { request: shown };
    }
    return {
        request: shown,
        token: found.read(response(fields(read['answer'], ['status', 'headers', 'body']))).expose(),
    };
}

/** `{ name: value }` where `value` is given, and nothing where it is not. */
function defined(name: string, value: string | undefined): Readonly<Record<string, string>> {
    return value === undefined ? {} : { [name]: value };
}

function request(request: HttpRequest): unknown {
    return {
        method: request.method,
        url: request.url.expose(),
        headers: request.headers.map(([name, value]) => `${name}: ${value.expose()}`),
        body: exposedBody(request) ?? null,
    };
}

function response(answer: Fields): HttpResponse {
    const headers = list(answer['headers']).map((pair) => {
        const [name, value] = list(pair);
        return [text(name), text(value)] as const;
    });
    const body = answer['body'];
    return { status: answer['status'] as number, headers, body: body === null ? null : text(body) };
}
