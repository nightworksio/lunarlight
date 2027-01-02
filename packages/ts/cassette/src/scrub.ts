import { hex } from '@nightworksio/lunarlight-encoding';
import { append, sameAscii, textOf, thrownAs, utf8 } from '@nightworksio/lunarlight-shared';
import { Gate, type Options, Redactor, spellings } from '@nightworksio/lunarlight-redact';
import type { Said, Says, Message as Told } from '@nightworksio/lunarlight-said';
import { inspectedAs, Secret } from '@nightworksio/lunarlight-secret';

import { type Body, Held, bytesOf } from './body.ts';
import { Answered, Asked, type Exchange, type Header, type Recording } from './cassette.ts';
import { carries, held, masked, withholds } from './credentials.ts';
import { Cassette } from './file.ts';
import { Given, type Ids } from './ids.ts';
import { type Rewrite, rewritten as rewrittenJson } from './json.ts';
import { type Place, leaks, listed } from './leak.ts';
import { Marked, REDACTED, alone, outside } from './marker.ts';
import * as messages from './messages.ts';
import { parsed } from './parse.ts';

/** No secrets: a list that can hold nothing else. */
const NONE: readonly never[] = [];

/**
 * The response headers that are kept: those that say something about the answer itself. Most
 * others are of the servers it came through, and change with every answer.
 */
export const KEPT: readonly string[] = [
    'allow',
    'content-encoding',
    'content-type',
    'deprecation',
    'etag',
    'last-modified',
    'link',
    'location',
    'retry-after',
    'set-cookie',
    'sunset',
    'www-authenticate',
];

/**
 * The first bytes of a compressed container, in hexadecimal: gzip, zlib at each level, zip (a file,
 * an empty archive and a spanned one), zstd, xz, bzip2 and 7-Zip. The gate reads no compressed
 * text, so a body that is no text and opens with one of them is left out whole, whatever its
 * headers say.
 */
export const COMPRESSED_MAGIC: readonly string[] = [
    '1f8b',
    '7801',
    '785e',
    '789c',
    '78da',
    '504b0304',
    '504b0506',
    '504b0708',
    '28b52ffd',
    'fd377a585a00',
    '425a68',
    '377abcaf271c',
];

/**
 * The media types of a compressed container, brotli's among them, which opens with no bytes of its
 * own. A body sent as one of them is left out whole, as one with a `Content-Encoding` is.
 */
export const COMPRESSED_TYPES: readonly string[] = [
    'application/gzip',
    'application/x-gzip',
    'application/zip',
    'application/x-zip-compressed',
    'application/zstd',
    'application/x-xz',
    'application/x-bzip2',
    'application/x-brotli',
    'application/x-compress',
    'application/x-7z-compressed',
];

/** The longest body that is kept, in bytes, unless a {@link Scrub} says otherwise. */
export const MOST_BODY_BYTES: number = 1 << 20;

/**
 * The fewest characters a value the rules take out of a request's URL has for it to be looked for
 * in the rest of the recording.
 *
 * Every value the rules take out of a URL is a credential to them, but a short one is also a word, a
 * number or an id that a body holds for other reasons: `?code=12` would take every `12` out of the
 * answer, and the gate would refuse a recording for each `12` it still holds in any spelling. A
 * password is told by how it reads from 8 characters on, and a token is longer than that, so 8 is
 * where a value is worth looking for elsewhere. Shorter ones are still taken out of the URL itself.
 */
export const SHORTEST_FROM_URL = 8;

/** Why a recording is not handed over, by the kind it has in every language. */
export type RefusedKind = 'leak' | 'rules' | 'format';

/**
 * Why a recording is not handed over: a credential is still in it, the rules of the redactor are
 * not ones it can be made of, or it is nothing a reader takes. It says where, and never what.
 */
export class Refused extends Error implements Says {
    override readonly name = 'Refused';
    /** What it says, in no language. */
    readonly said: Said;
    readonly kind: RefusedKind;
    /** Each place that still holds a credential. */
    readonly places: readonly Place[];

