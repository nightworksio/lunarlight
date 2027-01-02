// An XML document, read an event at a time, as the `xml` crate reads it for the readers of a format
// written in it. A document type is refused where it stands, and a reference resolves only where it
// is one of the five XML itself defines or a character by its number, so nothing a document declares
// is ever expanded and nothing outside it is ever named.

import { lower } from './text.ts';

/**
 * Why a document cannot be read, and where: each reader words it as its package's refusal, so this
 * one is never seen outside them.
 */
export class Refusal extends Error {
    override readonly name = 'Refusal';
    readonly kind: 'doctype' | 'entity' | 'too_deep' | 'no_root' | 'malformed';
    /** The unit of the text where what is refused starts. */
    readonly at: number;

    constructor(kind: Refusal['kind'], at: number) {
        super(`the XML is refused as ${kind} at ${String(at)}`);
        this.kind = kind;
        this.at = at;
    }
}

export interface Attribute {
    /** Its name as it is written, its prefix with it. */
    readonly name: string;
    readonly local: string;
    readonly value: string;
    /** Where its value is written, within its quotes: from its first unit to past its last. */
    readonly from: number;
    readonly to: number;
}

/** A run of text or a CDATA section, as it says, and where it starts. */
export interface Text {
    readonly said: string;
    readonly start: number;
}

export interface Element {
    /** Its name as it is written, its prefix with it. */
    readonly name: string;
    readonly local: string;
    readonly attributes: readonly Attribute[];
    /** Where its start tag starts. */
    readonly start: number;
    /** Where what it holds starts: past its start tag. */
    readonly inner: number;
    /** Where its end tag starts, once it is read whole. One written `<a/>` ends where it starts. */
    end: number;
    /** Whether it is written `<a/>`. */
    readonly empty: boolean;
    /** Whether it holds a comment or an instruction, once it is read whole. */
    marked: boolean;
    readonly content: (Element | Text)[];
}

export type Event =
    | { readonly start: Element }
    | { readonly end: number }
    | { readonly text: Text }
    | { readonly eof: true }
    | { readonly other: true };

/** The characters XML allows: a pair of surrogates is one of them. */
const UNALLOWED = /[^\t\n\r\u0020-\ud7ff\ue000-\ufffd\ud800-\udfff]/;
/** The space between the parts of a tag. */
const SPACE = /[ \t\n\r]/;
/** The characters a name may start with, as XML 1.0 lists them in its fifth edition. */
const STARTS = String.raw`A-Za-z_:\u{c0}-\u{d6}\u{d8}-\u{f6}\u{f8}-\u{2ff}\u{370}-\u{37d}\u{37f}-\u{1fff}\u{200c}\u{200d}\u{2070}-\u{218f}\u{2c00}-\u{2fef}\u{3001}-\u{d7ff}\u{f900}-\u{fdcf}\u{fdf0}-\u{fffd}\u{10000}-\u{effff}`;
/** The character a name starts with, where it is read from. */
const START = new RegExp(`[${STARTS}]`, 'uy');
/**
 * The first character from where it is looked for that a name does not hold after its first. It is
 * looked for alone, as a name read as one run takes stack for each of its characters.
 */
const END = new RegExp(String.raw`[^${STARTS}0-9.\u{b7}\u{300}-\u{36f}\u{203f}\u{2040}\-]`, 'gu');
/**
 * What each of the five entities XML names stands for, and HTML names too: the one table of them,
 * which a reader asks by `get`, so that no name an object inherits, `constructor` or `toString`,
 * reads as an entity.
 */
export const ENTITIES: ReadonlyMap<string, string> = new Map([
    ['amp', '&'],
    ['lt', '<'],
    ['gt', '>'],
    ['quot', '"'],
    ['apos', "'"],
]);

