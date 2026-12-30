// What this package answers for a vector of the parts of `vectors/ci/` it carries (`cases.ts`),
// here and inside workerd, as the Rust crate's `tests/vectors.rs` describes it.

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
import {
    type Ask,
    Asking,
    type Level,
    LogLine,
    annotation,
    continuing,
    idToken,
    inert,
    inertJson,
    inline,
    masks,
    output,
    summary,
} from '../src/index.ts';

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
    const log = written(String(kind), rest);
    if (log !== undefined) {
        return log;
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

/** What is written to a log, an output or a summary for a case of `kind`, where it is one. */
function written(kind: string, input: Fields): unknown {
    switch (kind) {
        case 'annotation':
            return annotated(input);
        case 'mask':
            return masks(new Secret(text(fields(input, ['secret'])['secret']))).map((mask) =>
                mask.expose(),
            );
        case 'output': {
            const read = fields(input, ['name', 'value', 'delimiter']);
            return output(text(read['name']), text(read['value']), text(read['delimiter']));
        }
        case 'inert':
            return inert(text(fields(input, ['text'])['text']));
        case 'continuing': {
            const read = fields(input, ['line', 'text']);
            return continuing(text(read['line']), text(read['text']));
        }
        case 'log': {
            const line = new LogLine();
            return list(fields(input, ['writes'])['writes']).map((write) => {
                const [said, ended] = list(write);
                return line.written(text(said), ended === true);
            });
        }
        case 'inline':
            return inline(text(fields(input, ['text'])['text']));
        case 'summary':
            return summarised(input);
        default:
            return undefined;
    }
}

/** The annotation an `annotation/` vector describes. */
function annotated(input: Fields): string {
    const read = fields(input, [
        'level',
        'message',
        'title',
        'file',
        'line',
        'end_line',
        'column',
        'end_column',
    ]);
    const counted = (name: string): Readonly<Record<string, number>> =>
        read[name] === undefined ? {} : { [camel(name)]: number(read[name]) };
    return annotation(text(read['level']) as Level, text(read['message']), {
        ...defined('title', optional(read['title'])),
        ...defined('file', optional(read['file'])),
        ...counted('line'),
        ...counted('end_line'),
        ...counted('column'),
        ...counted('end_column'),
    });
}

/** `name`, written in `snake_case`, in `camelCase`. */
function camel(name: string): string {
    return name.replace(/_([a-z])/g, (_, letter: string) => letter.toUpperCase());
}

/** The summary a `summary/` vector describes, its line of what was left out filled in. */
function summarised(input: Fields): string {
    const read = fields(input, ['head', 'sections', 'within', 'left_out']);
    const template = text(read['left_out']);
    return summary(
        text(read['head']),
        list(read['sections']).map(text),
        ({ limit, left, total }) =>
            template
                .replaceAll('{limit}', String(limit))
                .replaceAll('{left}', String(left))
                .replaceAll('{total}', String(total)),
        read['within'] === undefined ? undefined : number(read['within']),
    );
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
