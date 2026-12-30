// What the tests of more than one part share.
import { utf8 } from '@nightworksio/lunarlight-shared';

import {
    Answered,
    Asked,
    type Body,
    type Exchange,
    type Header,
    Held,
    Sent,
} from '../src/index.ts';

/** A GET of `url`, without headers or a body. */
export function asked(url: string, headers: readonly Header[] = []): Asked {
    return new Asked('GET', url, headers, new Held(new Uint8Array()));
}

/** A response of `status` with `body`, without headers. */
export function answered(status: number, body: string, headers: readonly Header[] = []): Answered {
    return new Answered(status, headers, new Held(utf8(body)));
}

export function exchange(request: Asked, response: Answered): Exchange {
    return { request, answer: response };
}

/** `request` with what `change` says in place of what it held. */
export function askedWith(
    request: Asked,
    change: Partial<{ method: string; url: string; headers: readonly Header[]; body: Body }>,
): Asked {
    return new Asked(
        change.method ?? request.method,
        change.url ?? request.url,
        change.headers ?? request.headers,
        change.body ?? request.body,
    );
}

/** `response` with what `change` says in place of what it held. */
export function answeredWith(
    response: Answered,
    change: Partial<{ status: number; headers: readonly Header[]; body: Body }>,
): Answered {
    return new Answered(
        change.status ?? response.status,
        change.headers ?? response.headers,
        change.body ?? response.body,
    );
}

/** `request` with what `change` says in place of what it held. */
export function sentWith(
    request: Sent,
    change: Partial<{ method: string; url: string; headers: readonly Header[]; body: Uint8Array }>,
): Sent {
    return new Sent(
        change.method ?? request.method,
        change.url ?? request.url,
        change.headers ?? request.headers,
        change.body ?? request.body,
    );
}

/**
 * Everything `value` holds, with what the types keep out of sight exposed, so that two can be
 * compared. A comparison of the objects themselves sees none of their private fields, and calls
 * any two of a type with the same method or status equal.
 */
export function exposed(value: unknown): unknown {
    if (value instanceof Held) {
        return { bytes: value.bytes, scrubbed: value.scrubbed };
    }
    if (value instanceof Asked || value instanceof Sent) {
        const { method, url, headers, body } = value;
        return { method, url, headers, body: exposed(body) };
    }
    if (value instanceof Answered) {
        const { status, headers, body } = value;
        return { status, headers, body: exposed(body) };
    }
    if (Array.isArray(value)) {
        return value.map(exposed);
    }
    if (typeof value !== 'object' || value === null || value instanceof Date) {
        return value;
    }
    if (value instanceof Uint8Array) {
        return value;
    }
    return Object.fromEntries(Object.entries(value).map(([name, held]) => [name, exposed(held)]));
}

/** `lines`, each a header written as `Name: value`. */
export function headers(...lines: string[]): Header[] {
    return lines.map((line) => {
        const at = line.indexOf(': ');
        return [line.slice(0, at), line.slice(at + 2)];
    });
}
