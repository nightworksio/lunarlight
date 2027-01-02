import { cut, jsonMembers, same, sameAscii, textOf } from '@nightworksio/lunarlight-shared';
import { Form } from '@nightworksio/lunarlight-http';

import { type Body, bytesOf } from './body.ts';
import { type Asked, address } from './cassette.ts';
import { alone, covers } from './marker.ts';
import { parsed } from './parse.ts';
import type { Sent } from './sent.ts';
import { type Segment, segments } from './template.ts';

/** No templates and no headers: a list that can hold nothing else. */
const NONE: readonly never[] = [];

/** Whether a body that was sent is the one that was recorded, as a test decides it. */
export type SameBody = (recorded: Body, sent: Uint8Array) => boolean;

/**
 * A request that was sent, whose body is read as JSON at most once, however many exchanges it is
 * compared with.
 *
 * @internal
 */
export class Compared {
    readonly request: Sent;
    #json: { readonly read: ReturnType<typeof parsed> } | undefined;

    constructor(request: Sent) {
        this.request = request;
    }

    /** What `text`, which its body is, says as JSON. */
    json(text: string): ReturnType<typeof parsed> {
        this.#json ??= { read: parsed(text) };
        return this.#json.read;
    }
}

/**
 * When a request is the one that was recorded.
 *
 * The rules are the test's and not the file's: which difference matters depends on what is tested.
 * Without any, a request is the same where its method, its URL and its body are, and no header is
 * compared. A marker in what was recorded stands for any text, and two bodies of JSON are the same
 * where they say the same. Each method gives other rules, and leaves these as they are.
 */
export class Matching {
    readonly #written: readonly string[];
    readonly #paths: readonly (readonly Segment[])[];
    readonly #query: readonly string[] | undefined;
    readonly #headers: readonly string[];
    readonly #body: SameBody | undefined;

    /**
     * Rules that take two paths for the same where both fit one of `paths`, compare the query by the
     * values of `query` alone, compare `headers`, and compare bodies by `body`, as the method of
     * each says.
     *
     * @throws {TemplateError} where one of `paths` is no template, as {@link Matching.path} says
     */
    constructor(
        paths: readonly string[] = NONE,
        query?: readonly string[],
        headers: readonly string[] = NONE,
        body?: SameBody,
    ) {
        this.#written = paths;
        this.#paths = paths.map(segments);
        this.#query = query;
        this.#headers = headers;
        this.#body = body;
    }