/** The name that starts `at` units into `text`, or nothing where none does. */
function nameAt(text: string, at: number): string | undefined {
    START.lastIndex = at;
    END.lastIndex = at;
    return START.test(text) ? text.slice(at, END.exec(text)?.index) : undefined;
}

/** The part of `name` after its prefix: all of it where it has none, and no colon is found. */
function local(name: string): string {
    return name.slice(name.indexOf(':') + 1);
}

/**
 * A document read an event at a time. A byte order mark at its start is passed over, and counted in
 * every place.
 *
 * A `lenient` one reads two things careless writers do, which XML allows neither of: white space
 * before the XML declaration, and `--` within a comment.
 */
export class Reader {
    #at: number;
    readonly #open: string[] = [];
    #rooted = false;
    #closing = false;
    /** Where the first character XML does not allow is, if anywhere. */
    readonly #unallowed: number;

    readonly text: string;
    readonly depth: number;
    readonly lenient: boolean;
    /** What may be written before the declaration. */
    readonly #before: RegExp;

    constructor(text: string, depth: number, lenient = false) {
        this.text = text;
        this.depth = depth;
        this.lenient = lenient;
        this.#before = lenient ? /^\ufeff?[ \t\n\r]*$/ : /^\ufeff?$/;
        this.#at = text.startsWith('\ufeff') ? 1 : 0;
        const found = UNALLOWED.exec(text);
        this.#unallowed = found === null ? Infinity : found.index;
    }

    /** The next event of the document. */
    read(): Event {
        const event = this.#step();
        if (this.#unallowed < this.#at) {
            throw new Refusal('malformed', this.#unallowed);
        }
        return event;
    }

    /** `element`, which was just read, with everything in it, read to its end. */
    complete(element: Element): Element {
        const open = [element];
        for (let inner = open.at(-1); inner !== undefined; inner = open.at(-1)) {
            const event = this.read();
            if ('start' in event) {
                inner.content.push(event.start);
                open.push(event.start);
            } else if ('end' in event) {
                inner.end = event.end;
                open.pop();
            } else if ('text' in event) {
                inner.content.push(event.text);
            } else {
                inner.marked = true;
            }
        }
        return element;
    }

    #step(): Event {
        const { text } = this;
        if (this.#closing) {
            this.#closing = false;
            this.#open.pop();
            return { end: this.#at };
        }
        const at = this.#at;
        if (at >= text.length) {
            if (this.#open.length > 0) {
                throw new Refusal('malformed', text.length);
            }
            if (!this.#rooted) {
                throw new Refusal('no_root', text.length);
            }
            return { eof: true };
        }
        if (text[at] !== '<') {
            return this.#characters(at);
        }
        if (text.startsWith('<?', at)) {
            return this.#instruction(at);
        }
        if (text.startsWith('<!--', at)) {
            return this.#comment(at);
        }
        if (text.startsWith('<![CDATA[', at)) {
            const end = this.#past(at, 9, ']]>');
            if (this.#open.length === 0) {
                throw new Refusal('malformed', at);
            }
            this.#at = end;
            const said = text.slice(at + 9, end - 3).replace(/\r\n?/g, '\n');
            return { text: { said, start: at } };
        }
        if (text.startsWith('<!DOCTYPE', at)) {
            throw new Refusal('doctype', at);
        }
        if (text.startsWith('</', at)) {
            return this.#close(at);
        }
        return this.#opening(at);
    }

    /** Where the first `close` ends that is past the `opened` units that open what starts at `at`. */
    #past(at: number, opened: number, close: string): number {
        const end = this.text.indexOf(close, at + opened);
        if (end === -1) {
            throw new Refusal('malformed', at);
        }
        return end + close.length;
    }

