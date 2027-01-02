// The URL Standard's basic URL parser (section 4.4), without a state override, its input always
// UTF-8: a text read into a URL's record, on its own or against a base, as the Rust crate reads it.
//
// The parser is the standard's state machine, state for state, so that what a browser makes of a
// text this makes of it too. Each state reads the character at the pointer, or the end, and may
// step the pointer back to read a character again in another state.

import { SecretText } from '@nightworksio/lunarlight-secret';
import { longerThan } from '@nightworksio/lunarlight-shared';

import { UrlError } from './error.ts';
import { EMPTY_HOST, type Host, hostOf } from './host.ts';
import { type EncodeSet, encoded } from './percent.ts';
import { MOST_URL_BYTES, SPECIAL_SCHEMES } from './tables.ts';

/** Whether `scheme` is special: `ftp`, `file`, `http`, `https`, `ws` or `wss`. */
export function isSpecial(scheme: string): boolean {
    return SPECIAL_SCHEMES.some(([special]) => special === scheme);
}

/** The default port of `scheme`, where it is special and has one. */
export function defaultPort(scheme: string): number | undefined {
    return SPECIAL_SCHEMES.find(([special]) => special === scheme)?.[1] ?? undefined;
}

/**
 * A URL's record (section 4.1), each part as the serializer writes it. Its path is opaque, a text,
 * as a URL whose scheme is followed by neither `/` nor a host has, or a list of segments. It is
 * never handed out: a URL holds its text alone, and shows its login by `expose` alone.
 */
export interface UrlRecord {
    scheme: string;
    username: string;
    password: SecretText;
    host: Host | undefined;
    port: number | undefined;
    path: string | string[];
    query: string | undefined;
    fragment: string | undefined;
}

/** The parser's states (section 4.4), but those of a state override. */
type State =
    | 'scheme_start'
    | 'scheme'
    | 'no_scheme'
    | 'special_relative_or_authority'
    | 'path_or_authority'
    | 'relative'
    | 'relative_slash'
    | 'special_authority_slashes'
    | 'special_authority_ignore_slashes'
    | 'authority'
    | 'host'
    | 'port'
    | 'file'
    | 'file_slash'
    | 'file_host'
    | 'path_start'
    | 'path'
    | 'opaque_path'
    | 'query'
    | 'fragment';

/**
 * The segments of a base's path, copied, so that what is done to one is not to the other. A base
 * is read from only where its path is a list: a base whose path is opaque gives a text without a
 * scheme its fragment alone, and a `file` URL's path, as that of a special URL, is never opaque.
 */
function copied(path: string | string[]): string[] {
    return [...(path as string[])];
}

/**
 * The parser's input: without the C0 controls and spaces at either end, and without any tab or
 * line break, a character to an item.
 */
function prepared(input: string): string[] {
    const characters = Array.from(input);
    let start = 0;
    let end = characters.length;
    while (start < end && String(characters[start]) <= ' ') {
        start += 1;
    }
    while (end > start && String(characters[end - 1]) <= ' ') {
        end -= 1;
    }
    return characters
        .slice(start, end)
        .filter((character) => character !== '\t' && character !== '\n' && character !== '\r');
}

/**
 * The record `input` writes, against `base` where one is given. A text is held to
 * {@link MOST_URL_BYTES} as it is given, the spaces at its ends among them, before it is read.
 *
 * @throws {UrlError} When `input` is no URL, or is longer.
 */
export function parse(input: string, base: UrlRecord | undefined): UrlRecord {
    if (longerThan(input, MOST_URL_BYTES)) {
        throw new UrlError('too_long');
    }
    return new Parser(prepared(input), base).run();
}

/** Whether `c` ends an authority, a host or a port: the end, `/`, `?`, `#`, or `\` where special. */
function ends(c: string | undefined, special: boolean): boolean {
    return c === undefined || c === '/' || c === '?' || c === '#' || (special && c === '\\');
}

/**
 * The basic URL parser's variables (section 4.4), each state a method that reads the character
 * `c` at the pointer, or the end, and answers whether the next state reads that character again.
 */
