import { cut, same, sameAscii, textOf } from '@nightworksio/lunarlight-bytes';
import { formFields } from '@nightworksio/lunarlight-http';

import { type Body, bytesOf } from './body.ts';
import { type Asked, address } from './cassette.ts';
import { alone, covers } from './marker.ts';
import { parsed } from './parse.ts';
import type { Sent } from './sent.ts';

/** No templates and no headers: a list that can hold nothing else. */
const NONE: readonly never[] = [];

/** Whether a body that was sent is the one that was recorded, as a test decides it. */
export type SameBody = (recorded: Body, sent: Uint8Array) => boolean;

/**
 * When a request is the one that was recorded.
 *
 * The rules are the test's and not the file's: which difference matters depends on what is tested.
 * Without any, a request is the same where its method, its URL and its body are, and no header is
 * compared. A marker in what was recorded stands for any text, and two bodies of JSON are the same
 * where they say the same. Each method gives other rules, and leaves these as they are.
 */
export class Matching {
    readonly #paths: readonly string[];
    readonly #query: readonly string[] | undefined;
    readonly #headers: readonly string[];
    readonly #body: SameBody | undefined;

    constructor(
        paths: readonly string[] = NONE,
        query?: readonly string[],
        headers: readonly string[] = NONE,
        body?: SameBody,
    ) {
        this.#paths = paths;
        this.#query = query;
        this.#headers = headers;
        this.#body = body;
    }

