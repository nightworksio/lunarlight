// What every answer of an OAuth service is read through: its status, its size, and its body as one
// JSON object, each member once.

import { retryAfterOf } from '@nightworksio/lunarlight-http';
import { JsonNumber, JsonObject, Limits, parseObject } from '@nightworksio/lunarlight-json';

import { Failure } from './failure.ts';
import { type HttpResponse, bytesOf } from './http.ts';

/**
 * The most bytes of a token endpoint's or a provider's answer that are read. A token answer is a
 * few kilobytes, an ID token and a refresh token in it included, and a provider's metadata less;
 * this leaves room for a large one and bounds what a hostile one makes this read.
 */
export const MOST_ANSWER_BYTES = 65_536;

/**
 * How deep an answer may nest. A token answer and a provider's metadata are flat objects of
 * strings, numbers and lists; a member a service adds, such as RFC 9396's `authorization_details`,
 * nests a few levels more.
 */
export const MOST_DEPTH = 16;

/** The longest error code a refusal is named by. */
export const MOST_CODE = 64;

/**
 * The body of `response`, where it is no refusal and is not too long: `rate_limited` for `429` and
 * `busy` for `503`, with the wait the service asked for; `refused` for any other status that is no
 * success, named by its error code where the body names one; and `too_large` where the body of a
 * success was dropped or is longer than {@link MOST_ANSWER_BYTES}, naming the least of the two
 * limits, the one that held.
 */
export function body(response: HttpResponse): Uint8Array {
    return bodyWithin(response, MOST_ANSWER_BYTES);
}

/**
 * The body of `response` as {@link body} answers it, of at most `most` bytes: for an answer that is
 * longer than a token's, as a set of keys may be.
 */
export function bodyWithin(response: HttpResponse, most: number): Uint8Array {
    const failed = failure(response);
    if (failed !== undefined) {
        throw failed;
    }
    const held = within(response, most);
    if (held === null) {
        throw new Failure('too_large', { mostBytes: Math.min(response.mostBytes ?? most, most) });
    }
    return held;
}

/**
 * Why `response` is no success, where it is none: `rate_limited` for `429` and `busy` for `503`,
 * with the wait the service asked for, and `refused` for any other status outside `2xx`, named by
 * its error code where the body names one.
 */
export function failure(response: HttpResponse): Failure | undefined {
    if (response.status === 429 || response.status === 503) {
        const wait = retryAfterOf(response);
        return new Failure(response.status === 429 ? 'rate_limited' : 'busy', {
            status: response.status,
            ...(wait === undefined ? {} : { retryAfter: wait }),
        });
    }
    if (response.status < 200 || response.status >= 300) {
        return refusal(response.status, readable(response));
    }
    return undefined;
}

/**
 * The body of `response` as far as it is read: empty where it was dropped or is longer than
 * {@link MOST_ANSWER_BYTES}, which is read as no JSON.
 */
export function readable(response: HttpResponse): Uint8Array {
    return within(response, MOST_ANSWER_BYTES) ?? new Uint8Array();
}

/** The body of `response`, where it was kept and is no longer than `most` bytes. */
function within(response: HttpResponse, most: number): Uint8Array | null {
    const read = bytesOf(response);
    return read !== null && read.length <= most ? read : null;
}

/**
 * Why a success read as `status` gives no token or code where `root` holds none: a refusal, where
 * it names an error, as some services answer one with `200`; `tokenless` where it names none; and
 * `malformed`, thrown, where its `error` is there and is no string.
 */
export function missing(root: JsonObject, status: number): Failure {
    const code = text(root, 'error');
    if (code === undefined) {
        return new Failure('tokenless');
    }
    return new Failure('refused', { status, ...(isCode(code) ? { code } : {}) });
}

/**
 * The refusal `body` answered with `status` names: its error code, where it is a short word of
 * lower-case letters and `_`, and the first of the `error_codes` some services add. Its
 * description is never read: it is free text, and may repeat what it was sent.
 */
function refusal(status: number, body: Uint8Array): Failure {
    const root = objectOf(body);
    const code = root?.member('error');
    const codes = root?.member('error_codes');
    const first: unknown = Array.isArray(codes) ? codes[0] : undefined;
    const number = first instanceof JsonNumber ? count(first.written) : undefined;
    return new Failure('refused', {
        status,
        ...(typeof code === 'string' && isCode(code) ? { code } : {}),
        ...(number === undefined ? {} : { number }),
    });
}

/** Whether `code` names a refusal the way OAuth names one. */
export function isCode(code: string): boolean {
    return code.length <= MOST_CODE && /^[a-z_]+$/.test(code);
}

/**
 * `body`, read as one JSON object in which no member is named twice, or `malformed` where it is
 * not UTF-8, not JSON, deeper than is read, no object, or names a member twice. A member named
 * twice is read as the first by some readers and the last by others, so an answer that has one
 * means two things.
 */
export function object(body: Uint8Array): JsonObject {
    const root = objectOf(body);
    if (root === undefined) {
        throw new Failure('malformed');
    }
    return root;
}

/** The text of the member `name` of `root`, where it has one: `malformed` where it is no string. */
export function text(root: JsonObject, name: string): string | undefined {
    const value = root.member(name);
    if (value !== undefined && typeof value !== 'string') {
        throw new Failure('malformed');
    }
    return value;
}

/**
 * The texts of the list `name` of `root`, where it has one: `malformed` where it is no list, or an
 * item is no string.
 */
export function strings(root: JsonObject, name: string): readonly string[] | undefined {
    const list = root.member(name);
    if (list === undefined) {
        return undefined;
    }
    if (!Array.isArray(list) || !list.every((item) => typeof item === 'string')) {
        throw new Failure('malformed');
    }
    return list;
}

/**
 * The member `name` of `root` as a count of whole seconds, where it has one: none for a negative
 * count, and one past the largest number held exactly is that; or `malformed` where it is there and
 * is no whole number. A number written as a string of digits is read too, as some services write
 * it so.
 */
export function seconds(root: JsonObject, name: string): number | undefined {
    const value = root.member(name);
    if (value === undefined) {
        return undefined;
    }
    let written: string;
    if (value instanceof JsonNumber) {
        written = value.written;
    } else if (typeof value === 'string' && !value.startsWith('-')) {
        written = value;
    } else {
        throw new Failure('malformed');
    }
    const digits = written.replace(/^-/, '');
    if (!/^\d+$/.test(digits)) {
        throw new Failure('malformed');
    }
    return digits === written ? (count(digits) ?? Number.MAX_SAFE_INTEGER) : 0;
}

/**
 * The whole number `digits` writes, in decimal digits alone, or nothing where it writes none or one
 * past the largest a number holds exactly.
 */
export function count(digits: string): number | undefined {
    const value = /^\d+$/.test(digits) ? Number(digits) : undefined;
    return value !== undefined && value <= Number.MAX_SAFE_INTEGER ? value : undefined;
}

/**
 * `body` as one JSON object, or nothing where it is not one: every refusal of the strict reader,
 * a member named twice among them, makes an answer `malformed` alike.
 */
function objectOf(body: Uint8Array): JsonObject | undefined {
    try {
        // An object, which `parseObject` reads alone, is read as a `JsonObject`.
        return parseObject(body, new Limits().depth(MOST_DEPTH)).value() as JsonObject;
    } catch {
        return undefined;
    }
}
