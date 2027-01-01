import { counts, jsonMembers, longerThan, lower, utf8 } from '@nightworksio/lunarlight-shared';
import { fromBase64 } from '@nightworksio/lunarlight-encoding';
import { UNCONNECTED, hasLogin, malformed } from '@nightworksio/lunarlight-http';
import { nearest } from '@nightworksio/lunarlight-named';
import { KindedError, type Message } from '@nightworksio/lunarlight-said';

import { type Body, Held, OMISSIONS } from './body.ts';
import {
    Answered,
    Asked,
    type Exchange,
    FAILURES,
    type Failure,
    type Header,
    type Recording,
    why,
} from './cassette.ts';
import * as messages from './messages.ts';
import { parsed } from './parse.ts';

/** The version of the format this reads and writes, and the only one it reads. */
export const VERSION = 1;

/** 16 MiB, the most bytes of UTF-8 a file has by default. */
export const BYTES: number = 16 << 20;

/**
 * How much of a cassette is read.
 *
 * A cassette is a file a test reads on every run, which someone else may have written, and it is
 * read whole into memory before a byte of it is replayed. So its length in bytes of UTF-8 is
 * bounded, and checked before it is decoded. A file past the bound is refused whole. By default
 * {@link BYTES}, as in Rust: a recording of a test's exchanges is some kilobytes, and a file past
 * this was most likely recorded by mistake. What a recorder hands over, and what `toJson` writes,
 * is read back within the default, so every recording reads within it.
 */
export class Limits {
    readonly #bytes: number;

    /**
     * Limits of at most `bytes` bytes of UTF-8 of a file read.
     *
     * @throws {RangeError} where the bound is not a whole number, or is negative
     */
    constructor(bytes: number = BYTES) {
        [this.#bytes] = counts(bytes);
    }

    /**
     * The same limits, reading at most `bytes` bytes of UTF-8 of a file.
     *
     * @throws {RangeError} where the bound is not a whole number, or is negative
     */
    bytes(bytes: number): Limits {
        return new Limits(bytes);
    }

    /** The most bytes of UTF-8 of a file that are read. */
    mostBytes(): number {
        return this.#bytes;
    }
}

/** What a part of a cassette has to be, by the name it has in every language. */
export type Wanted =
    | 'object'
    | 'list'
    | 'time'
    | 'failure'
    | 'answer'
    | 'method'
    | 'url'
    | 'milliseconds'
    | 'status'
    | 'final_status'
    | 'header'
    | 'no_length'
    | 'no_encoding'
    | 'true'
    | 'piece'
    | 'base64'
    | 'omitted'
    | 'body';

/** What each says, as a part of a sentence. */
const WANTED: Readonly<Record<Wanted, () => Message>> = {
    object: messages.wantedObject,
    list: messages.wantedList,
    time: messages.wantedTime,
    failure: messages.wantedFailure,
    answer: messages.wantedAnswer,
    method: messages.wantedMethod,
    url: messages.wantedUrl,
    milliseconds: messages.wantedMilliseconds,
    status: messages.wantedStatus,
    final_status: messages.wantedFinalStatus,
    header: messages.wantedHeader,
    no_length: messages.wantedNoLength,
    no_encoding: messages.wantedNoEncoding,
    true: messages.wantedTrue,
    piece: messages.wantedPiece,
    base64: messages.wantedBase64,
    omitted: messages.wantedOmitted,
    body: messages.wantedBody,
};

/** Why a cassette could not be read, by the kind it has in every language. */
export type ReadErrorKind = 'too_long' | 'not_json' | 'version' | 'invalid';

/**
 * Why a cassette could not be read.
 *
 * It says where, and never quotes the file: what does not belong in a cassette may be a credential.
 */
export class ReadError extends KindedError<ReadErrorKind> {
    override readonly name = 'ReadError';
    /** Where it is not what the schema says, as a path: `exchanges[0].request.url`. */
    readonly at: string | undefined;
    /** What it has to be, by its name. */
    readonly wanted: Wanted | undefined;
    /**
     * The version a file of another version says it is, where that is a whole number. A file of a
     * later version is told apart from one that is no cassette at all.
     */
    readonly found: number | undefined;
    /**
     * Where a name of the format is misspelt, the one it most likely meant. It is one of the
     * format's own names, so it quotes nothing of the file.
     */
    readonly meant: string | undefined;

    private constructor(
        kind: ReadErrorKind,
        message: Message,
        more: { at?: string; wanted?: Wanted; found?: number; meant?: string } = {},
    ) {
        super(kind, message);
        this.at = more.at;
        this.wanted = more.wanted;
        this.found = more.found;
        this.meant = more.meant;
    }

    /** The file is longer than its limits let a file be: `limit` bytes. */
    static tooLong(limit: number): ReadError {
        return new ReadError('too_long', messages.readTooLong(limit));
    }

    /** The file is not JSON. */
    static notJson(): ReadError {
        return new ReadError('not_json', messages.readNotJson());
    }

