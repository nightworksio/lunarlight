// An XML document, read an event at a time, as the `xml` crate reads it for the readers of a format
// written in it. A document type is refused where it stands, and a reference resolves only where it
// is one of the five XML itself defines or a character by its number, so nothing a document declares
// is ever expanded and nothing outside it is ever named.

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
    readonly local: string;
    readonly value: string;
}

/** A run of text or a CDATA section, as it says, and where it starts. */
export interface Text {
    readonly said: string;
    readonly start: number;
}

export interface Element {
    readonly local: string;
    readonly attributes: readonly Attribute[];
    /** Where its start tag starts. */
    readonly start: number;
    readonly content: (Element | Text)[];
}

export type Event =
    | { readonly start: Element }
    | { readonly end: true }
    | { readonly text: Text }
    | { readonly eof: true }
    | { readonly other: true };

/** The characters XML allows: a pair of surrogates is one of them. */
const UNALLOWED = /[^\t\n\r\u0020-\ud7ff\ue000-\ufffd\ud800-\udfff]/;
/** The space between the parts of a tag. */
const SPACE = /[ \t\n\r]/;
/** A name, read where it starts: the characters of names that a format read here holds. */
const NAME =
    /[A-Za-z_:\u00c0-\ud7ff\uf900-\ufffd\ud800-\udfff][-A-Za-z0-9_:.\u00b7\u00c0-\ud7ff\uf900-\ufffd\ud800-\udfff]*/y;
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
    NAME.lastIndex = at;
    return NAME.exec(text)?.[0];
}

/** The part of `name` after its prefix. */
function local(name: string): string {
    const colon = name.indexOf(':');
    return colon < 0 ? name : name.slice(colon + 1);
}

export class Reader {
    #at = 0;
    readonly #open: string[] = [];
    #rooted = false;
    #closing = false;
    /** Where the first character XML does not allow is, if anywhere. */
    readonly #unallowed: number;

    readonly text: string;
    readonly depth: number;

    constructor(text: string, depth: number) {
        this.text = text;
        this.depth = depth;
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
                open.pop();
            } else if ('text' in event) {
                inner.content.push(event.text);
            }
        }
        return element;
    }

    #step(): Event {
        const { text } = this;
        if (this.#closing) {
            this.#closing = false;
            this.#open.pop();
            return { end: true };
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
            this.#at = this.#past(at, 2, '?>');
            return { other: true };
        }
        if (text.startsWith('<!--', at)) {
            this.#at = this.#past(at, 4, '-->');
            return { other: true };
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
        if (end < 0) {
            throw new Refusal('malformed', at);
        }
        return end + close.length;
    }

    #characters(at: number): Event {
        const { text } = this;
        const next = text.indexOf('<', at);
        const end = next < 0 ? text.length : next;
        const raw = text.slice(at, end);
        if (this.#unallowed < end) {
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
            end < 0 ||
            !/^[ \t\n\r]*$/.test(text.slice(at + 2 + name.length, end))
        ) {
            throw new Refusal('malformed', at);
        }
        if (this.#open.at(-1) !== name) {
            throw new Refusal('malformed', at);
        }
        this.#open.pop();
        this.#at = end + 1;
        return { end: true };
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
        return { start: { local: local(name), attributes, start: at, content: [] } };
    }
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
    const raw = closing < 0 ? '<' : text.slice(place + 1, closing);
    if (raw.includes('<')) {
        throw new Refusal('malformed', place);
    }
    return [{ local: local(name), value: decoded(raw, place + 1, true) }, closing + 1];
}

/**
 * What `raw`, which starts at `at`, says: its references resolved, and its line ends one `\n`. In an
 * attribute, a tab and a line end are a space, as XML normalises a value.
 */
function decoded(raw: string, at: number, attribute: boolean): string {
    let said = '';
    for (let place = 0; place < raw.length;) {
        if (raw.charAt(place) !== '&') {
            const [glyph, width] = plainAt(raw, place, attribute);
            said += glyph;
            place += width;
            continue;
        }
        const end = raw.indexOf(';', place);
        said += referenced(end < 0 ? '' : raw.slice(place + 1, end), at + place);
        place = end + 1;
    }
    return said;
}

/**
 * The character at `place` of `raw`, which is no reference, as it is said, and how many units it
 * takes: a line end is one `\n`, and in an attribute it, a tab and a line feed are a space.
 */
function plainAt(raw: string, place: number, attribute: boolean): [string, number] {
    const glyph = raw.charAt(place);
    if (glyph === '\r') {
        return [attribute ? ' ' : '\n', raw.charAt(place + 1) === '\n' ? 2 : 1];
    }
    return [attribute && (glyph === '\n' || glyph === '\t') ? ' ' : glyph, 1];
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