class Parser {
    readonly #input: readonly string[];
    readonly #base: UrlRecord | undefined;
    readonly #url: UrlRecord = {
        scheme: '',
        username: '',
        password: SecretText.empty(),
        host: undefined,
        port: undefined,
        path: [],
        query: undefined,
        fragment: undefined,
    };
    #state: State = 'scheme_start';
    #buffer = '';
    #atSignSeen = false;
    #insideBrackets = false;
    #passwordTokenSeen = false;
    /** What was read of the password. */
    #word = '';
    #pointer = 0;

    constructor(input: readonly string[], base: UrlRecord | undefined) {
        this.#input = input;
        this.#base = base;
    }

    run(): UrlRecord {
        for (;;) {
            // A state that answers `true` keeps the pointer where it is, so the next state reads
            // the same character: the standard's *decrease pointer by 1*.
            if (this.#step(this.#input[this.#pointer])) {
                continue;
            }
            if (this.#pointer >= this.#input.length) {
                return this.#url;
            }
            this.#pointer += 1;
        }
    }

    /** The character after the pointer, which a few states look ahead to. */
    #next(): string | undefined {
        return this.#input[this.#pointer + 1];
    }

    #special(): boolean {
        return isSpecial(this.#url.scheme);
    }

    /** The base, which a state reads only once the text is known to have no scheme of its own. */
    #based(): UrlRecord {
        if (this.#base === undefined) {
            throw new UrlError('no_base');
        }
        return this.#base;
    }

    /**
     * The path's segments. Every state that reads a segment reads a path that is a list: an opaque
     * path is read in its own state alone.
     */
    #segments(): string[] {
        return this.#url.path as string[];
    }

    /** The standard's *shorten a URL's path*: the last segment taken off, but a `file` URL's drive. */
    #shorten(): void {
        const path = this.#segments();
        if (this.#url.scheme !== 'file' || path.length !== 1 || !normalizedDrive(String(path[0]))) {
            path.pop();
        }
    }

    /** The login, host, port, path and query of `base`, taken over. */
    #takeFrom(base: UrlRecord): void {
        this.#url.username = base.username;
        this.#url.password = base.password;
        this.#url.host = base.host;
        this.#url.port = base.port;
        this.#url.path = copied(base.path);
        this.#url.query = base.query;
    }

    /** Reads `c` in the state the parser is in. */
    #step(c: string | undefined): boolean {
        switch (this.#state) {
            case 'scheme_start':
                return this.#schemeStart(c);
            case 'scheme':
                return this.#scheme(c);
            case 'no_scheme':
                return this.#noScheme(c);
            case 'special_relative_or_authority':
                return this.#specialRelativeOrAuthority(c);
            case 'path_or_authority':
                return this.#pathOrAuthority(c);
            case 'relative':
                return this.#relative(c);
            case 'relative_slash':
                return this.#relativeSlash(c);
            case 'special_authority_slashes':
                return this.#specialAuthoritySlashes(c);
            case 'special_authority_ignore_slashes':
                return this.#specialAuthorityIgnoreSlashes(c);
            case 'authority':
                return this.#authority(c);
            case 'host':
                return this.#host(c);
            case 'port':
                return this.#port(c);
            case 'file':
                return this.#file(c);
            case 'file_slash':
                return this.#fileSlash(c);
            case 'file_host':
                return this.#fileHost(c);
            case 'path_start':
                return this.#pathStart(c);
            case 'path':
                return this.#path(c);
            case 'opaque_path':
                return this.#opaquePath(c);
            case 'query':
                return this.#query(c);
            case 'fragment':
                return this.#fragment(c);
        }
    }

    /** The standard's *scheme start state*. */
    #schemeStart(c: string | undefined): boolean {
        if (c !== undefined && /^[A-Za-z]$/u.test(c)) {
            this.#buffer += c.toLowerCase();
            this.#state = 'scheme';
            return false;
        }
        this.#state = 'no_scheme';
        return true;
    }

    /** The standard's *scheme state*. */
    #scheme(c: string | undefined): boolean {
        if (c !== undefined && /^[A-Za-z0-9+.-]$/u.test(c)) {
            this.#buffer += c.toLowerCase();
            return false;
        }
        if (c !== ':') {
            // No scheme after all: the text is read again from its start as one without.
            this.#buffer = '';
            this.#state = 'no_scheme';
            this.#pointer = 0;
            return true;
        }
        this.#url.scheme = this.#buffer;
        this.#buffer = '';
        if (this.#url.scheme === 'file') {
            this.#state = 'file';
        } else if (this.#special() && this.#base?.scheme === this.#url.scheme) {
            this.#state = 'special_relative_or_authority';
        } else if (this.#special()) {
            this.#state = 'special_authority_slashes';
        } else if (this.#next() === '/') {
            this.#state = 'path_or_authority';
            this.#pointer += 1;
        } else {
            this.#url.path = '';
            this.#state = 'opaque_path';
        }
        return false;
    }

    /** The standard's *no scheme state*. */
    #noScheme(c: string | undefined): boolean {
        const base = this.#based();
        if (typeof base.path === 'string') {
            if (c !== '#') {
                throw new UrlError('no_base');
            }
            this.#url.scheme = base.scheme;
            this.#url.path = base.path;
            this.#url.query = base.query;
            this.#url.fragment = '';
            this.#state = 'fragment';
            return false;
        }
        this.#state = base.scheme === 'file' ? 'file' : 'relative';
        return true;
    }

    /** The standard's *special relative or authority state*. */
    #specialRelativeOrAuthority(c: string | undefined): boolean {
        if (c === '/' && this.#next() === '/') {
            this.#state = 'special_authority_ignore_slashes';
            this.#pointer += 1;
            return false;
        }
        this.#state = 'relative';
        return true;
    }

    /** The standard's *path or authority state*. */
    #pathOrAuthority(c: string | undefined): boolean {
        if (c === '/') {
            this.#state = 'authority';
            return false;
        }
        this.#state = 'path';
        return true;
    }

    /** The standard's *relative state*. */
    #relative(c: string | undefined): boolean {
        const base = this.#based();
        this.#url.scheme = base.scheme;
        if (c === '/' || (this.#special() && c === '\\')) {
            this.#state = 'relative_slash';
            return false;
        }
        this.#takeFrom(base);
        if (c === '?') {
            this.#url.query = '';
            this.#state = 'query';
        } else if (c === '#') {
            this.#url.fragment = '';
            this.#state = 'fragment';
        } else if (c !== undefined) {
            this.#url.query = undefined;
            this.#shorten();
            this.#state = 'path';
            return true;
        }
        return false;
    }

    /** The standard's *relative slash state*. */
    #relativeSlash(c: string | undefined): boolean {
        if (this.#special() && (c === '/' || c === '\\')) {
            this.#state = 'special_authority_ignore_slashes';
            return false;
        }
        if (c === '/') {
            this.#state = 'authority';
            return false;
        }
        // Only a text without a scheme of its own reaches this state, so there is a base.
        const base = this.#based();
        this.#url.username = base.username;
        this.#url.password = base.password;
        this.#url.host = base.host;
        this.#url.port = base.port;
        this.#state = 'path';
        return true;
    }

    /** The standard's *special authority slashes state*. */
    #specialAuthoritySlashes(c: string | undefined): boolean {
        this.#state = 'special_authority_ignore_slashes';
        if (c === '/' && this.#next() === '/') {
            this.#pointer += 1;
            return false;
        }
        return true;
    }

    /** The standard's *special authority ignore slashes state*. */
    #specialAuthorityIgnoreSlashes(c: string | undefined): boolean {
        if (c === '/' || c === '\\') {
            return false;
        }
        this.#state = 'authority';
        return true;
    }

    /** Reads what the buffer holds as the username, and as the password from its first `:` on. */
    #userinfo(): void {
        for (const character of this.#buffer) {
            if (character === ':' && !this.#passwordTokenSeen) {
                this.#passwordTokenSeen = true;
                continue;
            }
            const written = encoded(character, 'userinfo');
            if (this.#passwordTokenSeen) {
                this.#word += written;
            } else {
                this.#url.username += written;
            }
        }
    }

    /** The standard's *authority state*. */
    #authority(c: string | undefined): boolean {
        if (c === '@') {
            if (this.#atSignSeen) {
                this.#buffer = `%40${this.#buffer}`;
            }
            this.#atSignSeen = true;
            this.#userinfo();
            this.#buffer = '';
            return false;
        }
        if (ends(c, this.#special())) {
            if (this.#atSignSeen && this.#buffer === '') {
                throw new UrlError('host_missing');
            }
            this.#url.password = SecretText.of(this.#word);
            // Back to where the host starts, to read it again.
            this.#pointer = Math.max(this.#pointer - Array.from(this.#buffer).length, 0);
            this.#buffer = '';
            this.#state = 'host';
            return true;
        }
        this.#buffer += String(c);
        return false;
    }

    /** The standard's *host state*. */
    #host(c: string | undefined): boolean {
        if (c === ':' && !this.#insideBrackets) {
            if (this.#buffer === '') {
                throw new UrlError('host_missing');
            }
            this.#url.host = hostOf(this.#buffer, !this.#special());
            this.#buffer = '';
            this.#state = 'port';
            return false;
        }
        if (!ends(c, this.#special())) {
            if (c === '[') {
                this.#insideBrackets = true;
            } else if (c === ']') {
                this.#insideBrackets = false;
            }
            this.#buffer += String(c);
            return false;
        }
        if (this.#special() && this.#buffer === '') {
            throw new UrlError('host_missing');
        }
        this.#url.host = hostOf(this.#buffer, !this.#special());
        this.#buffer = '';
        this.#state = 'path_start';
        return true;
    }

    /** The standard's *port state*. */
    #port(c: string | undefined): boolean {
        if (c !== undefined && c >= '0' && c <= '9') {
            this.#buffer += c;
            return false;
        }
        if (!ends(c, this.#special())) {
            throw new UrlError('port');
        }
        if (this.#buffer !== '') {
            const port = portOf(this.#buffer);
            this.#url.port = port === defaultPort(this.#url.scheme) ? undefined : port;
            this.#buffer = '';
        }
        this.#state = 'path_start';
        return true;
    }

    /** The standard's *file state*. */
    #file(c: string | undefined): boolean {
        this.#url.scheme = 'file';
        this.#url.host = EMPTY_HOST;
        if (c === '/' || c === '\\') {
            this.#state = 'file_slash';
            return false;
        }
        const base = this.#base;
        if (base?.scheme !== 'file') {
            this.#state = 'path';
            return true;
        }
        this.#url.host = base.host;
        this.#url.path = copied(base.path);
        this.#url.query = base.query;
        if (c === '?') {
            this.#url.query = '';
            this.#state = 'query';
        } else if (c === '#') {
            this.#url.fragment = '';
            this.#state = 'fragment';
        } else if (c !== undefined) {
            this.#url.query = undefined;
            if (startsWithDrive(this.#input.slice(this.#pointer))) {
                this.#url.path = [];
            } else {
                this.#shorten();
            }
            this.#state = 'path';
            return true;
        }
        return false;
    }

    /** The standard's *file slash state*. */
    #fileSlash(c: string | undefined): boolean {
        if (c === '/' || c === '\\') {
            this.#state = 'file_host';
            return false;
        }
        const base = this.#base;
        if (base?.scheme === 'file') {
            this.#url.host = base.host;
            const first = String(copied(base.path)[0]);
            if (!startsWithDrive(this.#input.slice(this.#pointer)) && normalizedDrive(first)) {
                this.#segments().push(first);
            }
        }
        this.#state = 'path';
        return true;
    }

    /** The standard's *file host state*. */
    #fileHost(c: string | undefined): boolean {
        if (!(c === undefined || c === '/' || c === '\\' || c === '?' || c === '#')) {
            this.#buffer += c;
            return false;
        }
        if (drive(this.#buffer)) {
            // The drive letter is the path's first segment, and the buffer is read on in the
            // path's state.
            this.#state = 'path';
        } else if (this.#buffer === '') {
            this.#url.host = EMPTY_HOST;
            this.#state = 'path_start';
        } else {
            const host = hostOf(this.#buffer, false);
            this.#url.host =
                host.kind === 'domain' && host.text === 'localhost' ? EMPTY_HOST : host;
            this.#buffer = '';
            this.#state = 'path_start';
        }
        return true;
    }

    /** The standard's *path start state*. */
    #pathStart(c: string | undefined): boolean {
        if (this.#special()) {
            this.#state = 'path';
            return c !== '/' && c !== '\\';
        }
        if (c === '?') {
            this.#url.query = '';
            this.#state = 'query';
        } else if (c === '#') {
            this.#url.fragment = '';
            this.#state = 'fragment';
        } else if (c !== undefined) {
            // The host and the port end at the end, a `/`, a `?` or a `#` where the scheme is not
            // special, so what is left here is the `/` the path starts with, which the path's
            // state skips.
            this.#state = 'path';
        }
        return false;
    }

    /** The standard's *path state*. */
    #path(c: string | undefined): boolean {
        const slash = c === '/' || (this.#special() && c === '\\');
        if (c !== undefined && !slash && c !== '?' && c !== '#') {
            this.#buffer += encoded(c, 'path');
            return false;
        }
        const path = this.#segments();
        if (doubleDot(this.#buffer)) {
            this.#shorten();
            if (!slash) {
                path.push('');
            }
        } else if (singleDot(this.#buffer)) {
            if (!slash) {
                path.push('');
            }
        } else {
            if (this.#url.scheme === 'file' && path.length === 0 && drive(this.#buffer)) {
                this.#buffer = `${this.#buffer.charAt(0)}:`;
            }
            path.push(this.#buffer);
        }
        this.#buffer = '';
        if (c === '?') {
            this.#url.query = '';
            this.#state = 'query';
        } else if (c === '#') {
            this.#url.fragment = '';
            this.#state = 'fragment';
        }
        return false;
    }

    /**
     * The standard's *opaque path state*, which reads a path that is not a list of segments. The
     * path is written in the buffer, which is empty where this state starts, and is the URL's
     * where it ends.
     */
    #opaquePath(c: string | undefined): boolean {
        if (c === '?' || c === '#' || c === undefined) {
            this.#url.path = this.#buffer;
            this.#buffer = '';
            if (c === '?') {
                this.#url.query = '';
                this.#state = 'query';
            } else if (c === '#') {
                this.#url.fragment = '';
                this.#state = 'fragment';
            }
        } else if (c === ' ' && (this.#next() === '?' || this.#next() === '#')) {
            // A space before a query or a fragment is escaped, so that the path does not end in
            // one.
            this.#buffer += '%20';
        } else {
            this.#buffer += encoded(c, 'control');
        }
        return false;
    }

    /** The standard's *query state*. */
    #query(c: string | undefined): boolean {
        if (c !== undefined && c !== '#') {
            this.#buffer += c;
            return false;
        }
        // The query is empty where this state starts, and is the URL's where it ends.
        const set: EncodeSet = this.#special() ? 'special_query' : 'query';
        let query = '';
        for (const character of this.#buffer) {
            query += encoded(character, set);
        }
        this.#url.query = query;
        this.#buffer = '';
        if (c === '#') {
            this.#url.fragment = '';
            this.#state = 'fragment';
        }
        return false;
    }

    /**
     * The standard's *fragment state*. The fragment is written in the buffer, which is empty where
     * this state starts, and is the URL's at the end, where this state ends.
     */
    #fragment(c: string | undefined): boolean {
        if (c === undefined) {
            this.#url.fragment = this.#buffer;
        } else {
            this.#buffer += encoded(c, 'fragment');
        }
        return false;
    }
}

/**
 * A port written in decimal, at most 65535, however many zeros lead it.
 *
 * @throws {UrlError} `port`, where it is past 65535.
 */
function portOf(digits: string): number {
    const port = Number(digits);
    if (port > 65_535) {
        throw new UrlError('port');
    }
    return port;
}

/** Whether `text` is a Windows drive letter: a letter and `:` or `|`. */
function drive(text: string): boolean {
    return /^[A-Za-z][:|]$/u.test(text);
}

/** Whether `text` is a normalized Windows drive letter: a letter and `:`. */
function normalizedDrive(text: string): boolean {
    return /^[A-Za-z]:$/u.test(text);
}

/** Whether `text` starts with a Windows drive letter: one, then the end, `/`, `\`, `?` or `#`. */
function startsWithDrive(text: readonly string[]): boolean {
    const after = text[2];
    return (
        drive(text.slice(0, 2).join('')) &&
        (after === undefined || after === '/' || after === '\\' || after === '?' || after === '#')
    );
}

/** Whether a path's segment is `.` or its escape, in either case. */
function singleDot(segment: string): boolean {
    return segment === '.' || segment.toLowerCase() === '%2e';
}

/** Whether a path's segment is `..`, a dot or both of them escaped. */
function doubleDot(segment: string): boolean {
    return ['..', '.%2e', '%2e.', '%2e%2e'].includes(segment.toLowerCase());
}
