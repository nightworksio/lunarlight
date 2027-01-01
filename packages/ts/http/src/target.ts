// A request's target in origin form, held to the one normal form every reader of it agrees on, as
// the Rust crate's `Target` holds it, so that a gate that checks a path and the service that serves
// it read the same one.

import { longerThan, lossy, RefusedAt, thrownAs, utf8 } from '@nightworksio/lunarlight-shared';
import { UNRESERVED, percentDecode } from '@nightworksio/lunarlight-encoding';

import { PercentError, percentDecodeText } from './percent.ts';

/** Which rule of the normal form a target breaks, by its name in every language. */
export type TargetKind =
    | 'too_long'
    | 'not_origin'
    | 'segment'
    | 'character'
    | 'escape'
    | 'control'
    | 'needless_escape'
    | 'text'
    | 'trimmed'
    | 'encoded_name';

const SAYS: Readonly<Record<TargetKind, string>> = {
    too_long: 'the target is longer than is read',
    not_origin: 'a target is a path from the root, without a fragment',
    segment:
        "a target's path holds no dot segment, empty segment, `;` or encoded backslash, encoded slashes included",
    character: "a target holds only what a URL's path and query are made of",
    escape: 'a `%` is not followed by two hexadecimal digits',
    control: "a target's path escapes no control character",
    needless_escape: "a target's path escapes no unreserved character and no `%`",
    text: "a segment of the target's path decodes to no UTF-8",
    trimmed: "a segment of the target's path ends in a dot or a space, encoded slashes included",
    encoded_name: "a query parameter's name holds no escape",
};

/** What a path holds as it is: the unreserved characters, the sub-delimiters, `:@/` and `%`. */
const PATH = new Set(`${UNRESERVED}!$&'()*+,;=:@/%`);

/**
 * How the query of a target is read; its path is read one way. `strict` is as RFC 3986 writes one.
 * `as_written` leaves it as its client wrote it: every byte of ASCII that is seen, `!` to `~`, but
 * the `#` of a fragment, so `|`, `[`, `]`, `{`, `}`, `"`, `<`, `>`, `\`, `^` and a backquote pass,
 * and so does a `%` whatever follows it in a value. A control byte, a blank and a byte past ASCII are
 * refused either way, so a target handed on as it is starts no second header and no second request,
 * and so is a parameter whose name holds a `%`.
 */
export type QueryReading = 'strict' | 'as_written';

/** Every way to read a query, in the order Rust lists them. */
export const QUERY_READINGS: readonly QueryReading[] = Object.freeze([
    'strict',
    'as_written',
] as const);

/** What a query read as it was written holds: a byte of ASCII that is seen. A `#` is refused first. */
const SEEN = /[!-~]/;

/** Why a target is not in the normal form, and where: never the target, as a query may carry a token. */
export class TargetError extends RefusedAt<TargetKind> {
    override readonly name = 'TargetError';

    /** @internal */
    constructor(kind: TargetKind, at: number) {
        super(kind, SAYS[kind], at);
    }
}

/** A request's target, held to the normal form, as its bytes arrived. */
export class Target {
    /** The most bytes of a target read where the caller sets no other bound, as RFC 9112 asks. */
    static readonly MOST_BYTES = 8000;

    readonly #written: string;
    readonly #pathEnd: number;

    private constructor(written: string, pathEnd: number) {
        this.#written = written;
        this.#pathEnd = pathEnd;
    }

    /**
     * `raw` read as a request's target, within `most` bytes, its query as `query` says: a
     * {@link TargetError} naming the first rule of the normal form it breaks, in the order
     * {@link TargetKind} lists them, and the first byte that breaks it. Every byte before that byte is ASCII, so its place is its byte.
     */
    static read(
        raw: string,
        most: number = Target.MOST_BYTES,
        query: QueryReading = 'strict',
    ): Target {
        if (longerThan(raw, most)) {
            throw new TargetError('too_long', most);
        }
        if (!raw.startsWith('/')) {
            throw new TargetError('not_origin', 0);
        }
        const hash = raw.indexOf('#');
        if (hash !== -1) {
            throw new TargetError('not_origin', utf8(raw.slice(0, hash)).length);
        }
        const ask = raw.indexOf('?');
        const target = new Target(raw, ask === -1 ? raw.length : ask);
        target.#check(query === 'as_written');
        return target;
    }

    /** The target, as its bytes arrived. */
    asStr(): string {
        return this.#written;
    }

    /** The path, everything before the first `?`, as it arrived. */
    path(): string {
        return this.#written.slice(0, this.#pathEnd);
    }

    /** The query, everything after the first `?`, as it arrived; nothing where there is no `?`. */
    query(): string | undefined {
        return this.#pathEnd === this.#written.length
            ? undefined
            : this.#written.slice(this.#pathEnd + 1);
    }

    /** Each segment of the path after its leading `/`, decoded once: a `%2F` stays inside its segment. */
    segments(): string[] {
        return this.#rawSegments().map(([, segment]) => lossy(percentDecode(segment)));
    }

