// A URL: its text as the URL Standard's serializer writes it, and where each of its parts starts
// and ends in that text, as the Rust crate `lunarlight-url` holds one.

import {
    REDACTED,
    SecretText,
    inspectedAsRedacted,
    withoutCredentials,
} from '@nightworksio/lunarlight-secret';

import type { Host, HostKind } from './host.ts';
import { Origin } from './origin.ts';
import { type UrlRecord, defaultPort, isSpecial, parse } from './parse.ts';

/**
 * A place in a URL's text, before or after one of its parts, as the bounds of a run
 * {@link Url.slice} takes. A part that is absent starts and ends where the one before it ends: a
 * URL without a port has its `before_port` and `after_port` at its host's end. `before_username`
 * is after `://`, `before_password` after its `:`, `after_password` before the `@`, `before_host`
 * after the `@` of a login, `before_port` after its `:`, `before_query` after its `?` and
 * `before_fragment` after its `#`; `after_fragment` is the end of the text.
 */
export type Position =
    | 'before_scheme'
    | 'after_scheme'
    | 'before_username'
    | 'after_username'
    | 'before_password'
    | 'after_password'
    | 'before_host'
    | 'after_host'
    | 'before_port'
    | 'after_port'
    | 'before_path'
    | 'after_path'
    | 'before_query'
    | 'after_query'
    | 'before_fragment'
    | 'after_fragment';

/** Every place, in the order they stand in a URL's text. */
export const POSITIONS: readonly Position[] = [
    'before_scheme',
    'after_scheme',
    'before_username',
    'after_username',
    'before_password',
    'after_password',
    'before_host',
    'after_host',
    'before_port',
    'after_port',
    'before_path',
    'after_path',
    'before_query',
    'after_query',
    'before_fragment',
    'after_fragment',
];

/** A URL's username and password, which nothing but a method named `expose…` shows. */
export class Userinfo {
    readonly #name: string;
    readonly #word: string | undefined;

    /** @internal */
    constructor(name: string, word: string | undefined) {
        this.#name = name;
        this.#word = word;
    }

    /** The username, percent-encoded as the URL writes it. */
    exposeUsername(): string {
        return this.#name;
    }

    /** The password, percent-encoded as the URL writes it, where there is one. */
    exposePassword(): string | undefined {
        return this.#word;
    }

    /** Whether it holds a password. */
    hasPassword(): boolean {
        return this.#word !== undefined;
    }

    /** What it is shown as anywhere: `[REDACTED]`. */
    redacted(): string {
        return REDACTED;
    }

    toString(): string {
        return REDACTED;
    }

    toJSON(): string {
        return REDACTED;
    }
}

inspectedAsRedacted(Userinfo);

/** Where each part of a URL starts and ends in its text, as the serializer wrote it. */
interface Bounds {
    /** Where the scheme ends: the place of its `:`. */
    schemeEnd: number;
    usernameEnd: number;
    /** Where the password starts and ends, where there is one. */
    afterColon: readonly [number, number] | undefined;
    hostStart: number;
    hostEnd: number;
    host: HostKind | undefined;
    port: number | undefined;
    portEnd: number;
    pathStart: number;
    opaquePath: boolean;
    /** The places of the `?` and the `#`. */
    queryStart: number | undefined;
    fragmentStart: number | undefined;
}

/** The segments of `path`, which is empty or starts with the `/` before its first. */
function segmentsOf(path: string): string[] {
    return path === '' ? [] : path.slice(1).split('/');
}

/** The special schemes whose URLs have a tuple origin: all but `file`. */
const TUPLED: ReadonlySet<string> = new Set(['ftp', 'http', 'https', 'ws', 'wss']);

/**
 * A URL, read as the URL Standard reads one (WHATWG, section 4), as a browser, a Worker's `fetch`
 * and Node's `URL` read it, and as the crate reads it, state for state.
 *
 * It is held as the text the standard's serializer writes, its `href`, with where each part of it
 * starts and ends, so each part is a slice of that text and {@link Url.slice} takes any run of
 * parts at once. The text is ASCII alone: every character past it is percent-encoded, or a domain's
 * written in Punycode, so a place in it is the same counted in bytes or in UTF-16.
 *
 * A login it holds is given by nothing but a method whose name starts with `expose`:
 * {@link Url.slice} gives no run of parts that holds a username or a password. Its string, its JSON
 * and what Node's inspector prints write the URL with its login, its whole query, a fragment of
 * parameters and a key in its path as `[REDACTED]`; a caller that shows a query takes it by
 * {@link Url.query}.
 */
export class Url {
    readonly #text: string;
    readonly #at: Bounds;

    private constructor(text: string, at: Bounds) {
        this.#text = text;
        this.#at = at;
    }

