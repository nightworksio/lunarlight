// A form posted as `multipart/form-data` (RFC 7578): its parts, each a field's value or a file,
// read whole from a body within bounds, with the boundary rules of RFC 2046 §5.1, as the Rust
// crate's `multipart` module reads it.
//
// A body is read one way, and what is not written as the two RFCs write it is refused by its kind
// and its place, never repaired. A line ends in CR LF and nothing else, and the boundary is found at
// the start of a line alone. What follows it is the line's end, which starts a part, or `--`, which
// ends the body: anything else, padding among it, is refused, as a reader that takes the line as
// content and one that takes it as a boundary would part ways there. What comes before the first
// boundary and after the last is passed over, and a boundary after the last is refused.
//
// A field's name and a file's name are text a stranger wrote, held as sent and meaning no path. A
// quoted name is read as a browser writes one: `%22` is a `"`, `%0D` a carriage return and `%0A` a
// line feed, and every other character is itself. The `filename*` of RFC 8187 is not read, as
// RFC 7578 §4.2 says it must not be sent in a form: a part that has it, or any other parameter with
// a `*` in its name, is refused.

import {
    byteLength,
    counts,
    cut,
    holdsControl,
    lower,
    textOf,
    trimmed,
    utf8,
} from '@nightworksio/lunarlight-shared';

import { isToken, parameterIn, tokenAt } from './field.ts';
import { MediaType } from './media.ts';

/** The media type of a form posted in parts, without its boundary. */
export const MULTIPART_TYPE = 'multipart/form-data';

/** The most bytes of a body that are read by default: 32 mebibytes, the most a request sends. */
export const MULTIPART_BYTES: number = 32 * 1024 * 1024;

/** The most parts that are read by default: a thousand, as a form's fields are bounded. */
export const MULTIPART_PARTS = 1000;

/** The most bytes of one part's headers that are read by default: eight kibibytes. */
export const MULTIPART_HEADER_BYTES: number = 8 * 1024;

/** The most bytes of one part's content that are read by default: as many as of the whole body. */
export const MULTIPART_PART_BYTES: number = MULTIPART_BYTES;

/** The most bytes of a part's name that are read by default. */
export const MULTIPART_NAME_BYTES = 256;

/** The most characters of a boundary (RFC 2046 §5.1.1). */
export const BOUNDARY_BYTES = 70;

/** What a line's end is. */
const LINE_END = utf8('\r\n');

/** The carriage return a line's end starts with. */
const CR = 0x0d;

/** What ends a part's headers: the end of the last of them, and an empty line. */
const HEADERS_END = utf8('\r\n\r\n');

/** What stands before a boundary, and after the last. */
const DASHES = utf8('--');

/**
 * How much of a body is read: its bytes, its parts, and of each part its headers, its content and
 * its name. Each is checked before the work it bounds.
 *
 * `new MultipartLimits()` gives the reader's own, and each method that sets a bound answers new
 * limits.
 */
export class MultipartLimits {
    readonly #bytes: number;
    readonly #parts: number;
    readonly #headerBytes: number;
    readonly #partBytes: number;
    readonly #nameBytes: number;

    /**
     * At most `bytes` bytes of a body, `parts` parts, and of one part `headerBytes` bytes of
     * headers, `partBytes` bytes of content and `nameBytes` bytes of its name.
     *
     * @throws {RangeError} where a bound is not a whole number, or is negative
     */
    constructor(
        bytes: number = MULTIPART_BYTES,
        parts: number = MULTIPART_PARTS,
        headerBytes: number = MULTIPART_HEADER_BYTES,
        partBytes: number = MULTIPART_PART_BYTES,
        nameBytes: number = MULTIPART_NAME_BYTES,
    ) {
        [this.#bytes, this.#parts, this.#headerBytes, this.#partBytes, this.#nameBytes] = counts(
            bytes,
            parts,
            headerBytes,
            partBytes,
            nameBytes,
        );
    }

