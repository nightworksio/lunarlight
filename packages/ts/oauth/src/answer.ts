// What every answer of an OAuth service is read through: its status, its size, and its body as one
// JSON object, each member once.

import { textOf } from '@nightworksio/lunarlight-bytes';
import { retryAfterOf } from '@nightworksio/lunarlight-http';
import { JsonNumber, JsonObject, Limits, read } from '@nightworksio/lunarlight-json';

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
const MOST_DEPTH = 16;

/** The longest error code a refusal is named by. */
const MOST_CODE = 64;

/**
 * The body of `response`, where it is no refusal and is not too long: `busy` for `429` and `503`,
 * with the wait the service asked for; `refused` for any other status that is no success, named by
 * its error code where the body names one; and `too_large` where the body of a success was dropped
 * or is longer than {@link MOST_ANSWER_BYTES}.
 */
export function body(response: HttpResponse): Uint8Array {
    if (response.status === 429 || response.status === 503) {
        const wait = retryAfterOf(response);
        throw new Failure('busy', {
            status: response.status,
            ...(wait === undefined ? {} : { retryAfter: wait }),
        });
    }
    const read = bytesOf(response);
    const held = read !== null && read.length <= MOST_ANSWER_BYTES ? read : null;
    if (response.status < 200 || response.status >= 300) {
        throw refusal(response.status, held ?? new Uint8Array());
    }
    if (held === null) {
        throw new Failure('too_large');
    }
    return held;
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
    const written = textOf(body);
    if (written === undefined) {
        return undefined;
    }
    try {
        const found = read(written, new Limits().depth(MOST_DEPTH));
        return found instanceof JsonObject ? found : undefined;
    } catch {
        return undefined;
    }
}