    /** The file is of the version `found`, or says none that is a whole number. */
    static version(found: number | undefined): ReadError {
        return found === undefined
            ? new ReadError('version', messages.readNoVersion(VERSION))
            : new ReadError('version', messages.readVersion(found, VERSION), { found });
    }

    /**
     * What is at `at` is not what the schema says: it has to be `wanted`, and where it is a
     * misspelt name of the format, `meant` is the one it most likely meant.
     */
    static invalid(at: string, wanted: Wanted, meant?: string): ReadError {
        const message = messages.readInvalid(at, WANTED[wanted]());
        return meant === undefined
            ? new ReadError('invalid', message, { at, wanted })
            : new ReadError('invalid', messages.readMeant(message, meant), { at, wanted, meant });
    }
}

/** A value in the file, and where it is. */
class At {
    readonly value: unknown;
    readonly path: string;

    constructor(value: unknown, path: string) {
        this.value = value;
        this.path = path;
    }

    wrong(wanted: Wanted): never {
        throw ReadError.invalid(this.path, wanted);
    }

    fields(): Readonly<Record<string, unknown>> {
        return jsonMembers(this.value) ?? this.wrong('object');
    }

    /** The field `name`, where there is one. */
    optional(name: string): At | undefined {
        const fields = this.fields();
        return Object.hasOwn(fields, name) ? this.#at(name, fields[name]) : undefined;
    }

    /** The field `name`. One that is missing is read as `null`, which no field may be. */
    field(name: string): At {
        return this.optional(name) ?? this.#at(name, null);
    }

    #at(name: string, value: unknown): At {
        return new At(value, this.path === '' ? name : `${this.path}.${name}`);
    }

    list<T>(item: (at: At) => T): T[] {
        const { value } = this;
        return Array.isArray(value)
            ? value.map((one: unknown, index) => item(new At(one, `${this.path}[${index}]`)))
            : this.wrong('list');
    }

    /** The text `read` makes something of. */
    text<T>(wanted: Wanted, read: (text: string) => T | undefined): T {
        const found = typeof this.value === 'string' ? read(this.value) : undefined;
        return found ?? this.wrong(wanted);
    }

    /**
     * One of `names`; where the text is none of them, the refusal names the one it most likely
     * meant.
     */
    name<T extends string>(wanted: Wanted, names: readonly T[]): T {
        const { value } = this;
        if (typeof value !== 'string') {
            return this.wrong(wanted);
        }
        const found = names.find((one) => one === value);
        if (found === undefined) {
            throw ReadError.invalid(this.path, wanted, nearest(value, names));
        }
        return found;
    }

    /** A whole number up to `most`. `200.0` is one: JavaScript writes no other. */
    number(wanted: Wanted, most: number): number {
        const { value } = this;
        return typeof value === 'number' && Number.isInteger(value) && value >= 0 && value <= most
            ? value
            : this.wrong(wanted);
    }
}

/**
 * The recording `json` holds, where it is within `limits`. Fields it does not know are passed over,
 * as the format asks. Its length is checked before it is decoded.
 */
export function read(json: string, limits: Limits = new Limits()): Recording {
    const most = limits.mostBytes();
    // A UTF-16 unit is at least one byte of UTF-8, so a text longer in units is longer in bytes.
    if (longerThan(json, most)) {
        throw ReadError.tooLong(most);
    }
    const document = parsed(json);
    if (document === undefined) {
        throw ReadError.notJson();
    }
    const { value } = document;
    const version = jsonMembers(value)?.['version'];
    if (version !== VERSION) {
        const whole = typeof version === 'number' && Number.isSafeInteger(version) && version >= 0;
        throw ReadError.version(whole ? version : undefined);
    }
    const file = new At(value, '');
    const recordedAt = file.optional('recorded_at')?.text('time', time);
    return { recordedAt, exchanges: file.field('exchanges').list(exchange) };
}

/** The first time a cassette holds: the first of the year 0, the first that four digits write. */
const EARLIEST = new Date(0).setUTCFullYear(0, 0, 1);

/**
 * The latest time a cassette holds, as the Rust crate's time holds one: the latest that is in the
 * year 9999 at every offset from UTC.
 */
const LATEST = Date.UTC(9999, 11, 30, 22);

/**
 * The time `text` names, where it is written as the format writes one, `2027-01-15T08:00:00Z`.
 *
 * Each field is read at its place, the time they make is written back, and only a text that is
 * what is written back is one: so a year of more or fewer than four digits, a sign, a fraction, an
 * offset, any other separator, or a field out of range, as a 30th of February or a 60th second, is
 * none, whatever a runtime's own reader of dates takes. Nor is a time before {@link EARLIEST} or
 * past {@link LATEST}, which {@link written} writes otherwise or the Rust crate does not hold.
 */
