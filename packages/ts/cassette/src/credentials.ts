// The headers that carry credentials, and what of their value is one.
//
// A list of this package's own, beside the keys of the redactor: the leak gate asks it, and what is
// to find a fault in the scrubbing cannot have the same one.
import { lower, trimmedWhite } from '@nightworksio/lunarlight-bytes';

import { REDACTED, alone } from './marker.ts';
import { bytesIn } from './text.ts';

/** Headers whose value is a credential. */
export const HEADERS: ReadonlySet<string> = new Set([
    'api-key',
    'apikey',
    'authorization',
    'cookie',
    'private-token',
    'proxy-authorization',
    'set-cookie',
    'x-access-token',
    'x-amz-security-token',
    'x-api-key',
    'x-auth-token',
    'x-goog-api-key',
    'x-vault-token',
]);

/**
 * How long a credential is, in bytes, that nobody said was a secret, before it is looked for
 * elsewhere. A cookie may say `nl`, and that is in every other word.
 */
export const TELLING = 16;

/** Whether the header `name` carries a credential. */
export function carries(name: string): boolean {
    return HEADERS.has(lower(trimmedWhite(name).replaceAll('_', '-')));
}

/** One piece of a header's value, and whether it is a credential. */
type Piece = readonly [text: string, secret: boolean];

/** `text` cut after the first `sign` in it, or before it all where there is none. */
function after(text: string, sign: string): [string, string] {
    const at = text.indexOf(sign) + 1;
    return [text.slice(0, at), text.slice(at)];
}

/** A cookie, as its name and `=`, and its value. */
function pair(cookie: string): Piece[] {
    const [name, value] = after(cookie, '=');
    return [
        [name, false],
        [value, true],
    ];
}

/**
 * The value of the header `name`, which {@link carries} a credential, in pieces: what says how it
 * is sent, such as `Bearer `, stays.
 */
function pieces(name: string, value: string): Piece[] {
    switch (lower(name)) {
        case 'authorization':
        case 'proxy-authorization': {
            const [scheme, held] = after(value, ' ');
            return [
                [scheme, false],
                [held, true],
            ];
        }
        case 'set-cookie': {
            const end = value.indexOf(';');
            const cut = end < 0 ? value.length : end;
            return [...pair(value.slice(0, cut)), [value.slice(cut), false]];
        }
        case 'cookie':
            return value.split(/(?<=;)/u).flatMap((cookie) => {
                const ended = cookie.endsWith(';');
                const held = ended ? cookie.slice(0, -1) : cookie;
                return [...pair(held), [ended ? ';' : '', false] as const];
            });
        default:
            return [[value, true]];
    }
}

/** The value of the header `name` with a marker for the credential in it. */
export function masked(name: string, value: string): string {
    return pieces(name, value)
        .map(([piece, secret]) => (secret && piece !== '' && !alone(piece) ? REDACTED : piece))
        .join('');
}

/** The credentials in the value of the header `name` that are long enough to be told apart. */
export function held(name: string, value: string): string[] {
    return pieces(name, value)
        .filter(([piece, secret]) => secret && bytesIn(piece) >= TELLING && !alone(piece))
        .map(([piece]) => piece);
}