    /**
     * The URL `input` writes, on its own.
     *
     * @throws {UrlError} When `input` is no URL: it has no scheme, or its host or port is none a
     *   URL holds, or it is longer than `MOST_URL_BYTES`.
     */
    static parse(input: string): Url {
        return Url.#written(parse(input, undefined));
    }

    /**
     * The URL `input` writes, resolved against this one, as a browser resolves a link against the
     * page it is on.
     *
     * @throws {UrlError} When `input` is no URL, even against this one, or is longer than
     *     `MOST_URL_BYTES`.
     */
    join(input: string): Url {
        return Url.#written(parse(input, this.#record()));
    }

    /** The URL's text, its login among it: the standard's `href`. */
    exposeHref(): string {
        return this.#text;
    }

    /** The scheme, in lower case, without its `:`. */
    scheme(): string {
        return this.#text.slice(0, this.#at.schemeEnd);
    }

    /** Whether the scheme is special, whose URLs the standard reads by rules of their own. */
    isSpecial(): boolean {
        return isSpecial(this.scheme());
    }

    /** The username and password, where the URL holds either. */
    userinfo(): Userinfo | undefined {
        const name = this.#text.slice(this.#position('before_username'), this.#at.usernameEnd);
        const word = this.#at.afterColon;
        if (name === '' && word === undefined) {
            return undefined;
        }
        return new Userinfo(name, word === undefined ? undefined : this.#text.slice(...word));
    }

    /** The host, where the URL has one: what it is, and its text as the URL writes it. */
    host(): Host | undefined {
        const kind = this.#at.host;
        if (kind === undefined) {
            return undefined;
        }
        return { kind, text: this.#text.slice(this.#at.hostStart, this.#at.hostEnd) };
    }

    /** The host as the URL writes it, an IPv6 address in brackets: the standard's `hostname`. */
    hostStr(): string | undefined {
        return this.host()?.text;
    }

    /** The port, where the URL names one other than its scheme's default. */
    port(): number | undefined {
        return this.#at.port;
    }

    /** The port, or the default port of a special scheme where it names none. */
    portOrKnownDefault(): number | undefined {
        return this.#at.port ?? defaultPort(this.scheme());
    }

    /** The path, as the URL writes it: the standard's `pathname`. */
    path(): string {
        return this.#text.slice(this.#at.pathStart, this.#position('after_path'));
    }

    /**
     * Whether the path is opaque, as that of `mailto:x` or `data:,x` is: it has no segments, and
     * nothing is resolved against the URL but a fragment.
     */
    hasOpaquePath(): boolean {
        return this.#at.opaquePath;
    }

    /** The path's segments, parted by `/`, where the path is not opaque. */
    pathSegments(): string[] | undefined {
        if (this.#at.opaquePath) {
            return undefined;
        }
        // A path that is not opaque is empty or starts with its `/`.
        return this.path().slice(1).split('/');
    }

    /** The query, without its `?`, where the URL has one: an empty one too, as `a?` has. */
    query(): string | undefined {
        if (this.#at.queryStart === undefined) {
            return undefined;
        }
        return this.#text.slice(this.#position('before_query'), this.#position('after_query'));
    }

    /** The fragment, without its `#`, where the URL has one: an empty one too, as `a#` has. */
    fragment(): string | undefined {
        if (this.#at.fragmentStart === undefined) {
            return undefined;
        }
        return this.#text.slice(this.#position('before_fragment'));
    }

    /** The URL's origin (HTML, section 7.1.1, as the URL Standard's section 4.5 reads it). */
    origin(): Origin {
        const scheme = this.scheme();
        if (scheme === 'blob') {
            let inner: Url;
            try {
                inner = Url.parse(this.path());
            } catch {
                return new Origin(undefined);
            }
            const web = inner.scheme() === 'http' || inner.scheme() === 'https';
            return web ? inner.origin() : new Origin(undefined);
        }
        // A URL of these schemes always has a host; one without is opaque all the same.
        const host = this.host();
        if (host === undefined || !TUPLED.has(scheme)) {
            return new Origin(undefined);
        }
        return new Origin({ scheme, host, port: this.#at.port });
    }

    /**
     * The run of the URL's text between two places, the start and the end where none is given, or
     * `undefined` where the run holds a byte of the username or the password, or ends before it
     * starts.
     */
    slice(from?: Position, to?: Position): string | undefined {
        const bounds = this.#bounds(from, to);
        if (bounds === undefined) {
            return undefined;
        }
        const first = this.#position('before_username');
        const last = this.#position('after_password');
        const holds = first < last && bounds[0] < last && bounds[1] > first;
        return holds ? undefined : this.#text.slice(...bounds);
    }

    /**
     * The run of the URL's text between two places, a login among it, or `undefined` where the run
     * ends before it starts.
     */
    exposeSlice(from?: Position, to?: Position): string | undefined {
        const bounds = this.#bounds(from, to);
        return bounds === undefined ? undefined : this.#text.slice(...bounds);
    }

    /** Whether `other` is the same URL: the same text. */
    equals(other: Url): boolean {
        return this.#text === other.#text;
    }

    /** The URL's text with every place a credential may stand in written as `[REDACTED]`. */
    redacted(): string {
        return withoutCredentials(this.#text);
    }

    toString(): string {
        return this.redacted();
    }

    toJSON(): string {
        return this.redacted();
    }

    /** The places `from` and `to` stand at, or `undefined` where the run ends before it starts. */
    #bounds(from: Position | undefined, to: Position | undefined): [number, number] | undefined {
        const start = from === undefined ? 0 : this.#position(from);
        const end = to === undefined ? this.#text.length : this.#position(to);
        return start <= end ? [start, end] : undefined;
    }

    /** Where `position` is in the text. */
    #position(position: Position): number {
        const at = this.#at;
        const length = this.#text.length;
        const afterPath = at.queryStart ?? at.fragmentStart ?? length;
        switch (position) {
            case 'before_scheme':
                return 0;
            case 'after_scheme':
                return at.schemeEnd;
            case 'before_username':
                // After `://` where there is a host, and after the `:` where there is none, which is
                // where the username ends.
                return Math.min(at.schemeEnd + 3, at.usernameEnd);
            case 'after_username':
                return at.usernameEnd;
            case 'before_password':
                return at.afterColon?.[0] ?? at.usernameEnd;
            case 'after_password':
                return at.afterColon?.[1] ?? at.usernameEnd;
            case 'before_host':
                return at.hostStart;
            case 'after_host':
                return at.hostEnd;
            case 'before_port':
                return at.port === undefined ? at.hostEnd : at.hostEnd + 1;
            case 'after_port':
                return at.portEnd;
            case 'before_path':
                return at.pathStart;
            case 'after_path':
                return afterPath;
            case 'before_query':
                return at.queryStart === undefined ? afterPath : at.queryStart + 1;
            case 'after_query':
                return at.queryStart === undefined ? afterPath : (at.fragmentStart ?? length);
            case 'before_fragment':
                return at.fragmentStart === undefined ? length : at.fragmentStart + 1;
            case 'after_fragment':
                return length;
        }
    }

    /**
     * The URL the standard's serializer writes of `record` (section 4.5), with where each part
     * starts and ends.
     */
    static #written(record: UrlRecord): Url {
        let text = `${record.scheme}:`;
        const end = text.length;
        const at: Bounds = {
            schemeEnd: record.scheme.length,
            usernameEnd: end,
            afterColon: undefined,
            hostStart: end,
            hostEnd: end,
            host: undefined,
            port: undefined,
            portEnd: end,
            pathStart: end,
            opaquePath: typeof record.path === 'string',
            queryStart: undefined,
            fragmentStart: undefined,
        };
        const { host, path } = record;
        if (host !== undefined) {
            const password = record.password.expose();
            text += `//${record.username}`;
            at.usernameEnd = text.length;
            if (password !== '') {
                at.afterColon = [text.length + 1, text.length + 1 + password.length];
                text += `:${password}`;
            }
            if (record.username !== '' || password !== '') {
                text += '@';
            }
            at.hostStart = text.length;
            text += host.text;
            at.hostEnd = text.length;
            at.host = host.kind;
            if (record.port !== undefined) {
                text += `:${record.port}`;
                at.port = record.port;
            }
            at.portEnd = text.length;
        }
        if (typeof path === 'string') {
            at.pathStart = text.length;
            text += path;
        } else {
            // A path whose first segment is empty and that has no host would read as a host: `/.`
            // keeps it a path.
            if (host === undefined && path.length > 1 && path[0] === '') {
                text += '/.';
            }
            at.pathStart = text.length;
            text += path.map((segment) => `/${segment}`).join('');
        }
        if (record.query !== undefined) {
            at.queryStart = text.length;
            text += `?${record.query}`;
        }
        if (record.fragment !== undefined) {
            at.fragmentStart = text.length;
            text += `#${record.fragment}`;
        }
        return new Url(text, at);
    }

    /** The record this URL was written from, to read another against. */
    #record(): UrlRecord {
        const path = this.path();
        const login = this.userinfo();
        return {
            scheme: this.scheme(),
            username: login?.exposeUsername() ?? '',
            password: SecretText.of(login?.exposePassword() ?? ''),
            host: this.host(),
            port: this.#at.port,
            path: this.#at.opaquePath ? path : segmentsOf(path),
            query: this.query(),
            fragment: this.fragment(),
        };
    }
}

inspectedAsRedacted(Url);