function time(text: string): Date | undefined {
    const field = (at: number, digits = 2) => Number(text.slice(at, at + digits));
    const date = new Date(0);
    date.setUTCFullYear(field(0, 4), field(5) - 1, field(8));
    date.setUTCHours(field(11), field(14), field(17));
    return writes(date) && written(date) === text ? date : undefined;
}

/** Whether the format writes `date`: not where it is none, or outside the years the format has. */
export function writes(date: Date): boolean {
    const moment = date.getTime();
    return moment >= EARLIEST && moment <= LATEST;
}

/** `date` as the format writes a time, in whole seconds. */
export function written(date: Date): string {
    const year = String(date.getUTCFullYear()).padStart(4, '0');
    return `${year}${date.toISOString().slice(-20, -5)}Z`;
}

function exchange(at: At): Exchange {
    const request = at.field('request');
    const [response, failure] = [at.optional('response'), at.optional('failure')];
    let answer: Answered | Failure;
    if (response !== undefined && failure === undefined) {
        answer = answered(response);
    } else if (response === undefined && failure !== undefined) {
        answer = failure.name('failure', FAILURES);
    } else {
        return at.wrong('answer');
    }
    const [headers, body] = message(request);
    const asked = request.field('method').text('method', method);
    const url = request.field('url').text('url', (one) => (isAddress(one) ? one : undefined));
    const latency = at.optional('latency_ms')?.number('milliseconds', 0xff_ff_ff_ff);
    // The format gains reasons as the http package does, and a reader that refused one it does not
    // know would refuse a file of its own version, so such a one is passed over, as a field it does
    // not know is. Beside any other answer it says nothing.
    const said = at.optional('unconnected')?.value;
    const unconnected = UNCONNECTED.find((one) => one === said);
    const made = { request: new Asked(asked, url, headers, body), answer, unconnected };
    return { ...made, unconnected: why(made), latencyMs: latency };
}

function answered(response: At): Answered {
    const status = response.field('status');
    const code = status.number('status', 0xffff);
    if (code < 200 || code > 999) {
        status.wrong('final_status');
    }
    const [headers, body] = message(response);
    return new Answered(code, headers, body);
}

function method(text: string): string | undefined {
    return /^[A-Z][A-Z-]*$/u.test(text) ? text : undefined;
}

/**
 * Whether `url` is absolute, with a host, and without a fragment, a space or a login, as the http
 * package finds one.
 */
export function isAddress(url: string): boolean {
    const scheme = /^https?:\/\//u.exec(url)?.[0];
    if (scheme === undefined) {
        return false;
    }
    const rest = url.slice(scheme.length);
    const host = rest.split(/[/?]/u, 1)[0];
    return host !== '' && !hasLogin(url) && !/[\0- #]/u.test(rest);
}

/** The headers and the body of a request or a response, which have to fit. */
function message(at: At): [Header[], Body] {
    const headers = at.field('headers');
    const lines = headers.list((line) => line.text('header', header));
    const [body, text] = readBody(at.field('body'));
    const has = (wanted: string) => lines.some(([name]) => lower(name) === wanted);
    const empty = 'bytes' in body && body.bytes.length === 0;
    if (has('content-length') && !empty) {
        headers.wrong('no_length');
    }
    if (has('content-encoding') && text && !empty) {
        headers.wrong('no_encoding');
    }
    return [lines, body];
}

/**
 * A header, as `Name: value`, where it is one a request or a response can carry, as RFC 9110 says
 * (http's `malformed`), and is not the `Transfer-Encoding` of a connection, which a cassette never
 * keeps. A character past ASCII is taken: a server may answer one, and a recording keep it.
 */
function header(line: string): Header | undefined {
    const at = line.indexOf(': ');
    const [name, value] = [line.slice(0, at), line.slice(at + 2)];
    return at !== -1 && malformed(name, value) === undefined && lower(name) !== 'transfer-encoding'
        ? [name, value]
        : undefined;
}

/** The body, and whether it was written as text. */
function readBody(at: At): [Body, boolean] {
    const flag = at.optional('scrubbed');
    if (flag !== undefined && flag.value !== true) {
        flag.wrong('true');
    }
    const scrubbed = flag !== undefined;
    const [form, ...others] = (['text', 'base64', 'omitted'] as const).filter(
        (one) => at.optional(one) !== undefined,
    );
    if (form === undefined || others.length > 0) {
        return at.wrong('body');
    }
    const held = at.field(form);
    if (form === 'text') {
        const parts = held.list((piece) =>
            piece.text('piece', (one) => (one === '' ? undefined : one)),
        );
        return [new Held(utf8(parts.join('')), scrubbed), true];
    }
    if (form === 'base64') {
        const bytes = held.text('base64', (one) => {
            const decoded = fromBase64(one);
            return decoded?.length === 0 ? undefined : decoded;
        });
        return [new Held(bytes, scrubbed), false];
    }
    const why = held.name('omitted', OMISSIONS);
    return [{ omitted: why }, false];
}