    /** @internal */
    constructor(kind: RefusedKind, message: Told, places: readonly Place[] = []) {
        super(message.english);
        this.said = message.said;
        this.kind = kind;
        this.places = Object.freeze([...places]);
    }

    /** A refusal for the credentials still in each of `places`. */
    static leak(places: readonly Place[]): Refused {
        return new Refused('leak', messages.refusedLeak(listed(places)), places);
    }
}

/** Something to write in place of a text, which is held as a secret. */
class Replacement {
    readonly #from: string;
    readonly to: string;

    constructor(from: string, to: string) {
        this.#from = from;
        this.to = to;
    }

    in(text: string): string {
        return text.replaceAll(this.#from, this.to);
    }
}

/**
 * What a recording keeps, and what it replaces, before it is written.
 *
 * It starts with all that is known to be a credential: what the redactor removes, what the headers
 * for one carry, and every secret the recorder was told of. Each method gives another scrub, and
 * leaves this one as it is.
 */
export class Scrub {
    readonly #redact: Options;
    readonly #secrets: readonly string[];
    readonly #replace: readonly Replacement[];
    readonly #ids: Ids | undefined;
    readonly #headers: readonly string[];
    readonly #shown: readonly string[];
    readonly #longest: number;

    constructor(
        redact: Options = {},
        secrets: readonly string[] = NONE,
        replace: readonly Replacement[] = [],
        ids?: Ids,
        headers: readonly string[] = KEPT,
        longest: number = MOST_BODY_BYTES,
        shown: readonly string[] = [],
    ) {
        this.#redact = redact;
        this.#secrets = secrets;
        this.#replace = replace;
        this.#ids = ids;
        this.#headers = headers;
        this.#longest = longest;
        this.#shown = shown;
    }