    /** The same limits, reading at most `bytes` bytes of a body: a `RangeError` where it is no count. */
    bytes(bytes: number): MultipartLimits {
        const [parts, headers, part, name] = this.#rest();
        return new MultipartLimits(bytes, parts, headers, part, name);
    }

    /** The same limits, reading at most `parts` parts: a `RangeError` where it is no count. */
    parts(parts: number): MultipartLimits {
        const [, headers, part, name] = this.#rest();
        return new MultipartLimits(this.#bytes, parts, headers, part, name);
    }

    /** The same limits, reading at most `bytes` bytes of one part's headers. */
    headerBytes(bytes: number): MultipartLimits {
        const [parts, , part, name] = this.#rest();
        return new MultipartLimits(this.#bytes, parts, bytes, part, name);
    }

    /** The same limits, reading at most `bytes` bytes of one part's content. */
    partBytes(bytes: number): MultipartLimits {
        const [parts, headers, , name] = this.#rest();
        return new MultipartLimits(this.#bytes, parts, headers, bytes, name);
    }

    /** The same limits, reading at most `bytes` bytes of a part's name, in UTF-8. */
    nameBytes(bytes: number): MultipartLimits {
        const [parts, headers, part] = this.#rest();
        return new MultipartLimits(this.#bytes, parts, headers, part, bytes);
    }

    /** The most bytes of a body that are read. */
    mostBytes(): number {
        return this.#bytes;
    }

    /** The most parts that are read. */
    mostParts(): number {
        return this.#parts;
    }

    /** The most bytes of one part's headers that are read. */
    mostHeaderBytes(): number {
        return this.#headerBytes;
    }

    /** The most bytes of one part's content that are read. */
    mostPartBytes(): number {
        return this.#partBytes;
    }

    /** The most bytes of a part's name that are read. */
    mostNameBytes(): number {
        return this.#nameBytes;
    }

    /** Every bound but the body's bytes, in the order the constructor takes them. */
    #rest(): readonly [number, number, number, number] {
        return [this.#parts, this.#headerBytes, this.#partBytes, this.#nameBytes];
    }
}

/** Why a body is not read, or a part not answered, by its name in every language. */
export type MultipartKind =
    | 'too_long'
    | 'unopened'
    | 'delimiter'
    | 'after_close'
    | 'too_many'
    | 'header_too_long'
    | 'header'
    | 'disposition'
    | 'name_too_long'
    | 'part_too_long'
    | 'unclosed'
    | 'repeated';

const SAYS: Readonly<Record<MultipartKind, string>> = {
    too_long: 'the body is longer than is read',
    unopened: 'no line of the body is its boundary',
    delimiter: 'a line of the boundary neither starts a part nor ends the body',
    after_close: 'a line of the boundary follows the one that ends the body',
    too_many: 'the body holds more parts than are read',
    header_too_long: "a part's headers are longer than are read",
    header: "a line of a part's headers is no header",
    disposition: 'a part has no one Content-Disposition of form-data that names it once',
    name_too_long: "a part's name is longer than is read",
    part_too_long: "a part's content is longer than is read",
    unclosed: 'the body ends before the boundary that ends its last part',
    repeated: 'more than one part has the name asked for, so which is meant cannot be told',
};

/**
 * Why a body is not read as a form's parts, or one part of a name is not answered, and where: the
 * byte of the body the fault is at, and the part it is in. It holds nothing of the body.
 */
export class MultipartError extends Error {
    override readonly name = 'MultipartError';
    /** The kind's name, the same in every language. */
    readonly kind: MultipartKind;
    /** The byte of the body the fault is at, the first being 0. */
    readonly at: number;
    /** The part the fault is in, the first being 0, where it is in one. */
    readonly part: number | undefined;

    /** @internal */
    constructor(kind: MultipartKind, at: number, part?: number) {
        const within = part === undefined ? '' : `, in part ${part}`;
        super(`${SAYS[kind]}, at byte ${at} of the body${within}`);
        this.kind = kind;
        this.at = at;
        this.part = part;
    }
}

/**
 * The boundary a body's parts are told apart by, checked as RFC 2046 §5.1.1 writes one: from one
 * to seventy letters, digits, spaces and `'()+_,-./:=?`, with no space at its end.
 */
export class Boundary {
    /** The boundary, as it was given. */
    readonly text: string;

    private constructor(text: string) {
        this.text = text;
    }

    /** `text` as a boundary; nothing where it is none. */
    static read(text: string): Boundary | undefined {
        return /^[0-9A-Za-z'()+_,\-./:=? ]{0,69}[0-9A-Za-z'()+_,\-./:=?]$/.test(text)
            ? new Boundary(text)
            : undefined;
    }

    /**
     * The boundary a `Content-Type` names: `contentType` read as a media type, which is
     * {@link MULTIPART_TYPE} and has one `boundary` parameter that is a boundary. Nothing where it
     * is another type, cannot be read, or names no boundary or more than one.
     */
    static of(contentType: string): Boundary | undefined {
        const media = MediaType.parse(contentType);
        if (media?.essence() !== MULTIPART_TYPE) {
            return undefined;
        }
        const [first, second] = media.parameters().filter(([name]) => name === 'boundary');
        return first === undefined || second !== undefined ? undefined : Boundary.read(first[1]);
    }
}

/**
 * One part of a form: a field's value, or a file. Its content is in a field of its own, which no
 * inspection and no JSON reaches: a field may be a password.
 */
export class FormPart {
    /** The field's name, as it was sent: text a stranger wrote. */
    readonly name: string;
    /**
     * The file's name, as it was sent, where the part is a file: text a stranger wrote, which may
     * hold a path's separators, `..` or a control character, and names no place to store it.
     */
    readonly fileName: string | undefined;
    /** The byte of the body the part starts at, after the line of its boundary. */
    readonly at: number;
    readonly #headers: readonly (readonly [string, string])[];
    readonly #content: Uint8Array;

    /** @internal */
    constructor(
        name: string,
        fileName: string | undefined,
        headers: readonly (readonly [string, string])[],
        content: Uint8Array,
        at: number,
    ) {
        this.name = name;
        this.fileName = fileName;
        this.at = at;
        this.#headers = headers;
        this.#content = content;
    }

    /** The file's name where the part is a file and {@link safeName} answers it. */
    safeName(): string | undefined {
        return this.fileName === undefined ? undefined : safeName(this.fileName);
    }

    /**
     * What the part's one `Content-Type` says, as it is written; nothing where it has none, or more
     * than one. It is the sender's word alone for what the content is.
     */
    contentType(): string | undefined {
        const [first, second] = this.#headers.filter(([name]) => name === 'content-type');
        return first === undefined || second !== undefined ? undefined : first[1];
    }

    /** Each header, its name in lower case and its value without the space around it, in order. */
    headers(): (readonly [string, string])[] {
        return this.#headers.map(([name, value]) => [name, value] as const);
    }

    /** The part's content: every byte between its headers and the line of the boundary after it. */
    content(): Uint8Array {
        return this.#content.slice();
    }

    /** The part's content as text, where it is UTF-8. */
    text(): string | undefined {
        return textOf(this.#content);
    }
}

/**
 * `name` where it can be one segment of a path, whole and as it is; nothing where it is empty,
 * holds a `/`, a `\` or a control character, NUL among them, or is made of dots alone, as `.` and
 * `..` are. Nothing is taken out of a name to make it safe: one that is not is refused.
 */
export function safeName(name: string): string | undefined {
    const dots = name.replaceAll('.', '') === '';
    return dots || /[/\\]/.test(name) || holdsControl(name) ? undefined : name;
}

/**
 * The parts of a form posted as `multipart/form-data`, in the order they were written. A name given
 * to more than one part is kept as often as it is given.
 */
export class Multipart {
    readonly #parts: readonly FormPart[];

    /** @internal */
    constructor(parts: readonly FormPart[] = []) {
        this.#parts = parts;
    }

    /**
     * The parts `body` holds between the lines of `boundary`, read within `limits`, a text as its
     * UTF-8.
     *
     * @throws {MultipartError} the first fault from the start of the body, by its kind, the byte of
     *   the body it is at and the part it is in
     */
    static read(
        body: string | Uint8Array,
        boundary: Boundary,
        limits: MultipartLimits = new MultipartLimits(),
    ): Multipart {
        const bytes = typeof body === 'string' ? utf8(body) : body;
        if (bytes.length > limits.mostBytes()) {
            throw new MultipartError('too_long', limits.mostBytes());
        }
        const delimiter = utf8(`\r\n--${boundary.text}`);
        const parts: FormPart[] = [];
        // The part that starts at `start`, where one does. Each turn reads on from where the
        // part before ended, so the turns end with the body whatever is kept of a part.
        const from = (start: number | undefined) =>
            start === undefined ? undefined : partAt(bytes, delimiter, limits, start, parts.length);
        for (let read = from(opened(bytes, delimiter)); read !== undefined; read = from(read[1])) {
            parts.push(read[0]);
        }
        return new Multipart(parts);
    }

    /** Each part, in the order it was written. */
    parts(): FormPart[] {
        return [...this.#parts];
    }

    /** Each part named `name`, as it is written, in the order they were written. */
    all(name: string): FormPart[] {
        return this.#parts.filter((part) => part.name === name);
    }

    /**
     * The part named `name`, or nothing where no part is.
     *
     * @throws {MultipartError} `repeated` where more than one part is named `name`, at the second
     *   of them: which is meant cannot be told
     */
    get(name: string): FormPart | undefined {
        const [first, second] = this.all(name);
        if (second !== undefined) {
            throw new MultipartError('repeated', second.at, this.#parts.indexOf(second));
        }
        return first;
    }

    /**
     * The first name, in the order written, that more than one part is named, or nothing where each
     * is named once.
     */
    repeated(): string | undefined {
        return this.#parts.find((part, at) =>
            this.#parts.slice(at + 1).some((other) => other.name === part.name),
        )?.name;
    }
}

/** Whether `body` holds `needle` at the byte `at`. */
function holdsAt(body: Uint8Array, needle: Uint8Array, at: number): boolean {
    return needle.every((byte, index) => body[at + index] === byte);
}

/**
 * Where `needle` first is in `body` at or after the byte `from`. A needle starts with a line end,
 * as a line of the boundary and the end of a part's headers both do.
 */
function find(body: Uint8Array, needle: Uint8Array, from: number): number | undefined {
    // Each turn looks at what is left of the body from a carriage return on, and the next at what
    // is left from the next one on, past the one it starts with: what is left is shorter each
    // turn, whatever is found in it.
    for (
        let left = fromByte(body.subarray(from), CR, 0);
        left.length !== 0;
        left = fromByte(left, CR, 1)
    ) {
        if (holdsAt(left, needle, 0)) {
            return left.byteOffset - body.byteOffset;
        }
    }
    return undefined;
}

/** `bytes` from the first `byte` at or after `from` on, or none of it where it holds none there. */
function fromByte(bytes: Uint8Array, byte: number, from: 0 | 1): Uint8Array {
    const at = bytes.indexOf(byte, from);
    return bytes.subarray(at < 0 ? bytes.length : at);
}

/**
 * Where the first part starts, or nothing where the body ends at its first boundary: past whatever
 * comes before the first line of the boundary, which is the body's first line or one after it.
 */
function opened(body: Uint8Array, delimiter: Uint8Array): number | undefined {
    if (holdsAt(body, delimiter.subarray(LINE_END.length), 0)) {
        return after(body, delimiter, 0);
    }
    const at = find(body, delimiter, 0);
    if (at === undefined) {
        throw new MultipartError('unopened', body.length);
    }
    return after(body, delimiter, at + LINE_END.length);
}

/**
 * What follows the line of the boundary whose `--` is at `dashes`: where the next part starts, or
 * nothing where the line ends the body and no line of the boundary follows it.
 */
function after(body: Uint8Array, delimiter: Uint8Array, dashes: number): number | undefined {
    const end = dashes + delimiter.length - LINE_END.length;
    if (holdsAt(body, LINE_END, end)) {
        return end + LINE_END.length;
    }
    const past = end + DASHES.length;
    const closed =
        holdsAt(body, DASHES, end) && (past === body.length || holdsAt(body, LINE_END, past));
    if (!closed) {
        throw new MultipartError('delimiter', dashes);
    }
    // No line of the boundary starts within the `--` that ends this one, so the search starts at
    // them.
    const again = find(body, delimiter, end);
    if (again !== undefined) {
        throw new MultipartError('after_close', again + LINE_END.length);
    }
    return undefined;
}

/**
 * The part that starts at `start`, the `index`th from 0, and what follows the line of the boundary
 * that ends it.
 */
function partAt(
    body: Uint8Array,
    delimiter: Uint8Array,
    limits: MultipartLimits,
    start: number,
    index: number,
): readonly [FormPart, number | undefined] {
    const fault = (kind: MultipartKind, at: number) => new MultipartError(kind, at, index);
    if (index >= limits.mostParts()) {
        throw fault('too_many', start);
    }
    // A part with no headers starts with the empty line, whose first line end is then the one
    // before `start`.
    const end = find(body, HEADERS_END, start - LINE_END.length);
    if (end === undefined || end > start + limits.mostHeaderBytes()) {
        // Headers that end past the bound leave more than the bound after `start`, so a body
        // with no more than it left is one whose headers never end.
        const unclosed = body.length - start <= limits.mostHeaderBytes();
        throw unclosed ? fault('unclosed', body.length) : fault('header_too_long', start);
    }
    const headers: (readonly [string, string])[] = [];
    for (const [line, from] of linesOf(body.subarray(start, end))) {
        const header = headerOf(line);
        if (header === undefined) {
            throw fault('header', start + from);
        }
        headers.push(header);
    }
    const named = disposition(headers);
    if (named === undefined) {
        throw fault('disposition', start);
    }
    if (byteLength(named[0]) > limits.mostNameBytes()) {
        throw fault('name_too_long', start);
    }
    // The line of the boundary may follow the headers at once, where the part has no content: its
    // line end is then the empty line's, and none starts before it.
    const close = find(body, delimiter, end);
    if (close === undefined) {
        throw fault('unclosed', body.length);
    }
    const contentStart = end + HEADERS_END.length;
    const content = body.slice(contentStart, close);
    if (content.length > limits.mostPartBytes()) {
        throw fault('part_too_long', contentStart);
    }
    const part = new FormPart(named[0], named[1], headers, content, start);
    return [part, after(body, delimiter, close + LINE_END.length)];
}

/**
 * Each line of `block`, a part's headers, and the byte of the block it starts at: what is between
 * its line ends, which never overlap. A block of no bytes has no line.
 */
function linesOf(block: Uint8Array): (readonly [Uint8Array, number])[] {
    if (block.length === 0) {
        return [];
    }
    // Each carriage return is looked at, and no list of every byte made: a block is up to the most
    // bytes of a part's headers, and a body up to the most parts.
    const ends: number[] = [];
    for (let at = block.indexOf(0x0d); at >= 0; at = block.indexOf(0x0d, at + 1)) {
        if (holdsAt(block, LINE_END, at)) {
            ends.push(at);
        }
    }
    const starts = [0, ...ends.map((at) => at + LINE_END.length)];
    return starts.map((from, index) => [block.subarray(from, ends[index] ?? block.length), from]);
}

/**
 * The header `line` is, its name in lower case and its value without the space around it: a name
 * that is a token, a `:` and a value in UTF-8, with no control character but a tab. A line end that
 * is not CR LF is one, so a header written with a bare line feed is refused, and so is a line that
 * carries another on.
 */
function headerOf(line: Uint8Array): readonly [string, string] | undefined {
    if (line.some((byte) => (byte < 0x20 || byte === 0x7f) && byte !== 0x09)) {
        return undefined;
    }
    const text = textOf(line);
    const pair = text === undefined ? undefined : cut(text, ':');
    return pair !== undefined && isToken(pair[0])
        ? [lower(pair[0]), trimmed(pair[1], ' \t')]
        : undefined;
}

/** Where the spaces and tabs from `at` of `text` end. */
function space(text: string, at: number): number {
    let end = at;
    while (text[end] === ' ' || text[end] === '\t') {
        end += 1;
    }
    return end;
}

/** A parameter of a disposition: its name in lower case, its value, and where what follows starts. */
type Parameter = readonly [name: string, value: string, after: number];

/**
 * The parameter at `at` of `value`, with the space after it: a `;`, a name, `=` and a token or a
 * quoted text. `'end'` where the value ends at `at`, and nothing where what is there is none.
 */
function parameterAt(value: string, at: number): Parameter | 'end' | undefined {
    if (at >= value.length) {
        return 'end';
    }
    const name = value[at] === ';' ? tokenAt(value, space(value, at + 1)) : undefined;
    if (name === undefined || value[name[1]] !== '=') {
        return undefined;
    }
    const from = name[1] + 1;
    const read = value[from] === '"' ? quoted(value, from + 1) : tokenAt(value, from);
    return read === undefined ? undefined : [lower(name[0]), read[0], space(value, read[1])];
}

/**
 * The name and the file name the one `Content-Disposition` among `headers` gives its part, where
 * it is `form-data` with a `name`. Each parameter is a name, `=` and a token or a quoted text,
 * after a `;`. One named twice, and one with a `*` in its name, as RFC 8187 writes `filename*`, is
 * no disposition this reads.
 */
function disposition(
    headers: readonly (readonly [string, string])[],
): readonly [string, string | undefined] | undefined {
    const [first, second] = headers.filter(([name]) => name === 'content-disposition');
    if (first === undefined || second !== undefined) {
        return undefined;
    }
    const value = first[1];
    const kind = tokenAt(value, 0);
    if (kind === undefined || lower(kind[0]) !== 'form-data') {
        return undefined;
    }
    const parameters: (readonly [string, string])[] = [];
    // Each turn reads on from where the parameter before ended, so the turns end with the value.
    for (
        let read = parameterAt(value, space(value, kind[1]));
        read !== 'end';
        read = parameterAt(value, read[2])
    ) {
        if (read === undefined) {
            return undefined;
        }
        const [named, text] = read;
        if (named.includes('*') || parameters.some(([held]) => held === named)) {
            return undefined;
        }
        parameters.push([named, text]);
    }
    const name = parameterIn(parameters, 'name');
    return name === undefined ? undefined : [name, parameterIn(parameters, 'filename')];
}

/**
 * The rest of a quoted text at `at` of `value`, after its opening quote, as a browser writes one
 * in a form, and where its closing quote ends: up to the next `"`, with `%22` a `"`, `%0D` a
 * carriage return and `%0A` a line feed, and every other character itself. Nothing where it is not
 * closed.
 */
function quoted(value: string, at: number): readonly [string, number] | undefined {
    const pair = cut(value.slice(at), '"');
    if (pair === undefined) {
        return undefined;
    }
    const text = pair[0].replaceAll('%22', '"').replaceAll('%0D', '\r').replaceAll('%0A', '\n');
    return [text, value.length - pair[1].length];
}
