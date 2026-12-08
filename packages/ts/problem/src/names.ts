// What a name says about the value after it, and where an address carries a credential.

/**
 * The words that name a credential itself: a setting called by one is secret, and a path segment
 * after one is the credential it names.
 */
const KEY_MARKERS = ['KEY', 'PASS', 'SECRET', 'TOKEN', 'PRIVATE', 'CREDENTIAL', 'BEARER'];

/**
 * The words that name the account or the sign-in a credential belongs to: a setting called by one
 * is secret too.
 *
 * A path segment after one is not withheld, because a path names accounts and sign-ins by their
 * routes, and withholding the route hides what somebody came to read.
 */
const ACCOUNT_MARKERS = ['AUTH', 'USER', 'SESSION', 'COOKIE'];

/**
 * Names that are a credential only as a whole word, being too short to look for inside a longer
 * one: a session cookie is called `SID`, and `INSIDE` is not one.
 */
const SECRET_WORDS: ReadonlySet<string> = new Set(['SID']);

/**
 * Headers whose whole value is a credential, whatever it is written in. A scheme comes first and
 * the credential second, and a cookie line is a list of pairs, so the rest of the line goes.
 */
const SECRET_HEADERS: ReadonlySet<string> = new Set([
    'AUTHORIZATION',
    'PROXY-AUTHORIZATION',
    'COOKIE',
    'SET-COOKIE',
]);

/**
 * The shortest run that reads as a key where it stands as a path segment of its own: longer than
 * any word or version a path is built from, and shorter than the keys services put there.
 */
const KEY_LENGTH = 20;

/**
 * What Rust calls white space, which is Unicode's: JavaScript's `\s` also takes U+FEFF and leaves
 * out U+0085, and a line has to be cut where the Rust crate cuts it.
 */
const SPACE = /[\t-\r \u0085\u00a0\u1680\u2000-\u200a\u2028\u2029\u202f\u205f\u3000]/u;

const AROUND = new RegExp(`^${SPACE.source}+|${SPACE.source}+$`, 'gu');
const BETWEEN = new RegExp(`${SPACE.source}+`, 'u');

/** `text` without the white space around it. */
export function trimmed(text: string): string {
    return text.replace(AROUND, '');
}

/** The words of `text`, between runs of white space. */
export function words(text: string): string[] {
    return trimmed(text)
        .split(BETWEEN)
        .filter((word) => word !== '');
}

/** `text` with its ASCII letters in upper case, and every other character as it is. */
export function shouted(text: string): string {
    return text.replace(/[a-z]+/g, (letters) => letters.toUpperCase());
}

/** Whether a setting's value must be withheld when configuration is displayed. */
export function isSecret(key: string): boolean {
    const upper = shouted(key);
    return (
        [...KEY_MARKERS, ...ACCOUNT_MARKERS].some((marker) => upper.includes(marker)) ||
        upper.split(/[^A-Z0-9]/).some((word) => SECRET_WORDS.has(word))
    );
}

/** Whether a name is a header whose whole value is a credential. */
export function hidesTheLine(name: string): boolean {
    return SECRET_HEADERS.has(shouted(name));
}

/**
 * Whether a run of text is written the way a setting is named: one word, of the characters names
 * are built from. A sentence is not made into a name by containing one.
 */
export function readsAsName(text: string): boolean {
    return /^[\p{Alphabetic}\p{N}_.-]+$/u.test(text);
}

/**
 * Whether a word reads as the name of a field rather than as a word in a sentence: it carries a
 * separator, it shouts, or it changes case within itself. The marker words are ordinary English,
 * and a clause that ends on one keeps its sentence.
 */
export function namesAField(word: string): boolean {
    return !/^\p{Alphabetic}(?:(?=\p{Lowercase})\p{Alphabetic})*$/u.test(word) && word !== '';
}

/**
 * Whether a name and what follows it read as a setting rather than as the front of a sentence: a
 * name spelled like a field is one wherever it appears, and a name spelled like a word is one only
 * where what follows is one value and not a clause.
 */
export function readsAsSetting(name: string, value: string): boolean {
    return namesAField(name) || words(value).length === 1;
}

/** Whether a path segment names a credential, so the segment after it is that credential. */
export function namesAKey(segment: string): boolean {
    const upper = shouted(segment);
    return KEY_MARKERS.some((marker) => upper.includes(marker));
}

/** `text` cut at the first `separator`, or nothing where it holds none. */
export function cut(text: string, separator: string): [string, string] | undefined {
    const at = text.indexOf(separator);
    return at < 0 ? undefined : [text.slice(0, at), text.slice(at + separator.length)];
}

/** Where in `text` the first of `characters` is, or its length where there is none. */
function end(text: string, characters: RegExp): number {
    const at = text.search(characters);
    return at < 0 ? text.length : at;
}

/**
 * Where a URL carries a login in front of its host: what stands before `://`, the login, and the
 * rest from its `@` on. Read out of the authority alone, so an `@` in a path or a query is not
 * mistaken for one, and at the last `@` in it, which is the one every client splits on.
 */
export function login(value: string): [string, string, string] | undefined {
    const [scheme, rest] = cut(value, '://') ?? [];
    if (scheme === undefined || rest === undefined) {
        return undefined;
    }
    const at = loginEnds(rest);
    return at === undefined ? undefined : [scheme, rest.slice(0, at), rest.slice(at)];
}

/** What ends a host within a word: the start of its path, query or fragment, or white space. */
const HOST_ENDS = new RegExp(`[/?#]|${SPACE.source}`, 'u');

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
export function loginEnds(rest: string): number | undefined {
    const ends = end(rest, /[/?#]/);
    const authority = rest.slice(0, ends);
    const closes = authority.lastIndexOf('@');
    if (closes >= 0) {
        return closes;
    }
    const [, password] = cut(authority, ':') ?? [];
    if (password === undefined || authority.startsWith('[') || /^\d*$/.test(password)) {
        return undefined;
    }
    // The `@` has to stand in the same word and in front of any other address.
    const at = rest.indexOf('@', ends);
    const between = rest.slice(ends, at);
    if (at < 0 || SPACE.test(between) || between.includes('://')) {
        return undefined;
    }
    // From there the host is read as an authority is, within the word.
    const host = rest.slice(at + 1);
    const more = host.slice(0, end(host, HOST_ENDS)).lastIndexOf('@');
    return more < 0 ? at : at + 1 + more;
}

/** An address that has a path, in the pieces a path segment is withheld between. */
export interface Parts {
    /** What stands before `://`. */
    readonly scheme: string;
    /** The host, with any login and port. */
    readonly authority: string;
    /** The path, without the `/` it opens with. */
    readonly path: string;
    /** The query and the fragment, each with the character that opens it. */
    readonly tail: string;
}

/** The pieces of `value`, where it is an address with a path. */
export function parts(value: string): Parts | undefined {
    const [scheme, rest] = cut(value, '://') ?? [];
    if (scheme === undefined || rest === undefined) {
        return undefined;
    }
    const ends = end(rest, /[?#]/);
    const [authority, path] = cut(rest.slice(0, ends), '/') ?? [];
    return authority === undefined || path === undefined
        ? undefined
        : { scheme, authority, path, tail: rest.slice(ends) };
}

/** Whether a path segment reads as a key: long, of letters and digits alone, and holding both. */
export function readsAsKey(segment: string): boolean {
    return (
        segment.length >= KEY_LENGTH &&
        /^[A-Za-z0-9]+$/.test(segment) &&
        /\d/.test(segment) &&
        /[A-Za-z]/.test(segment)
    );
}
