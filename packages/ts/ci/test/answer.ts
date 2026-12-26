// What this package answers for a vector of `vectors/ci/id-token/` and `vectors/ci/json/`, here and
// inside workerd, as the Rust crate's `tests/vectors.rs` describes it.

import { exposedBody, type HttpRequest, type HttpResponse } from '@nightworksio/lunarlight-http';
import { Limits } from '@nightworksio/lunarlight-json';
import { Secret } from '@nightworksio/lunarlight-secret';

import {
    type Fields,
    fields,
    list,
    mostBytesPlaces,
    number,
    optional,
    placesNamed,
    text,
} from '../../tools/vectors.ts';
import { type Ask, Asking, idToken, inertJson } from '../src/index.ts';

/**
 * The places a refusal names beside its kind: the most bytes read of an answer too long, and what is
 * wrong with the URL to ask.
 */
export function places(error: unknown): Readonly<Record<string, unknown>> {
    return { ...mostBytesPlaces(error), ...placesNamed('fault')(error) };
}

/** What this package answers for `input`, by its kind. */
export function answer(input: Fields): unknown {
    const { kind, ...rest } = input;
    if (kind === 'json') {
        const read = fields(rest, ['text', 'limits']);
        return inertJson(text(read['text']), within(read['limits'])) ?? null;
    }
    if (kind !== 'id-token') {
        throw new TypeError(`no kind of case ${String(kind)}`);
    }
    const read = fields(rest, ['variables', 'github', 'ask', 'answer']);
    const asked = fields(read['ask'] ?? {}, ['audience', 'variable', 'service_connection']);
    const ask: Ask = {
        ...defined('audience', optional(asked['audience'])),
        ...defined('variable', optional(asked['variable'])),
        ...defined('serviceConnection', optional(asked['service_connection'])),
    };
    const found = read['github'] === undefined ? idToken(variables(read), ask) : held(read, ask);
    if (found instanceof Secret) {
        return { held: found.expose() };
    }
    const shown = request(found.request);
    if (read['answer'] === undefined) {
        return { request: shown };
    }
    return {
        request: shown,
        token: found
            .read(response(fields(read['answer'], ['status', 'headers', 'body', 'most_bytes'])))
            .expose(),
    };
}

/** `json`'s limits a `json/` vector sets, and its default ones where it sets none. */
function within(limits: unknown): Limits {
    if (limits === undefined) {
        return new Limits();
    }
    const { bytes, depth } = fields(limits, ['bytes', 'depth']);
    return new Limits(number(bytes), number(depth));
}

/** The job's variables `read` holds. */
function variables(read: Fields): Record<string, string> {
    return Object.fromEntries(
        Object.entries(fields(read['variables'])).map(([name, value]) => [name, text(value)]),
    );
}

/** GitHub's request, of the URL and the request token a caller holds itself. */
function held(read: Fields, ask: Ask): Asking {
    const { url, token } = fields(read['github'], ['url', 'token']);
    return Asking.github(Secret.of(text(url)), Secret.of(text(token)), ask);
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
    const status = answer['status'] as number;
    return body === null
        ? { status, headers, body: null, mostBytes: answer['most_bytes'] as number }
        : { status, headers, body: text(body) };
}
