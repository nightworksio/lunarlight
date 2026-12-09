// A request's target in origin form, held to the one normal form every reader of it agrees on, as
// the Rust crate's `Target` holds it, so that a gate that checks a path and the service that serves
// it read the same one.

import { lossy, utf8 } from '@nightworksio/lunarlight-bytes';

import { PercentError, UNRESERVED, percentDecode, percentDecodeText } from './percent.ts';

/** Which rule of the normal form a target breaks, by its name in every language. */
export type TargetKind =
    | 'too_long'
    | 'not_origin'
    | 'segment'
    | 'character'
    | 'escape'
    | 'needless_escape'
    | 'text'
    | 'trimmed'
    | 'encoded_name';

const SAYS: Readonly<Record<TargetKind, string>> = {
    too_long: 'the target is longer than is read',
    not_origin: 'a target is a path from the root, without a fragment',
    segment: "a target's path holds no dot segment, empty segment, `;` or encoded backslash",
    character: "a target holds only what a URL's path and query are made of",
    escape: 'a `%` is not followed by two hexadecimal digits',
    needless_escape: "a target's path escapes no unreserved character and no `%`",
    text: "a segment of the target's path decodes to no UTF-8",
    trimmed: "a segment of the target's path ends in a dot or a space",
    encoded_name: "a query parameter's name holds no escape",
};

/** What a path holds as it is: the unreserved characters, the sub-delimiters, `:@/` and `%`. */
const PATH = new Set(`${UNRESERVED}!$&'()*+,;=:@/%`);

/** Why a target is not in the normal form, and where: never the target, as a query may carry a token. */
export class TargetError extends Error {
    override readonly name = 'TargetError';
    /** The kind's name, the same in every language. */
    readonly kind: TargetKind;
    /** The byte of the target the fault is at, counted from 0 in its UTF-8. */
    readonly at: number;

    /** @internal */
    constructor(kind: TargetKind, at: number) {
        super(`${SAYS[kind]}, at byte ${at}`);
        this.kind = kind;
        this.at = at;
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
     * `raw` read as a request's target, within `most` bytes: a {@link TargetError} naming the first
     * rule of the normal form it breaks, in the order {@link TargetKind} lists them, and the first
     * byte that breaks it. Every byte before that byte is ASCII, so its place is its byte.
     */
    static read(raw: string, most: number = Target.MOST_BYTES): Target {
        if (utf8(raw).length > most) {
            throw new TargetError('too_long', most);
        }
        if (!raw.startsWith('/')) {
            throw new TargetError('not_origin', 0);
        }
        const hash = raw.indexOf('#');
        if (hash >= 0) {
            throw new TargetError('not_origin', utf8(raw.slice(0, hash)).length);
        }
        const ask = raw.indexOf('?');
        const target = new Target(raw, ask < 0 ? raw.length : ask);
        target.#check();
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

    /** The rules of the normal form after the first two, each asked in turn. */
    #check(): void {
        const raw = this.#written;
        const segment = segmentFault(this.path());
        if (segment !== undefined) {
            throw new TargetError('segment', segment);
        }
        for (let at = 0; at < raw.length; at++) {
            const character = raw.charAt(at);
            if (!PATH.has(character) && !(at >= this.#pathEnd && character === '?')) {
                throw new TargetError('character', at);
            }
        }
        escapeFault(raw, this.#pathEnd);
        for (const [start, piece] of this.#rawSegments()) {
            try {
                percentDecodeText(piece);
            } catch (refused) {
                throw new TargetError('text', start + (refused as PercentError).at);
            }
        }
        for (const [start, piece] of this.#rawSegments()) {
            if (/[. ]$/.test(lossy(percentDecode(piece)))) {
                throw new TargetError('trimmed', start);
            }
        }
        let at = this.#pathEnd + 1;
        for (const pair of (this.query() ?? '').split('&')) {
            const equals = pair.indexOf('=');
            if ((equals < 0 ? pair : pair.slice(0, equals)).includes('%')) {
                throw new TargetError('encoded_name', at);
            }
            at += pair.length + 1;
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

/** The first byte of a dot segment, an empty one or a `;` in `path`. */
function segmentFault(path: string): number | undefined {
    let at = 1;
    for (const segment of path.slice(1).split('/')) {
        const last = at + segment.length === path.length;
        if (segment === '.' || segment === '..' || (segment === '' && !last)) {
            return at;
        }
        const semicolon = segment.indexOf(';');
        if (semicolon >= 0) {
            return at + semicolon;
        }
        at += segment.length + 1;
    }
    return undefined;
}

/**
 * A {@link TargetError} at the first fault of an escape in `raw`: a `%` without two hexadecimal
 * digits, a backslash in the path, or a byte that needs no escape.
 */
function escapeFault(raw: string, pathEnd: number): void {
    for (const { index: at } of raw.matchAll(/%/g)) {
        const digits = raw.slice(at + 1, at + 3);
        if (!/^[0-9A-Fa-f]{2}$/.test(digits)) {
            throw new TargetError('escape', at);
        }
        const named = String.fromCharCode(Number.parseInt(digits, 16));
        if (at < pathEnd && named === '\\') {
            throw new TargetError('segment', at);
        }
        if (at < pathEnd && `${UNRESERVED}%`.includes(named)) {
            throw new TargetError('needless_escape', at);
        }
    }
}
