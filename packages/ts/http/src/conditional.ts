// A request that is answered only where what it names is, or is not, the version its client holds
// (RFC 9110, section 13), as the Rust crate's `conditional` module weighs one: the version a server
// holds, told by an entity tag or by when it last changed, and what a request's conditions make of
// it.

import { LATEST_TIMESTAMP, lower, trimmed } from '@nightworksio/lunarlight-shared';
import { base64url } from '@nightworksio/lunarlight-encoding';

import { httpDate, writeHttpDate } from './date.ts';
import { type Headers, headerValues } from './retry.ts';

/** The headers a request's conditions are written in, in lower case. */
const FIELDS = [
    'if-match',
    'if-none-match',
    'if-modified-since',
    'if-unmodified-since',
    'if-range',
] as const;

/** The headers that say what a body is, which a `304` that has no body leaves out. */
const OF_A_BODY: ReadonlySet<string> = new Set([
    'content-digest',
    'content-disposition',
    'content-encoding',
    'content-language',
    'content-length',
    'content-range',
    'content-type',
    'repr-digest',
]);

/** How many bytes a SHA-256 digest is. */
const DIGEST_BYTES = 32;

/** The tag a text starts with: whether it is weak, and its text in printable ASCII. */
const TAG = /^(W\/)?"([!#-~]*)"/;

/**
 * Whether a `304` carries the header `name` that its `200` would, `name` in any case: every one but
 * those that say what a body is (RFC 9110, section 15.4.5), which a cache would take for those of
 * the body it keeps, and but `Last-Modified` where the version is `tagged`, as the tag tells it
 * better.
 */
export function notModifiedKeeps(name: string, tagged: boolean): boolean {
    const named = lower(name);
    return !OF_A_BODY.has(named) && !(tagged && named === 'last-modified');
}

/**
 * An entity tag (RFC 9110, section 8.8.3): what a version is told from others by, an opaque text,
 * and whether it is weak, which says that two versions are as good as one another and not that they
 * are the same bytes. Its string is the tag as an `ETag` writes it.
 */
export class EntityTag {
    readonly weak: boolean;
    readonly #opaque: string;

    private constructor(weak: boolean, opaque: string) {
        this.weak = weak;
        this.#opaque = opaque;
    }

    /**
     * `text` as one tag, whole: `"v1"`, or `W/"v1"`. Nothing where it is not written so, in
     * printable ASCII: what RFC 9110 lets a tag hold past ASCII is read differently by each stack,
     * and is no tag here.
     */
    static read(text: string): EntityTag | undefined {
        const read = EntityTag.at(text);
        return read?.[1] === '' ? read[0] : undefined;
    }

    /**
     * The strong tag of the body whose SHA-256 is `digest`: two bodies of one tag are the same
     * bytes. The digest is of the body as it is sent, so of one that is compressed, after it was. A
     * `digest` that is not 32 bytes is a `RangeError`.
     */
    static ofSha256(digest: Uint8Array): EntityTag {
        if (digest.length !== DIGEST_BYTES) {
            throw new RangeError('a SHA-256 digest is 32 bytes');
        }
        return new EntityTag(false, base64url(digest));
    }

    /**
     * The tag `text` starts with, and what follows it.
     *
     * @internal
     */
    static at(text: string): readonly [EntityTag, string] | undefined {
        const found = TAG.exec(text);
        if (found === null) {
            return undefined;
        }
        // The text is in each tag that is found.
        const [whole, weak, opaque] = [...found] as [string, string | undefined, string];
        return [new EntityTag(weak !== undefined, opaque), text.slice(whole.length)];
    }

    /** Whether the two are the same bytes' tag: neither is weak, and they say the same. */
    strongly(other: EntityTag): boolean {
        return !this.weak && !other.weak && this.weakly(other);
    }

    /** Whether the two say the same, weak or not. */
    weakly(other: EntityTag): boolean {
        return this.#opaque === other.#opaque;
    }

    toString(): string {
        return `${this.weak ? 'W/' : ''}"${this.#opaque}"`;
    }
}

/**
 * The version a server holds of what a request names: its entity tag, and the second since 1970 it
 * was last changed at, each where it is known. Each change answers a new one.
 */
export class Revision {
    readonly tag: EntityTag | undefined;
    /** @internal */
    readonly changed: number | undefined;

    private constructor(tag?: EntityTag, changed?: number) {
        this.tag = tag;
        this.changed = changed;
    }

    /** A version nothing is known of but that there is one. */
    static untold(): Revision {
        return new Revision();
    }

    /** The same, told by `tag`. */
    tagged(tag: EntityTag): Revision {
        return new Revision(tag, this.changed);
    }

    /**
     * The same, last changed at the second `seconds` since 1970, a part of one left out. Nothing
     * where that is before 1970, or past the last moment an HTTP date is written of.
     */
    modified(seconds: number): Revision | undefined {
        return seconds >= 0 && seconds < LATEST_TIMESTAMP + 1
            ? new Revision(this.tag, Math.floor(seconds))
            : undefined;
    }

    /** The headers an answer of it says it in, `etag` and `last-modified`, each where it is known. */
    write(): readonly (readonly [string, string])[] {
        const headers: (readonly [string, string])[] = [];
        if (this.tag !== undefined) {
            headers.push(['etag', this.tag.toString()]);
        }
        const date = this.changed === undefined ? undefined : writeHttpDate(this.changed);
        if (date !== undefined) {
            headers.push(['last-modified', date]);
        }
        return headers;
    }
}

/**
 * What a request's conditions make of the version a server holds: the request is carried out,
 * `holds`; the client holds the version there is, a `304`, `not_modified`; or the request is for
 * another version, a `412`, and nothing is done, `failed`.
 */