    #with(change: {
        redact?: Options;
        secrets?: readonly string[];
        replace?: readonly Replacement[];
        ids?: Ids;
        headers?: readonly string[];
        longest?: number;
        shown?: readonly string[];
    }): Scrub {
        return new Scrub(
            change.redact ?? this.#redact,
            change.secrets ?? this.#secrets,
            change.replace ?? this.#replace,
            change.ids ?? this.#ids,
            change.headers ?? this.#headers,
            change.longest ?? this.#longest,
            change.shown ?? this.#shown,
        );
    }

    /** Removes what a redactor of `rules` does. Its marker and its known values are the scrub's own. */
    redacting(rules: Options): Scrub {
        return this.#with({ redact: rules });
    }

    /**
     * Also removes `secrets`, and refuses a recording that still holds one: for what the process
     * knows and the recorder does not send.
     */
    knowing(secrets: Iterable<string>): Scrub {
        return this.#with({ secrets: [...this.#secrets, ...secrets] });
    }

    /** Writes `to` wherever `from` is. */
    replacing(from: string, to: string): Scrub {
        return this.#with({ replace: [...this.#replace, new Replacement(from, to)] });
    }

    /** Renumbers `ids`, other than those {@link replacing} writes. */
    renumbering(ids: Ids): Scrub {
        return this.#with({ ids });
    }

    /** Also keeps the response header `name`. */
    keeping(name: string): Scrub {
        return this.#with({ headers: [...this.#headers, name] });
    }

    /**
     * Keeps the value of the header `name` as it is, though its name says it carries a credential: a
     * webhook's signature that a replay checks. Its value is then no secret the gate looks for
     * elsewhere either.
     */
    showing(name: string): Scrub {
        return this.#with({ shown: [...this.#shown, name] });
    }

    /** Leaves out a body that is longer than `bytes`. */
    atMost(bytes: number): Scrub {
        return this.#with({ longest: bytes });
    }

    /**
     * What it keeps and how, and nothing of the secrets it knows or the texts it replaces: what a
     * log of it shows, as its JSON and as what Node's inspector prints.
     */
    toJSON(): object {
        return {
            keys: this.#redact.keys ?? null,
            shapes: this.#redact.shapes ?? null,
            ids: this.#ids ?? null,
            headers: this.#headers,
            shown: this.#shown,
            longest: this.#longest,
        };
    }

    /**
     * `recording`, scrubbed: for one that was recorded elsewhere, or before these rules.
     *
     * What is removed is looked for before anything is replaced as well as after, because a secret
     * with other digits in it is found by nobody.
     *
     * @throws {@link Refused} where a credential is left in it, or the rules are none.
     */
    scrubbed(recording: Recording): Cassette {
        // A blank one is in every text: it has no spellings, and the gate leaves it out.
        const secrets = [...this.#secrets, ...credentialsIn(recording, this.#shown)];
        const rules: Options = { ...this.#redact, marker: REDACTED };
        // What the rules take out of a request's URL is looked for in every exchange: an answer
        // before it may have handed the URL out.
        append(secrets, fromUrls(knowing(rules, secrets), recording));
        const gate = ruled(() => new Gate(secrets.map((secret) => new Secret(secret))));
        const redact = new Redact(knowing(rules, secrets), this.#shown);
        const redacted = each(recording, (exchange) => this.#redacted(exchange, redact, gate));
        passes(gate, redacted, this.#shown);
        const replace = new Replace(
            this.#replace,
            this.#ids === undefined
                ? undefined
                : new Given(
                      this.#ids,
                      this.#replace.map(({ to }) => to),
                  ),
        );
        const replaced = each(redacted, (exchange) => rewritten(exchange, replace));
        passes(gate, replaced, this.#shown);
        return replaced;
    }

    /** `exchange` without its credentials, and without what is not kept. */
    #redacted(exchange: Exchange, by: Redact, gate: Gate): Exchange {
        const { request, answer } = exchange;
        const headers = request.headers.filter((header) => !ofTheWire(header));
        const kept: Exchange = {
            ...exchange,
            request: new Asked(
                request.method,
                request.url,
                headers,
                this.#keep(headers, request.body, gate),
            ),
            answer: typeof answer === 'string' ? answer : this.#answered(answer, gate),
        };
        return rewritten(kept, by);
    }

    #answered(answer: Answered, gate: Gate): Answered {
        const headers = answer.headers.filter(
            (header) =>
                !ofTheWire(header) && this.#headers.some((name) => sameAscii(name, header[0])),
        );
        return new Answered(answer.status, headers, this.#keep(headers, answer.body, gate));
    }

    /**
     * `body`, or why it is left out: it is too long, or a secret in it cannot be taken out or seen:
     * it is compressed, as a header says or as its first bytes do.
     */
    #keep(headers: readonly Header[], body: Body, gate: Gate): Body {
        const bytes = bytesOf(body);
        if (bytes === undefined) {
            return body;
        }
        if (bytes.length > this.#longest) {
            return { omitted: 'too_long' };
        }
        const text = textOf(bytes) !== undefined;
        const compressed =
            headers.some(
                ([name, value]) =>
                    sameAscii(name, 'content-encoding') ||
                    (sameAscii(name, 'content-type') && compressedType(value)),
            ) ||
            (!text && compressedBytes(bytes));
        return bytes.length > 0 && (compressed || (!text && gate.finds(bytes)))
            ? { omitted: 'secret' }
            : body;
    }
}

inspectedAs(Scrub, 'Scrub', (scrub) => scrub.toJSON());

/** Whether the media type `value` of a `Content-Type` is that of a compressed container. */
function compressedType(value: string): boolean {
    const essence = String(value.split(';')[0]).trim();
    return COMPRESSED_TYPES.some((one) => sameAscii(one, essence));
}

/** Whether `bytes` open with the first bytes of a compressed container. */
function compressedBytes(bytes: Uint8Array): boolean {
    return COMPRESSED_MAGIC.some((magic) => hex(bytes.subarray(0, magic.length / 2)) === magic);
}

/** Throws where `gate` finds a credential in `recording`, but in the headers `shown`. */
function passes(gate: Gate, recording: Recording, shown: readonly string[]): void {
    const places = leaks(gate, recording, shown);
    if (places.length > 0) {
        throw Refused.leak(places);
    }
}

/** What `make` makes, where the rules it is made of can be kept. */
function ruled<Made>(make: () => Made): Made {
    try {
        return make();
    } catch (error) {
        // A rule is refused with a `RuleError`, and a count that is none with a `RangeError`.
        throw new Refused('rules', messages.refusedRules(thrownAs(error, Error).message));
    }
}

/**
 * A redactor of `rules` that also removes each of `secrets` as it may be written in a text: as it is,
 * escaped as a URL, a form or JSON escapes it, and in each of redact's spellings. What is written in
 * another way is for the gate to find.
 */
function knowing(rules: Options, secrets: readonly string[]): Redactor {
    const known = secrets.flatMap(spelled).map((value) => ({ value }));
    return ruled(() => new Redactor({ ...rules, known }));
}

/**
 * What `redactor` takes out of the URL of each request of `recording`, around the markers in it, of
 * {@link SHORTEST_FROM_URL} characters or more, each once.
 */
function fromUrls(redactor: Redactor, recording: Recording): string[] {
    const taken = recording.exchanges.flatMap(({ request }) =>
        new Marked(request.url).around.flatMap((piece) => redactor.taken(piece)),
    );
    const long = taken
        .map((secret) => secret.expose())
        .filter((value) => Array.from(value).length >= SHORTEST_FROM_URL);
    return [...new Set(long)];
}

/** Whether a header says how long a body was, or how it was sent, and so nothing of the body. */
function ofTheWire([name, value]: Header): boolean {
    return (
        sameAscii(name, 'content-length') ||
        sameAscii(name, 'transfer-encoding') ||
        (sameAscii(name, 'content-encoding') && sameAscii(value, 'identity'))
    );
}

/**
 * `secret` in each of redact's spellings, which a redactor looks for beside its escapes. What is
 * written in another way is for the gate to find.
 */
function spelled(secret: string): string[] {
    return spellings(new Secret(secret)).map((spelling) => spelling.expose());
}

/**
 * The credentials the headers of `recording` carry, which may be in a body as well, but for those of
 * the headers `shown`.
 */
function credentialsIn(recording: Recording, shown: readonly string[]): string[] {
    return recording.exchanges.flatMap(({ request, answer }) =>
        [...request.headers, ...(typeof answer === 'string' ? [] : answer.headers)]
            .filter(([name]) => carries(name, shown))
            .flatMap(([name, value]) => held(name, value)),
    );
}

function each(recording: Recording, change: (exchange: Exchange) => Exchange): Cassette {
    return new Cassette(recording.exchanges.map(change), recording.recordedAt);
}

/** How a rewrite reads what is not a body. */
interface Message extends Rewrite {
    /** A URL or the value of a header, which may have named markers in it. */
    line(text: string): string;
    header(name: string, value: string): string;
}

/** `exchange` as `by` rewrites it, in the order it reads in. */
function rewritten(exchange: Exchange, by: Message): Exchange {
    const { request, answer } = exchange;
    const asked = new Asked(
        request.method,
        by.line(request.url),
        headers(request.headers, by),
        body(request.body, by),
    );
    return {
        ...exchange,
        request: asked,
        answer:
            typeof answer === 'string'
                ? answer
                : new Answered(answer.status, headers(answer.headers, by), body(answer.body, by)),
    };
}

function headers(all: readonly Header[], by: Message): Header[] {
    return all.map(([name, value]) => [name, by.header(name, value)]);
}

/** A body that is no text is left as it is. */
function body(written: Body, by: Message): Body {
    const bytes = bytesOf(written);
    const text = bytes === undefined ? undefined : textOf(bytes);
    if (text === undefined) {
        return written;
    }
    const next = rewrittenJson(text, by) ?? by.text(text);
    return next === text ? written : new Held(utf8(next), true);
}

/**
 * Takes the credentials out.
 *
 * A list of a thousand notes has the same names a thousand times, so what was made of a text is
 * remembered.
 */
class Redact implements Message {
    readonly #redactor: Redactor;
    readonly #texts = new Map<string, string>();
    /** Whether what is under a name is a credential, as far as the name says. */
    readonly #names = new Map<string, boolean>();
    /** The headers a test keeps as they are. */
    readonly #shown: readonly string[];

    constructor(redactor: Redactor, shown: readonly string[]) {
        this.#redactor = redactor;
        this.#shown = shown;
    }

    /**
     * Whether `value` goes whole, for being under `name`, or for holding more values than a
     * redactor reads: what was not read is not written.
     */
    #under(name: string, value: unknown): boolean {
        let member: Record<string, unknown>;
        try {
            member = this.#redactor.value({ [name]: value }) as Record<string, unknown>;
        } catch {
            return true;
        }
        return Object.values(member).includes(REDACTED);
    }

    /**
     * `text`, which is no JSON document. A line of it may hold one from its first `{` or `[` on, as
     * in a stream of events.
     */
    #redacted(text: string): string {
        const lines = text.split(/(?<=\n)/u).map((line) => {
            const from = line.search(/[{[]/);
            const held = line.slice(from);
            return from === -1
                ? line
                : `${line.slice(0, from)}${rewrittenJson(held, this) ?? held}`;
        });
        return this.#redactor.text(lines.join(''));
    }

    /** A string may hold a document of its own. A marker is put into one as JSON, which text is not. */
    text(text: string): string {
        const known = this.#texts.get(text);
        if (known !== undefined) {
            return known;
        }
        const redacted = rewrittenJson(text, this) ?? this.#redacted(text);
        this.#texts.set(text, redacted);
        return redacted;
    }

    /**
     * The name is asked about first, because it alone says no of most. Where it says yes the value
     * may still say no: `"pass": "ok"` is no password.
     */
    takes(name: string, raw: string): boolean {
        return this.announces(name) && this.#under(name, parsed(raw)?.value ?? null);
    }

    announces(name: string): boolean {
        const known = this.#names.get(name);
        if (known !== undefined) {
            return known;
        }
        // A value that says nothing of itself, so that the name alone is judged: the same one
        // the crate asks with.
        const announces = withholds(name) || this.#under(name, 'a value');
        this.#names.set(name, announces);
        return announces;
    }

    line(text: string): string {
        return outside(text, (piece) => this.#redactor.text(piece));
    }

    /** A header a test shows is kept but for the secrets known to be in it. */
    header(name: string, value: string): string {
        if (carries(name, this.#shown)) {
            return masked(name, value);
        }
        const shown = this.#shown.some((one) => sameAscii(one, name));
        return !shown && !alone(value) && this.takes(name, JSON.stringify(value))
            ? REDACTED
            : this.line(value);
    }
}

/** Writes other names and other ids. */
class Replace implements Message {
    readonly #pairs: readonly Replacement[];
    readonly #ids: Given | undefined;

    constructor(pairs: readonly Replacement[], ids: Given | undefined) {
        this.#pairs = pairs;
        this.#ids = ids;
    }

    text(text: string): string {
        return outside(text, (piece) => {
            const replaced = this.#pairs.reduce((written, pair) => pair.in(written), piece);
            return this.#ids?.renumbered(replaced) ?? replaced;
        });
    }

    takes(): boolean {
        return false;
    }

    announces(): boolean {
        return false;
    }

    line(text: string): string {
        return this.text(text);
    }

    header(_: string, value: string): string {
        return this.text(value);
    }
}