    /**
     * Also takes two paths for the same where both fit `template`, in which `{id}` is any one
     * character or more within its segment.
     */
    path(template: string): Matching {
        return new Matching([...this.#paths, template], this.#query, this.#headers, this.#body);
    }

    /**
     * Compares the query by the values of `keys` alone, in whatever order the keys are and however
     * the values are encoded. Without keys it is not compared.
     */
    query(keys: readonly string[]): Matching {
        return new Matching(this.#paths, [...keys], this.#headers, this.#body);
    }

    /** Also compares the header `name`, every value of it. */
    header(name: string): Matching {
        return new Matching(this.#paths, this.#query, [...this.#headers, name], this.#body);
    }

    /** Compares two bodies by `same`, which is given the recorded one and what was sent. */
    body(same: SameBody): Matching {
        return new Matching(this.#paths, this.#query, this.#headers, same);
    }

    /** Whether `request` is the one `recorded` was. */
    matches(recorded: Asked, request: Sent): boolean {
        return (
            recorded.method === request.method &&
            this.#sameUrl(recorded.url, address(request.url)) &&
            this.#headers.every((name) => sameHeader(name, recorded, request)) &&
            (this.#body ?? sameBody)(recorded.body, request.body)
        );
    }

    #sameUrl(recorded: string, asked: string): boolean {
        const [origin, path, query] = apart(recorded);
        const [askedOrigin, askedPath, askedQuery] = apart(asked);
        const templated = () =>
            this.#paths.some((template) => fits(template, path) && fits(template, askedPath));
        const keys = this.#query;
        return (
            covers(origin, askedOrigin) &&
            (covers(path, askedPath) || templated()) &&
            (keys === undefined
                ? covers(query, askedQuery)
                : keys.every((key) => sameEach(values(query, key), values(askedQuery, key))))
        );
    }
}

/** The origin, the path and the query of `url`. No path and `/` are one. */
function apart(url: string): [origin: string, path: string, query: string] {
    const [whole, query] = cut(url, '?') ?? [url, ''];
    const scheme = whole.indexOf('://');
    const slash = whole.indexOf('/', scheme === -1 ? 0 : scheme + 3);
    const at = slash === -1 ? whole.length : slash;
    const path = whole.slice(at);
    return [whole.slice(0, at), path === '' ? '/' : path, query];
}

/**
 * Whether `path` is one of `template`'s: as many segments, each text of the template in it as
 * written, and each parameter one character or more within its segment. Where a segment could be
 * read more than one way, `{a}-{b}` of `x-y-z`, each parameter takes as little as the rest lets it.
 * A path with a `.` or `..` segment, encoded or not, is none of the template's, as the template has
 * none.
 */
function fits(template: string, path: string): boolean {
    const [wanted, given] = [template.split('/'), path.split('/')];
    return (
        wanted.length === given.length &&
        !given.some(dot) &&
        wanted.every((segment, at) => fitsSegment(pieces(segment), String(given[at])))
    );
}

/** Whether `segment` is `.` or `..` as a URL reads it, where a `.` may be written `%2e`. */
function dot(segment: string): boolean {
    return /^(?:\.|%2e){1,2}$/i.test(segment);
}

/**
 * The texts of a segment of a template, around and between its parameters: one more than it has
 * parameters. A `{` that is not closed is text.
 */
function pieces(segment: string): [...string[], string] {
    const texts: string[] = [];
    let rest = segment;
    for (let open = rest.indexOf('{'); open >= 0; open = rest.indexOf('{')) {
        const close = rest.indexOf('}', open);
        if (close === -1) {
            break;
        }
        texts.push(rest.slice(0, open));
        rest = rest.slice(close + 1);
    }
    return [...texts, rest];
}

/** Whether `part` of a path is the segment of a template whose texts are `texts`. */
function fitsSegment(texts: readonly [...string[], string], part: string): boolean {
    const [first, ...after] = texts;
    if (!part.startsWith(first)) {
        return false;
    }
    let rest = part.slice(first.length);
    const last = after.at(-1);
    if (last === undefined) {
        return rest === '';
    }
    if (!rest.endsWith(last)) {
        return false;
    }
    rest = rest.slice(0, rest.length - last.length);
    for (const text of after.slice(0, -1)) {
        // A value is one character or more, and a character past U+FFFF is a pair of surrogates.
        // Where nothing is left, nothing more is found but the empty text between two parameters
        // side by side, and the last of them is left nothing.
        const one = (rest.codePointAt(0) ?? 0) > 0xffff ? 2 : 1;
        const found = rest.indexOf(text, one);
        if (found === -1) {
            return false;
        }
        rest = rest.slice(found + text.length);
    }
    return rest !== '';
}

/** Each value of `key` in `query`, decoded. */
function values(query: string, key: string): string[] {
    return formFields(query)
        .filter(([name]) => name === key)
        .map(([, value]) => value);
}

function sameEach(recorded: readonly string[], asked: readonly string[]): boolean {
    return (
        recorded.length === asked.length &&
        recorded.every((one, at) => covers(one, String(asked[at])))
    );
}

function sameHeader(name: string, recorded: Asked, request: Sent): boolean {
    const of = (headers: readonly (readonly [string, string])[]) =>
        headers.filter(([held]) => sameAscii(held, name)).map(([, value]) => value);
    return sameEach(of(recorded.headers), of(request.headers));
}

/** Whether `sent` is the `recorded` body, which any is where that was left out. */
function sameBody(recorded: Body, sent: Uint8Array): boolean {
    const bytes = bytesOf(recorded);
    if (bytes === undefined) {
        return true;
    }
    const [held, asked] = [textOf(bytes), textOf(sent)];
    if (held === undefined || asked === undefined) {
        return same(bytes, sent);
    }
    if (covers(held, asked)) {
        return true;
    }
    const [one, other] = [parsed(held), parsed(asked)];
    return one !== undefined && other !== undefined && says(one.value, other.value);
}

function isObject(value: unknown): value is Readonly<Record<string, unknown>> {
    return typeof value === 'object' && value !== null && !Array.isArray(value);
}

/** Whether `asked` says what `recorded` does. A marker that is a whole string also stands for what is no string. */
function says(recorded: unknown, asked: unknown): boolean {
    if (typeof recorded === 'string') {
        return typeof asked === 'string' ? covers(recorded, asked) : alone(recorded);
    }
    if (Array.isArray(recorded)) {
        return (
            Array.isArray(asked) &&
            recorded.length === asked.length &&
            recorded.every((one: unknown, at) => says(one, asked[at]))
        );
    }
    if (isObject(recorded)) {
        const names = Object.keys(recorded);
        return (
            isObject(asked) &&
            names.length === Object.keys(asked).length &&
            names.every((name) => Object.hasOwn(asked, name) && says(recorded[name], asked[name]))
        );
    }
    return recorded === asked;
}