    /** The comment at `at`, which XML keeps `--` out of, and so one that ends in `--->`. */
    #comment(at: number): Event {
        const end = this.#past(at, 4, '-->');
        const dashed = this.text.slice(at + 4, end - 2).indexOf('--');
        if (dashed >= 0 && !this.lenient) {
            throw this.#wrong(at + 4 + dashed, end);
        }
        this.#at = end;
        return { other: true };
    }

    /**
     * The instruction at `at`, whose target is a name, or the document's declaration, which nothing
     * is written before. XML keeps the name `xml`, in any case, for the declaration.
     */
    #instruction(at: number): Event {
        const { text } = this;
        const end = this.#past(at, 2, '?>');
        const target = text.slice(at + 2, spaceOr(text, at + 2, end - 2));
        const declares = target === 'xml' && this.#before.test(text.slice(0, at));
        if (nameAt(target, 0) !== target || (lower(target) === 'xml' && !declares)) {
            throw this.#wrong(at, end);
        }
        this.#at = end;
        return { other: true };
    }

    /**
     * The refusal of what ends at `end` for what is wrong in it at `at`, or, before that, for a
     * character in it that XML does not allow.
     */
    #wrong(at: number, end: number): Refusal {
        return new Refusal('malformed', this.#unallowed < end ? this.#unallowed : at);
    }

    #characters(at: number): Event {
        const { text } = this;
        let end = text.indexOf('<', at);
        if (end === -1) {
            end = text.length;
        }
        const raw = text.slice(at, end);
        // The run is searched as it is read: what is past it is read after it. The first
        // character XML does not allow is in it where any is, as what came before was read.
        if (UNALLOWED.test(raw)) {
            throw new Refusal('malformed', this.#unallowed);
        }
        this.#at = end;
        if (this.#open.length === 0) {
            const written = raw.search(/[^ \t\n\r]/);
            if (written >= 0) {
                throw new Refusal('malformed', at + written);
            }
            return { other: true };
        }
        const close = raw.indexOf(']]>');
        if (close >= 0) {
            throw new Refusal('malformed', at + close);
        }
        return { text: { said: decoded(raw, at, false), start: at } };
    }

    #close(at: number): Event {
        const { text } = this;
        const name = nameAt(text, at + 2);
        const end = text.indexOf('>', at);
        if (
            name === undefined ||
            end === -1 ||
            !/^[ \t\n\r]*$/.test(text.slice(at + 2 + name.length, end))
        ) {
            throw new Refusal('malformed', at);
        }
        if (this.#open.at(-1) !== name) {
            throw new Refusal('malformed', at);
        }
        this.#open.pop();
        this.#at = end + 1;
        return { end: at };
    }

    #opening(at: number): Event {
        const { text } = this;
        if (this.#open.length === 0 && this.#rooted) {
            throw new Refusal('malformed', at);
        }
        if (this.#open.length >= this.depth) {
            throw new Refusal('too_deep', at);
        }
        const name = nameAt(text, at + 1);
        if (name === undefined) {
            throw new Refusal('malformed', at);
        }
        let place = at + 1 + name.length;
        const attributes: Attribute[] = [];
        const names = new Set<string>();
        for (;;) {
            const spaced = SPACE.test(text.charAt(place));
            place = spaceEnd(text, place);
            if (text.startsWith('/>', place) || text.charAt(place) === '>') {
                break;
            }
            const [attribute, next] = attributeAt(text, place, spaced, names);
            attributes.push(attribute);
            place = next;
        }
        const empty = text.startsWith('/>', place);
        this.#at = place + (empty ? 2 : 1);
        this.#open.push(name);
        this.#rooted = true;
        this.#closing = empty;
        const element = { name, local: local(name), attributes, start: at, content: [] };
        const inner = this.#at;
        return { start: { ...element, inner, end: inner, empty, marked: false } };
    }
}

/** Where the first white space of `text` from `place` is, or `end` where there is none before it. */
function spaceOr(text: string, place: number, end: number): number {
    let at = place;
    while (at < end && !SPACE.test(text.charAt(at))) {
        at++;
    }
    return at;
}

