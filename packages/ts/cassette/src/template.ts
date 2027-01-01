import { longerThan } from '@nightworksio/lunarlight-shared';

/**
 * The most bytes of UTF-8 of a path template that are read, as `lunarlight-http` reads one. An
 * endpoint's path is a few dozen; a template this long is not naming one.
 */
const MOST_BYTES = 2048;

/** Every character a path segment holds as it is: RFC 3986's `pchar`, without the `%` of an escape. */
const HELD = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~!$&'()*+,;=:@";

/** A parameter's name: an ASCII letter or `_`, then ASCII letters, digits and `_`. */
const NAME = /^[A-Z_a-z]\w*$/u;

/** Why a text is not a path template, by the name every language gives it. */
export type TemplateErrorKind =
    | 'too_long'
    | 'relative'
    | 'character'
    | 'empty_segment'
    | 'dot_segment'
    | 'unclosed'
    | 'unopened'
    | 'nested'
    | 'name'
    | 'repeated'
    | 'adjacent'
    | 'rest';

/** What each refusal says, worded as the Rust crate words it. */
const SAYS: Readonly<Record<TemplateErrorKind, string>> = {
    too_long: 'the path template is longer than is read',
    relative: 'a path template starts with `/`',
    character:
        'a path template holds, outside its parameters, only what a path segment holds as it is: no whitespace, `?`, `#`, `%`, backslash or control character',
    empty_segment: 'a path template holds no empty segment but the last',
    dot_segment: 'a path template holds no `.` or `..` segment',
    unclosed: 'a parameter is not closed with `}`',
    unopened: 'a `}` closes no parameter',
    nested: 'parameters do not nest',
    name: 'a parameter is named by an ASCII letter or `_`, then ASCII letters, digits and `_`',
    repeated: 'a parameter is named once',
    adjacent: 'two parameters are parted by text',
    rest: 'a parameter that takes the rest of a path is the whole last segment',
};

/** Why a text is not a path template. It holds the kind alone, never the text. */
export class TemplateError extends Error {
    override readonly name = 'TemplateError';
    /** The refusal's name, the same in every language. */
    readonly kind: TemplateErrorKind;

    constructor(kind: TemplateErrorKind) {
        super(SAYS[kind]);
        this.kind = kind;
    }
}

/**
 * One segment of a template: its texts around and between its parameters, one more than it has
 * parameters, and the parameters' names. Every text between two parameters holds a character.
 */
export interface Segment {
    readonly texts: readonly [...string[], string];
    readonly names: readonly string[];
    /** Whether it is one parameter, `{+name}`, which takes the rest of a path. */
    readonly rest: boolean;
}

/**
 * Every segment after the leading `/` of the path template `text`, such as `/channels/{id}`, as
 * `lunarlight-http` reads one.
 *
 * It starts with `/`, and every character of it outside a parameter is one a path segment holds as
 * it is: letters and digits, `-._~`, `!$&'()*+,;=`, `:` and `@`, and `/` between segments. No
 * segment is `.` or `..`, and none is empty but the last. Each parameter is written `{name}`, its
 * name an ASCII letter or `_` followed by ASCII letters, digits and `_`. Braces do not nest and are
 * always closed, a name is there once, and two parameters are parted by text, since where one would
 * end and the next begin cannot be told. The last segment may be `{+name}`, one parameter that takes
 * the rest of a path, however many segments it has.
 *
 * @throws {TemplateError} where `text` breaks that rule, of the kind the Rust crate names
 */
export function segments(text: string): Segment[] {
    if (longerThan(text, MOST_BYTES)) {
        throw new TemplateError('too_long');
    }
    if (!text.startsWith('/')) {
        throw new TemplateError('relative');
    }
    const written = text.slice(1).split('/');
    const read: Segment[] = [];
    for (const [at, segment] of written.entries()) {
        if (segment === '' && at !== written.length - 1) {
            throw new TemplateError('empty_segment');
        }
        if (segment === '.' || segment === '..') {
            throw new TemplateError('dot_segment');
        }
        const one = segmentOf(segment);
        if (one.rest && at !== written.length - 1) {
            throw new TemplateError('rest');
        }
        if (one.names.some((name) => read.some(({ names }) => names.includes(name)))) {
            throw new TemplateError('repeated');
        }
        read.push(one);
    }
    return read;
}

/** The texts and parameters of `segment`, a segment of a template. */
function segmentOf(segment: string): Segment {
    const reading = new SegmentReading();
    for (const character of segment) {
        reading.read(character);
    }
    return reading.end();
}

/** A segment of a template, read a character at a time: what it holds so far, and where it is. */
class SegmentReading {
    readonly #texts: string[] = [];
    readonly #names: string[] = [];
    /** The text since the last parameter, or since the segment started. */
    #text = '';
    /** What is read of the name of the parameter a `{` opened, where one is open. */
    #parameter: string | undefined;
    /** Whether a parameter of it is written `{+name}`. */
    #rest = false;

    /** Reads the next character. */
    read(character: string): void {
        if (this.#parameter === undefined) {
            this.#outside(character);
        } else {
            this.#inside(character, this.#parameter);
        }
    }

    /** The segment that was read, which leaves no parameter open. */
    end(): Segment {
        if (this.#parameter !== undefined) {
            throw new TemplateError('unclosed');
        }
        // Two parameters have text between them.
        if (this.#rest && [...this.#texts, this.#text].some((text) => text !== '')) {
            throw new TemplateError('rest');
        }
        return { texts: [...this.#texts, this.#text], names: this.#names, rest: this.#rest };
    }

    /**
     * A character of a text: a `{` opens a parameter, where text parts it from the one before; a
     * character a path segment holds as it is is held; anything else is refused.
     */
    #outside(character: string): void {
        if (character === '{') {
            if (this.#names.length > 0 && this.#text === '') {
                throw new TemplateError('adjacent');
            }
            this.#texts.push(this.#text);
            this.#text = '';
            this.#parameter = '';
        } else if (character === '}') {
            throw new TemplateError('unopened');
        } else if (HELD.includes(character)) {
            this.#text += character;
        } else {
            throw new TemplateError('character');
        }
    }

    /**
     * A character of the parameter whose name so far is `parameter`: a `}` closes it, where its name
     * is one and is not taken in the segment yet, and a `{` would nest one in it.
     */
    #inside(character: string, parameter: string): void {
        if (character === '{') {
            throw new TemplateError('nested');
        }
        if (character !== '}') {
            this.#parameter = parameter + character;
            return;
        }
        const rest = parameter.startsWith('+');
        const name = rest ? parameter.slice(1) : parameter;
        if (!NAME.test(name)) {
            throw new TemplateError('name');
        }
        if (this.#names.includes(name)) {
            throw new TemplateError('repeated');
        }
        this.#rest ||= rest;
        this.#names.push(name);
        this.#parameter = undefined;
    }
}
