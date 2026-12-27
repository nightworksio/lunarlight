// What a name says about the value after it, and where an address carries a credential. Whether a
// setting's name holds a credential is `isSecret`, by its words.

import { classOf, cut, isWhite, upper } from '@nightworksio/lunarlight-bytes';

import { ALPHABETIC, LOWERCASE, NUMERIC } from './data.ts';
import { read, writtenAt } from './escaped.ts';
import { readsAsKey } from './key.ts';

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

/**
 * The patterns a word is read by, each made the first time it is asked for. A letter, a small
 * letter and a number are Unicode's as the crate's tables have them, in `data.ts`: the engine's
 * `\p{Alphabetic}` answers by the Unicode it was built with, and a word has to be read as the
 * Rust crate reads it in every runtime.
 */
const READ: { name?: RegExp; word?: RegExp } = {};

/**
 * Whether a run of text is written the way a setting is named: one word, of the characters names
 * are built from. A sentence is not made into a name by containing one.
 */
export function readsAsName(text: string): boolean {
    READ.name ??= new RegExp(`^[${classOf(ALPHABETIC)}${classOf(NUMERIC)}_.-]+$`, 'u');
    return READ.name.test(text);
}

/**
 * Whether a word reads as the name of a field rather than as a word in a sentence: it carries a
 * separator, it shouts, or it changes case within itself. The marker words are ordinary English,
 * and a clause that ends on one keeps its sentence.
 *
 * A letter after the first is one class, the small letters, each of which is alphabetic too, so
 * that a long word takes no frame of the stack for each of its letters, which would run out. It is
 * never asked of an empty word: what it is asked of has read as a name, or as a secret one, first.
 */
export function namesAField(word: string): boolean {
    READ.word ??= new RegExp(`^[${classOf(ALPHABETIC)}][${classOf(LOWERCASE)}]*$`, 'u');
    return !READ.word.test(word);
}

/**
 * Whether a name and what follows it read as a setting rather than as the front of a sentence: a
 * name spelled like a field is one wherever it appears, and a name spelled like a word is one only
 * where what follows is one value and not a clause.
 */
export function readsAsSetting(name: string, value: string): boolean {
    return namesAField(name) || words(value).length === 1;
}

/** Where in `text` the first code unit `ends` takes is, or its length where there is none. */
function end(text: string, ends: (unit: string) => boolean): number {
    const at = text.split('').findIndex(ends);
    return at < 0 ? text.length : at;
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
    const at = loginEnds(rest);
    return at === undefined ? undefined : [scheme, rest.slice(0, at), rest.slice(at)];
}

/** Whether `unit` starts an address's path, query or fragment. */
function opensPath(unit: string): boolean {
    return '/?#'.includes(unit);
}

/** Whether `unit` ends a host within a word: the start of its path, query or fragment, or white space. */
function endsHost(unit: string): boolean {
    return opensPath(unit) || isWhite(unit);
}

/**
 * Where the login ends in what follows an address's `://`: at the `@` that closes it, or nothing
 * where the address carries none.
 *
 * Where the authority holds no `@`, an authority of `<name>:<password>` followed in the same word
 * by an `@` is a password cut short by a `/`, `?` or `#` it should have encoded, and the login runs
 * to the last `@` in front of the host. An authority without a colon is a host
 * (`https://social.example/@ana`), one whose colon is followed only by digits is a host and its
 * port (`http://localhost:3000/@vite/client`), and one that opens on `[` is an IPv6 address.
 */
function loginEnds(rest: string): number | undefined {
    const ends = end(rest, opensPath);
    const authority = rest.slice(0, ends);
    const closes = authority.lastIndexOf('@');
    if (closes >= 0) {
        return closes;
    }
    const password = cut(authority, ':')?.[1];
    if (password === undefined || authority.startsWith('[') || /^\d*$/.test(password)) {
        return undefined;
    }
    // The `@` has to stand in the same word and in front of any other address.
    const after = cut(rest.slice(ends), '@');
    if (after === undefined) {
        return undefined;
    }
    const [between, host] = after;
    if (between.split('').some((unit) => isWhite(unit)) || between.includes('://')) {
        return undefined;
    }
    // From there the host is read as an authority is, within the word, and the last `@` in front
    // of it is the one that closes the login: one past the first, or the first itself where there
    // is no other, which `lastIndexOf` gives as -1.
    const at = ends + between.length;
    return at + 1 + host.slice(0, end(host, endsHost)).lastIndexOf('@');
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
    const [authority, path] = cut(rest, '/') ?? [];
    // A `/` in a query or a fragment opens no path.
    return authority === undefined || path === undefined || /[?#]/u.test(authority)
        ? undefined
        : { scheme, authority, path };
}

/** Whether `url` opens with a scheme and its `://`, as a whole URL does. */
export function hasScheme(url: string): boolean {
    return /^[A-Za-z][A-Za-z0-9+.-]*:\/\//.test(url);
}

/**
 * Where the login ends in `rest`, which stands for `standing` and follows an address's `://`: as it
 * is written first, since a `/` that is percent-encoded is a part of a login, and then as it is
 * read, where its `@` is percent-encoded.
 */
export function loginWritten(rest: string, standing: string): number | undefined {
    const written = loginEnds(rest);
    if (written !== undefined) {
        return written;
    }
    const read = loginEnds(standing);
    if (read === undefined) {
        return undefined;
    }
    const at = writtenAt(rest, read);
    return inGiven(rest, at) ? undefined : at;
}

/**
 * Whether `at` is within the parameters of a segment of `address`, which are withheld as such: a
 * percent-encoded `@` there closes no login.
 */
function inGiven(address: string, at: number): boolean {
    const starts = address.slice(0, at).lastIndexOf('/') + 1;
    const back = address.slice(at);
    const [name] = nameAndGiven(address.slice(starts, at + end(back, opensPath)));
    return at >= starts + name.length;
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
    const inRest = loginWritten(rest, read(rest));
    const at = loginWritten(url, read(url)) ?? (inRest === undefined ? 0 : cut.length + inRest);
    const login = read(url.slice(0, at));
    if (login === '' || login.startsWith('/')) {
        return undefined;
    }
    const host = String(read(url.slice(at)).slice(1).split(/[/?#]/, 1));
    return isVersion(host) && !login.includes(':') ? undefined : url.slice(at);
}

/** Whether `host` is a version, `1.2.3-rc.1` or `v2`, and no address of a machine. */
function isVersion(host: string): boolean {
    const [first = '', ...rest] = host.replace(/^v/, '').split('.');
    const address = rest.length === 3 && [first, ...rest].every((label) => /^\d+$/.test(label));
    return (
        /^\d+$/.test(first) &&
        rest.every((label) => /^[0-9A-Za-z+-]+$/.test(label)) &&
        (!address || host.startsWith('v'))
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
