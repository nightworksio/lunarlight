// What a name says about the value after it, and where an address carries a credential. Whether a
// setting's name holds a credential is `isSecret`, by its words.

import { cut, isWhite, upper } from '@nightworksio/lunarlight-shared';
import { isAlphabetic, isAlphanumeric, isLowercase } from '@nightworksio/lunarlight-unicode';

import { read, writtenAt } from './escaped.ts';
import { readsAsKey } from './key.ts';
import { Logins } from './logins.ts';
import { isAKeyName } from './names.ts';

/**
 * Headers whose whole value is a credential, whatever it is written in. A scheme comes first and
 * the credential second, and a cookie line is a list of pairs, so the rest of the line goes.
 */
export const SECRET_HEADERS: ReadonlySet<string> = new Set([
    'AUTHORIZATION',
    'PROXY-AUTHORIZATION',
    'COOKIE',
    'SET-COOKIE',
]);

/**
 * The words of `text`, between runs of white space as Rust calls it, which is Unicode's: JavaScript's
 * `\s` also takes U+FEFF and leaves out U+0085, and a line has to be cut where the Rust crate cuts
 * it. Each character of it is one code unit, so a word is cut at each.
 */
export function words(text: string): string[] {
    return Array.from(text, (unit) => (isWhite(unit) ? ' ' : unit))
        .join('')
        .split(' ')
        .filter((word) => word !== '');
}

/** Whether a name is a header whose whole value is a credential. */
export function hidesTheLine(name: string): boolean {
    return SECRET_HEADERS.has(upper(name));
}

/** What a name is built from besides letters and numbers. */
const JOINERS = '_.-';

/**
 * Whether a run of text is written the way a setting is named: one word, of the characters names
 * are built from, letters and numbers of any script and `_`, `.` and `-`. A sentence is not made
 * into a name by containing one.
 *
 * A letter, a small letter and a number are Unicode's as `@nightworksio/lunarlight-unicode` has
 * them: the engine's `\p{Alphabetic}` answers by the Unicode it was built with, and a word has to
 * be read as the Rust crate reads it in every runtime.
 */
export function readsAsName(text: string): boolean {
    if (text === '') {
        return false;
    }
    for (const character of text) {
        if (!isAlphanumeric(Number(character.codePointAt(0))) && !JOINERS.includes(character)) {
            return false;
        }
    }
    return true;
}

/**
 * Whether a word reads as the name of a field rather than as a word in a sentence: it carries a
 * separator, it shouts, or it changes case within itself. The marker words are ordinary English,
 * and a clause that ends on one keeps its sentence.
 *
 * A word of a sentence is a letter and then small letters, each of which is alphabetic too. It is
 * never asked of an empty word: what it is asked of has read as a name, or as a secret one, first,
 * and an empty one would name a field.
 */
export function namesAField(word: string): boolean {
    const [first, ...rest] = Array.from(word, (character) => Number(character.codePointAt(0)));
    return first === undefined || !isAlphabetic(first) || !rest.every((code) => isLowercase(code));
}

/**
 * Whether a name and what follows it read as a setting rather than as the front of a sentence: a
 * name spelled like a field is one wherever it appears, and a name spelled like a word is one only
 * where what follows is one value and not a clause. A credential's name, whole and in small
 * letters, is one whatever follows it: `password: correct horse battery` is a passphrase, and
 * nobody opens a sentence with a small letter.
 */
export function readsAsSetting(name: string, value: string): boolean {
    return namesAField(name) || words(value).length === 1 || isASmallKeyName(name);
}

/** Whether `name` is, whole, a credential's name and opens with a small letter. */
function isASmallKeyName(name: string): boolean {
    const first = name.codePointAt(0);
    return first !== undefined && isLowercase(first) && isAKeyName(name);
}

/**
 * Where a URL carries a login in front of its host: what stands before `://`, the login, and the
 * rest from its `@` on. Read out of the authority alone, so an `@` in a path or a query is not
 * mistaken for one, and at the last `@` in it, which is the one every client splits on.
 */
export function login(value: string): [string, string, string] | undefined {
    const address = cut(value, '://');
    if (address === undefined) {
        return undefined;
    }
    const [scheme, rest] = address;
    const at = new Logins(rest).ends(0);
    return at === undefined ? undefined : [scheme, rest.slice(0, at), rest.slice(at)];
}