export type Weighed = 'holds' | 'not_modified' | 'failed';

/** What an `If-Match` or an `If-None-Match` names: any version at all, or the tags of some. */
type Listed = '*' | readonly EntityTag[];

/**
 * The conditions a request is to be answered under: its `If-Match`, `If-Unmodified-Since`,
 * `If-None-Match`, `If-Modified-Since` and `If-Range`, and whether it reads.
 */
export class Conditions {
    /** Whether the request is a `GET` or a `HEAD`, which may be answered a `304`. */
    readonly #reads: boolean;
    readonly #headers: Headers;

    private constructor(reads: boolean, headers: Headers) {
        this.#reads = reads;
        this.#headers = headers;
    }

    /**
     * The conditions of a request of `method`, spelt as HTTP spells it, whose headers are `headers`,
     * of which it holds those of its conditions alone.
     */
    static read(method: string, headers: Headers): Conditions {
        return new Conditions(
            method === 'GET' || method === 'HEAD',
            FIELDS.flatMap((name) =>
                headerValues(headers, name).map((value) => [name, value] as const),
            ),
        );
    }

    /**
     * What they make of `held`, the version there is, or of there being none, in the order RFC 9110,
     * section 13.2.2 gives: an `If-Match` that names no strong tag of it, or without one an
     * `If-Unmodified-Since` it changed after, is `failed`; an `If-None-Match` that names a tag of it,
     * or without one, for a request that reads, an `If-Modified-Since` it did not change after, is
     * `not_modified` for a request that reads and `failed` for any other; and else it `holds`. `*`
     * names whatever version there is.
     *
     * A time that cannot be read, or that is given twice, is passed over, as is one for a version
     * whose time is not known. A list of tags that cannot be read is passed over by a request that
     * reads, and fails one that changes something: its client meant to hold the change to a version.
     * Either way the time after it is not asked in its place.
     */
    weigh(held: Revision | undefined): Weighed {
        if (this.#another(held)) {
            return 'failed';
        }
        if (!this.#same(held)) {
            return 'holds';
        }
        return this.#reads ? 'not_modified' : 'failed';
    }

    /** Whether the request is for another version than `held`. */
    #another(held: Revision | undefined): boolean {
        const named = this.#named('if-match');
        if (named === 'unread') {
            return !this.#reads;
        }
        return named === undefined
            ? changedAfter(this.#date('if-unmodified-since'), held?.changed)
            : !names(named, held, (own, other) => own.strongly(other));
    }

    /** Whether the client holds `held`, or, of a request that changes something, may not have it. */
    #same(held: Revision | undefined): boolean {
        const named = this.#named('if-none-match');
        if (named === 'unread') {
            return !this.#reads;
        }
        if (named !== undefined) {
            return names(named, held, (own, other) => own.weakly(other));
        }
        const since = this.#date('if-modified-since');
        const changed = held?.changed;
        return (
            this.#reads &&
            since !== undefined &&
            changed !== undefined &&
            !changedAfter(since, changed)
        );
    }

    /**
     * Whether a part of `held` may be answered, as the request's `If-Range` has it: where it names
     * none, and where it names `held` by a strong tag, or by the very second it was last changed at
     * where it has no tag (section 13.1.5). Where it may not, the whole is answered.
     *
     * Two versions may be of one second, and a part of the one joined to what a client has of the
     * other is neither. A client that was told a tag has no use for the date, so only a version with
     * no better name is named by it.
     */
    letsAPartOf(held: Revision): boolean {
        const [named, ...more] = headerValues(this.#headers, 'if-range');
        if (named === undefined) {
            return true;
        }
        if (more.length > 0) {
            return false;
        }
        const tag = EntityTag.read(trimmed(named, ' \t'));
        return tag === undefined
            ? held.tag === undefined &&
                  held.changed !== undefined &&
                  httpDate(named) === held.changed
            : held.tag?.strongly(tag) === true;
    }

    /** What the request names in the field of tags `name`, several lines of which are one list. */
    #named(name: string): Listed | 'unread' | undefined {
        const values = headerValues(this.#headers, name);
        return values.length === 0 ? undefined : (listed(values.join(', ')) ?? 'unread');
    }

    /** The second the one date the request holds as `name` names, or nothing where it holds none. */
    #date(name: string): number | undefined {
        const [one, ...more] = headerValues(this.#headers, name);
        return one === undefined || more.length > 0 ? undefined : httpDate(one);
    }
}

/** Whether what was last changed at `changed` changed after `since`, where both are known. */
function changedAfter(since: number | undefined, changed: number | undefined): boolean {
    return since !== undefined && changed !== undefined && changed > since;
}

/**
 * `text` as a field of tags writes it: `*`, or tags parted by commas, with space around each.
 * Nothing where it is not written so, an empty member among it.
 */
function listed(text: string): Listed | undefined {
    let rest = trimmed(text, ' \t');
    if (rest === '*') {
        return '*';
    }
    const tags: EntityTag[] = [];
    for (;;) {
        const read = EntityTag.at(rest);
        if (read === undefined) {
            return undefined;
        }
        tags.push(read[0]);
        const after = trimmed(read[1], ' \t');
        if (after === '') {
            return tags;
        }
        if (!after.startsWith(',')) {
            return undefined;
        }
        rest = trimmed(after.slice(1), ' \t');
    }
}

/** Whether `list` names `held`: any version, where there is one, or a tag `same` says is its own. */
function names(
    list: Listed,
    held: Revision | undefined,
    same: (own: EntityTag, named: EntityTag) => boolean,
): boolean {
    if (list === '*') {
        return held !== undefined;
    }
    const own = held?.tag;
    return own !== undefined && list.some((named) => same(own, named));
}
