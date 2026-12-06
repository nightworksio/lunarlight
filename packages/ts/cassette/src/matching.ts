import { same, textOf } from '@nightworksio/lunarlight-bytes';

import { type Body, bytesOf } from './body.ts';
import { formPairs } from './bytes.ts';
import { type Asked, address } from './cassette.ts';
import { alone, covers } from './marker.ts';
import { parsed } from './parse.ts';
import type { Sent } from './sent.ts';
import { sameName } from './text.ts';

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
        paths: readonly string[] = [],
        query?: readonly string[],
        headers: readonly string[] = [],
        body?: SameBody,
    ) {
        this.#paths = paths;
        this.#query = query;
        this.#headers = headers;
        this.#body = body;
    }

    /** Also takes two paths for the same where both fit `template`, in which `{id}` is any one segment. */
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
    const mark = url.indexOf('?');
    const [whole, query] = mark < 0 ? [url, ''] : [url.slice(0, mark), url.slice(mark + 1)];
    const scheme = whole.indexOf('://');
    const host = scheme < 0 ? 0 : scheme + 3;
    const slash = whole.indexOf('/', host);
    const at = slash < 0 ? whole.length : slash;
    const path = whole.slice(at);
    return [whole.slice(0, at), path === '' ? '/' : path, query];
}

function fits(template: string, path: string): boolean {
    const [wanted, given] = [template.split('/'), path.split('/')];
    return (
        wanted.length === given.length &&
        wanted.every(
            (part, at) => part === given[at] || (part.startsWith('{') && part.endsWith('}')),
        )
    );
}

/** Each value of `key` in `query`, decoded. */
function values(query: string, key: string): string[] {
    return formPairs(query)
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
        headers.filter(([held]) => sameName(held, name)).map(([, value]) => value);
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