    /**
     * The query's parameters in the order they came, each its name and its value where it carries
     * an `=`, as they arrived; an empty one is left out.
     */
    pairs(): (readonly [string, string | undefined])[] {
        return (this.query() ?? '')
            .split('&')
            .filter((pair) => pair !== '')
            .map((pair) => {
                const equals = pair.indexOf('=');
                return equals < 0
                    ? [pair, undefined]
                    : [pair.slice(0, equals), pair.slice(equals + 1)];
            });
    }

    /**
     * The rules of the normal form after the first two, each asked in turn, the query's characters
     * and escapes left where it is read `asWritten`.
     */
    #check(asWritten: boolean): void {
        const raw = this.#written;
        const segment = segmentFault(this.path());
        if (segment !== undefined) {
            throw new TargetError('segment', segment);
        }
        held(this.path(), 0, (character) => PATH.has(character));
        // The first `?` ends the path, so each other is the query's.
        held(
            this.query() ?? '',
            this.#pathEnd + 1,
            (character) =>
                PATH.has(character) || character === '?' || (asWritten && SEEN.test(character)),
        );
        escapeFault(raw, this.#pathEnd, asWritten);
        for (const [start, piece] of this.#rawSegments()) {
            try {
                percentDecodeText(piece);
            } catch (error) {
                throw new TargetError('text', start + thrownAs(error, PercentError).at);
            }
        }
        for (const [start, segment] of this.#rawSegments()) {
            if (pieces(segment).some((piece) => /[. ]$/.test(piece))) {
                throw new TargetError('trimmed', start);
            }
        }
        const query = this.query();
        const encoded = query === undefined ? undefined : encodedName(query, this.#pathEnd + 1);
        if (encoded !== undefined) {
            throw new TargetError('encoded_name', encoded);
        }
    }

    /** Each segment of the path and the byte it starts at. */
    #rawSegments(): (readonly [number, string])[] {
        let at = 1;
        return this.path()
            .slice(1)
            .split('/')
            .map((segment) => {
                const start = at;
                at += segment.length + 1;
                return [start, segment] as const;
            });
    }
}

/** Refuses the first character of `text`, which starts at the byte `from`, that `takes` does not. */
function held(text: string, from: number, takes: (character: string) => boolean): void {
    const at = text.split('').findIndex((character) => !takes(character));
    if (at !== -1) {
        throw new TargetError('character', from + at);
    }
}

/**
 * What a segment holds between its slashes and backslashes once decoded, as a server that decodes
 * them before it reads the path parts it.
 */
function pieces(segment: string): string[] {
    return lossy(percentDecode(segment)).split(/[/\\]/);
}

/** The byte of the first name in `query`, which starts at the byte `from`, written with a `%`. */
function encodedName(query: string, from: number): number | undefined {
    let at = from;
    for (const pair of query.split('&')) {
        if (pair.split('=')[0]?.includes('%') === true) {
            return at;
        }
        at += pair.length + 1;
    }
    return undefined;
}

/**
 * The first byte of a dot segment, an empty one or a `;` in `path`, or of a segment that an encoded
 * slash or backslash parts into such a piece.
 */
function segmentFault(path: string): number | undefined {
    // Counted in bytes, as the Rust crate counts: a character past ASCII may stand before the fault.
    let at = 1;
    const length = utf8(path).length;
    for (const segment of path.slice(1).split('/')) {
        const bytes = utf8(segment).length;
        const parts = pieces(segment);
        const parted = parts.length > 1 && parts.some((piece) => ['', '.', '..'].includes(piece));
        // An empty segment ends the path where it starts at its end: the path ends in a `/`.
        if (segment === '.' || segment === '..' || (segment === '' && at !== length) || parted) {
            return at;
        }
        const semicolon = segment.indexOf(';');
        if (semicolon >= 0) {
            return at + utf8(segment.slice(0, semicolon)).length;
        }
        at += bytes + 1;
    }
    return undefined;
}

/**
 * A {@link TargetError} at the first fault of an escape in `raw`: a `%` without two hexadecimal
 * digits, a backslash or a control character in the path, or a byte that needs no escape. An escape
 * of the query is held to its two digits alone, and to nothing where the query is read `asWritten`.
 */
function escapeFault(raw: string, pathEnd: number, asWritten: boolean): void {
    // The path's escapes come before the query's, so each is asked of in the order they stand.
    for (const { index: at } of raw.slice(0, pathEnd).matchAll(/%/g)) {
        const code = escaped(raw, at);
        const named = String.fromCodePoint(code);
        if (named === '\\') {
            throw new TargetError('segment', at);
        }
        if (code < 0x20 || code === 0x7f) {
            throw new TargetError('control', at);
        }
        if (`${UNRESERVED}%`.includes(named)) {
            throw new TargetError('needless_escape', at);
        }
    }
    if (asWritten) {
        return;
    }
    for (const { index: at } of raw.slice(pathEnd).matchAll(/%/g)) {
        escaped(raw, pathEnd + at);
    }
}

/**
 * The byte the escape at `at` of `raw` names: a {@link TargetError} where the two characters after
 * its `%` are not hexadecimal digits.
 */
function escaped(raw: string, at: number): number {
    const digits = raw.slice(at + 1, at + 3);
    if (!/[0-9A-Fa-f]{2}/.test(digits)) {
        throw new TargetError('escape', at);
    }
    return Number.parseInt(digits, 16);
}