/** Where the white space at `place` of `text` ends. */
function spaceEnd(text: string, place: number): number {
    let end = place;
    while (SPACE.test(text.charAt(end))) {
        end++;
    }
    return end;
}

/**
 * The attribute at `start` of `text`, whose name `names` does not hold yet and is added to them,
 * and where it ends. One with no white space before it, as `spaced` says, is none.
 */
function attributeAt(
    text: string,
    start: number,
    spaced: boolean,
    names: Set<string>,
): [Attribute, number] {
    const name = spaced ? nameAt(text, start) : undefined;
    if (name === undefined || names.has(name)) {
        throw new Refusal('malformed', start);
    }
    names.add(name);
    let place = spaceEnd(text, start + name.length);
    if (text.charAt(place) !== '=') {
        throw new Refusal('malformed', place);
    }
    place = spaceEnd(text, place + 1);
    const quote = text.charAt(place);
    const closing = quote === '"' || quote === "'" ? text.indexOf(quote, place + 1) : -1;
    const raw = closing === -1 ? '<' : text.slice(place + 1, closing);
    if (raw.includes('<')) {
        throw new Refusal('malformed', place);
    }
    const from = place + 1;
    const value = decoded(raw, from, true);
    return [{ name, local: local(name), value, from, to: closing }, closing + 1];
}

/**
 * What `raw`, which starts at `at`, says: its references resolved, and its line ends one `\n`. In an
 * attribute, a tab and a line end are a space, as XML normalises a value. A `&` with no `;` after
 * it names nothing, which is malformed.
 */
function decoded(raw: string, at: number, attribute: boolean): string {
    // A `&` takes the text up to its `;`, or to the end where there is none, so a search never
    // starts again after a `&` that found no `;`.
    return raw.replace(/&[^;]*;?|\r\n?|[\n\t]/g, (found: string, place: number) => {
        if (found.startsWith('&')) {
            if (!found.endsWith(';')) {
                throw new Refusal('malformed', at + place);
            }
            return referenced(found.slice(1, -1), at + place);
        }
        if (attribute) {
            return ' ';
        }
        return found.startsWith('\r') ? '\n' : found;
    });
}

/** The character the reference `&name;` names, which is at `at`. */
function referenced(name: string, at: number): string {
    if (/^#(?:\d+|x[\dA-Fa-f]+)$/.test(name)) {
        const point = name.startsWith('#x')
            ? Number.parseInt(name.slice(2), 16)
            : Number(name.slice(1));
        const character = point <= 0x10ffff ? String.fromCodePoint(point) : '\u0000';
        if (UNALLOWED.test(character) || (point >= 0xd800 && point < 0xe000)) {
            throw new Refusal('malformed', at);
        }
        return character;
    }
    const named = ENTITIES.get(name);
    if (named !== undefined) {
        return named;
    }
    throw new Refusal(nameAt(name, 0) === name ? 'entity' : 'malformed', at);
}

/** Whether XML can hold every character of `text`, as it is or as a reference. */
export function holds(text: string): boolean {
    return !UNALLOWED.test(text);
}

/** The first element in `element` of the name `name`. */
export function child(element: Element, name: string): Element | undefined {
    for (const node of element.content) {
        if ('local' in node && node.local === name) {
            return node;
        }
    }
    return undefined;
}

/** The elements in `element` of the name `name`, in order. */
export function children(element: Element, name: string): Element[] {
    return element.content.filter(
        (node): node is Element => 'local' in node && node.local === name,
    );
}

/** The element `path` leads to, taking the first child of each name. */
export function path(element: Element, names: readonly string[]): Element | undefined {
    let found: Element | undefined = element;
    for (const name of names) {
        found = found === undefined ? undefined : child(found, name);
    }
    return found;
}

/** The text `element` holds itself, with its CDATA, and without that of the elements in it. */
export function ownText(element: Element): string {
    return element.content.map((node) => ('said' in node ? node.said : '')).join('');
}
