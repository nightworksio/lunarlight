// Values a page keeps in a browser's storage, each under a name of its own.
//
// What a page writes to `localStorage` or `sessionStorage` is read by every script of its origin,
// so a credential is never kept there, and a name that names one is refused.

import { namesAKey } from '@nightworksio/lunarlight-secret';

/** The longest prefix of a {@link Shelf}, in characters. */
export const MOST_PREFIX = 64;

/** The longest name of a value, in characters. */
export const MOST_NAME = 128;

/**
 * The longest value that is kept, in UTF-16 code units, which a browser counts its storage in. A
 * browser holds about five million of them for an origin, so one value takes a fifth at most.
 */
export const MOST_KEPT = 1_048_576;

/** The storage of a browser a value is kept in: `localStorage` or `sessionStorage`. */
export type Area = 'local' | 'session';

/** Both areas. */
export const AREAS: readonly Area[] = ['local', 'session'];

/**
 * Why a value is not kept, or not read.
 *
 * - `prefix` and `name`: it is empty, past its bound, or holds a character other than an ASCII
 *   letter, a digit, `-`, `_`, `.` or `/`.
 * - `secret`: the prefix or the name names a credential.
 * - `long`: the value is longer than {@link MOST_KEPT}.
 * - `missing`: the page has no such storage.
 * - `full`: the browser's storage for the origin is full.
 * - `refused`: the browser refused it, by the person's setting or for a page framed by another site.
 * - `failed`: the browser threw anything else.
 */
export type Unkept =
    'prefix' | 'name' | 'secret' | 'long' | 'missing' | 'full' | 'refused' | 'failed';

/** Every reason. */
export const UNKEPT: readonly Unkept[] = [
    'prefix',
    'name',
    'secret',
    'long',
    'missing',
    'full',
    'refused',
    'failed',
];

/** A value that is not kept, and why. It holds nothing of the value. */
export interface Refused {
    readonly unkept: Unkept;
}

/** What stands between a shelf's prefix and a name in a key, which neither holds. */
const JOINT = ':';

/** A prefix or a name: one to `most` ASCII letters, digits, `-`, `_`, `.` or `/`. */
function isWritten(text: string, most: number): boolean {
    return text.length <= most && /^[A-Za-z0-9._/-]+$/.test(text);
}

/**
 * Why a value is not kept, where the browser threw an error named `thrown`: `QuotaExceededError`,
 * or an older Firefox's name of its own, where its storage is full, and `SecurityError` where it
 * refused.
 */
export function unkeptBy(thrown: string | undefined): Unkept {
    switch (thrown) {
        case 'QuotaExceededError':
        case 'NS_ERROR_DOM_QUOTA_REACHED':
            return 'full';
        case 'SecurityError':
            return 'refused';
        default:
            return 'failed';
    }
}

/**
 * The values of one application in a browser's storage, each kept under its prefix and a name:
 * `editor:draft`. Another application of the same origin has a prefix of its own, so neither reads
 * what the other keeps, nor clears it.
 */
export class Shelf {
    /** The shelf's prefix. */
    readonly prefix: string;

    private constructor(prefix: string) {
        this.prefix = prefix;
    }

    /** The shelf of `prefix`, or why there is none. */
    static of(prefix: string): Shelf | Refused {
        if (!isWritten(prefix, MOST_PREFIX)) {
            return { unkept: 'prefix' };
        }
        return namesAKey(prefix) ? { unkept: 'secret' } : new Shelf(prefix);
    }

    /**
     * The key the value of `name` is kept under, or why there is none. A name is refused where one
     * of its words, whole, names a credential: `api-token`, `accessToken` and `keys` are, and
     * `keyboard` holds the letters alone.
     */
    key(name: string): { readonly key: string } | Refused {
        if (!isWritten(name, MOST_NAME)) {
            return { unkept: 'name' };
        }
        return namesAKey(name) ? { unkept: 'secret' } : { key: `${this.prefix}${JOINT}${name}` };
    }

    /** The key `value` is kept under as `name`, or why it is not kept. */
    keep(name: string, value: string): { readonly key: string } | Refused {
        const key = this.key(name);
        return 'key' in key && value.length > MOST_KEPT ? { unkept: 'long' } : key;
    }

    /**
     * The name `key` keeps a value of this shelf under. None where it is another's, or a name the
     * shelf would refuse, as one an older page wrote.
     */
    nameOf(key: string): string | undefined {
        const opening = `${this.prefix}${JOINT}`;
        if (!key.startsWith(opening)) {
            return undefined;
        }
        const name = key.slice(opening.length);
        return 'key' in this.key(name) ? name : undefined;
    }
}