/** An address that has a path, in the pieces a path segment is withheld between. */
export interface Parts {
    /** What stands before `://`. */
    readonly scheme: string;
    /** The host, with any login and port. */
    readonly authority: string;
    /**
     * The path, without the `/` it opens with, and the query and the fragment, each with the
     * character that opens it.
     */
    readonly path: string;
}

/** The pieces of `value`, where it is an address with a path. */
export function parts(value: string): Parts | undefined {
    const address = cut(value, '://');
    if (address === undefined) {
        return undefined;
    }
    const [scheme, rest] = address;
    const parted = cut(rest, '/');
    if (parted === undefined) {
        return undefined;
    }
    const [authority, path] = parted;
    // A `/` in a query or a fragment opens no path.
    return /[?#]/u.test(authority) ? undefined : { scheme, authority, path };
}

/** Whether `url` opens with a scheme and its `://`, as a whole URL does. */
export function hasScheme(url: string): boolean {
    return /^[A-Za-z][A-Za-z0-9+.-]*:\/\//.test(url);
}

/**
 * Where the login ends in `rest`, what follows an address's `://`: as it is written first, since a
 * `/` that is percent-encoded is a part of a login, and then as it is read, where its `@` is
 * percent-encoded.
 */
function loginWritten(rest: string): number | undefined {
    const written = new Logins(rest);
    const found = written.ends(0);
    if (found !== undefined) {
        return found;
    }
    const standing = new Logins(read(rest)).ends(0);
    if (standing === undefined) {
        return undefined;
    }
    const at = writtenAt(rest, standing);
    return inGiven(rest.slice(0, written.path(at)), at) ? undefined : at;
}

/**
 * Whether `at` is within the parameters of the last segment of `address`, which are withheld as
 * such: a percent-encoded `@` there closes no login.
 */
export function inGiven(address: string, at: number): boolean {
    const starts = address.lastIndexOf('/') + 1;
    const [name] = nameAndGiven(address.slice(starts));
    return !name.startsWith(address.slice(starts, at));
}

/**
 * What follows the login of a URL written without its scheme, from its `@` on.
 *
 * A text that opens with a `/` is a path, whose `@` is its own, and so is an `@` past the first
 * `/`, as in `packages/@scope/name`. A version after it makes a package of what stands in front,
 * `name@1.2.3`, unless that holds a `:`.
 */
export function loginWithoutScheme(url: string): string | undefined {
    // A scheme with a slash too few, `https:/<login>@host`, is cut where the text as it stands
    // holds no login.
    const [cut = ''] = /^[A-Za-z][A-Za-z0-9+.-]*:[/\\]+/.exec(url) ?? [];
    const rest = url.slice(cut.length);
    const inRest = loginWritten(rest);
    const at = loginWritten(url) ?? (inRest === undefined ? 0 : cut.length + inRest);
    const login = read(url.slice(0, at));
    if (login === '' || login.startsWith('/')) {
        return undefined;
    }
    const host = String(read(url.slice(at)).slice(1).split(/[/?#]/, 1));
    return isVersion(host) && !login.includes(':') ? undefined : url.slice(at);
}

/** Whether `host` is a version, `1.2.3-rc.1` or `v2`, and no address of a machine. */
function isVersion(host: string): boolean {
    return (
        /^v?\d+(?:\.|$)/.test(host) &&
        /^[0-9A-Za-z+.-]+$/.test(host) &&
        // None of its parts is empty.
        !/\.(?:\.|$)/.test(host) &&
        !/^\d+(?:\.\d+){3}$/.test(host)
    );
}

/**
 * A path segment's name, what opens the parameters it is given, and those: from the first `;`, or
 * `;`, `?` or `#` that is percent-encoded, where a `=` stands somewhere after it, or where a key
 * stands after such a `#`. Without them the name is the whole segment and the rest is empty.
 */
export function nameAndGiven(segment: string): [string, string, string] {
    const opener = /;|%3[BF]|%23/i.exec(segment);
    if (opener === null) {
        return [segment, '', ''];
    }
    const [opens] = opener;
    const given = segment.slice(opener.index + opens.length);
    return /=|%3D/i.test(given) || (opens === '%23' && readsAsKey(read(given)))
        ? [segment.slice(0, opener.index), opens, given]
        : [segment, '', ''];
}