    /**
     * Also takes two paths for the same where both fit `template`, in which `{id}` is any one
     * character or more within its segment. A template is read as the Rust crate reads one: it
     * starts with `/`, holds outside its parameters only what a path segment holds as it is, has no
     * `.`, `..` or empty segment but the last, and names each parameter once, closed, unnested and
     * parted from the next by text.
     *
     * @throws {TemplateError} where `template` is no template, of the kind the Rust crate names
     */
    path(template: string): Matching {
        return new Matching([...this.#written, template], this.#query, this.#headers, this.#body);
    }

    /**
     * Compares the query by the values of `keys` alone, in whatever order the keys are and however
     * the values are encoded. Without keys it is not compared. Each query is read as a form is,
     * within a form's own limits: a mebibyte and a thousand fields. A request whose query is more,
     * or recorded with more, is not the same as any.
     */
    query(keys: readonly string[]): Matching {
        return new Matching(this.#written, [...keys], this.#headers, this.#body);
    }

    /** Also compares the header `name`, every value of it. */
    header(name: string): Matching {
        return new Matching(this.#written, this.#query, [...this.#headers, name], this.#body);
    }

    /** Compares two bodies by `same`, which is given the recorded one and what was sent. */
    body(same: SameBody): Matching {
        return new Matching(this.#written, this.#query, this.#headers, same);
    }

    /** Whether `request` is the one `recorded` was. */
    matches(recorded: Asked, request: Sent): boolean {
        return this.same(recorded, new Compared(request));
    }

    /** @internal The same of a request that is compared with one exchange after another. */
    same(recorded: Asked, sent: Compared): boolean {
        const { request } = sent;
        return (
            recorded.method === request.method &&
            this.#sameUrl(recorded.url, address(request.url)) &&
            this.#headers.every((name) => sameHeader(name, recorded, request)) &&
            (this.#body === undefined
                ? sameBody(recorded.body, sent)
                : this.#body(recorded.body, request.body))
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
            (keys === undefined ? covers(query, askedQuery) : sameQuery(keys, query, askedQuery))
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

/** What the rest of a path does not hold: an empty segment that is not its last. */
const PARTED = /(?:^\/)|\/\//;

/**
 * Whether `path` is one of `template`'s: as many segments, each text of the template in it as
 * written, and each parameter one character or more within its segment. Where a segment could be
 * read more than one way, `{a}-{b}` of `x-y-z`, each parameter takes as little as the rest lets it.
 * A last segment `{+name}` takes one segment or more, none empty but the last. A path with a `.` or `..` segment, encoded or not, is none of the template's, as the template has
 * none.
 */
function fits(template: readonly Segment[], path: string): boolean {
    const given = path.slice(1).split('/');
    if (given.some(dot)) {
        return false;
    }
    if (template.some(({ rest }) => rest)) {
        // What is left after the segments before the last is its part.
        given.push(given.splice(template.length - 1).join('/'));
    }
    return (
        given.length === template.length &&
        template.every(({ texts, rest }, at) => {
            const part = String(given[at]);
            return !(rest && PARTED.test(part)) && fitsSegment(texts, part);
        })
    );
}

/** Whether `segment` is `.` or `..` as a URL reads it, where a `.` may be written `%2e`. */
function dot(segment: string): boolean {
    return /^(?:\.|%2e){1,2}$/i.test(segment);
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
        // A value is one character or more, and the text after it is ASCII and holds one, so it is
        // looked for from the second code unit on, even where the value starts with a pair of
        // surrogates.
        const found = rest.indexOf(text, 1);
        if (found === -1) {
            return false;
        }
        rest = rest.slice(found + text.length);
    }
    return rest !== '';
}

/**
 * Whether each of `keys` has the values in the query `asked` that it has in the query `recorded`,
 * in their order.
 *
 * Each query is read once, as a form is, within a form's own limits. One longer, or of more fields,
 * than those read is not read, and no request is the same as another where either's query is not
 * read.
 */
function sameQuery(keys: readonly string[], recorded: string, asked: string): boolean {
    try {
        const held = Form.read(recorded);
        const sent = Form.read(asked);
        return keys.every((key) => sameEach(values(held, key), values(sent, key)));
    } catch {
        return false;
    }
}

/**
 * Each value of `key` in `query`, decoded. A value may be a token, so it stays the form's secret,
 * and is read where it is.
 */
function values(query: Form, key: string): string[] {
    return query.all(key).map((value) => value.expose());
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
function sameBody(recorded: Body, sent: Compared): boolean {
    const bytes = bytesOf(recorded);
    if (bytes === undefined) {
        return true;
    }
    const [held, asked] = [textOf(bytes), textOf(sent.request.body)];
    if (held === undefined || asked === undefined) {
        return same(bytes, sent.request.body);
    }
    if (covers(held, asked)) {
        return true;
    }
    const other = sent.json(asked);
    if (other === undefined) {
        return false;
    }
    const one = parsed(held);
    return one !== undefined && says(one.value, other.value);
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
    const fields = jsonMembers(recorded);
    if (fields !== undefined) {
        const names = Object.keys(fields);
        const other = jsonMembers(asked);
        return (
            other !== undefined &&
            names.length === Object.keys(other).length &&
            names.every((name) => Object.hasOwn(other, name) && says(fields[name], other[name]))
        );
    }
    return recorded === asked;
}
