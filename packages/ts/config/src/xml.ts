// A value at a path of an XML file, as the Rust crate's `xml` module reads and sets one: the text of an
// element, or the value of an attribute, set with every other character as it was.
//
// A document has one root element, which has a name, so a path starts with it: `config.server.port`
// is the `<port>` in the `<server>` in the `<config>` the document is. A name is the one the file
// writes, its prefix with it, so nothing is guessed about a namespace. Where an element holds several
// of one name, the first is meant, and an index after the name picks another. A last step that starts
// with `@` is an attribute of the element before it.

import {
    bytesBefore,
    indentAt,
    lineEnd,
    placed,
    spliced,
    stepIndex,
    thrownAs,
    utf8,
    wellFormed,
    type XmlElement,
    type XmlEvent,
    xmlHolds,
    xmlOwnText,
    XmlReader,
    XmlRefusal,
} from '@nightworksio/lunarlight-shared';

import { ConfigError } from './error.ts';
import type { Limits } from './limits.ts';
import { linesOf, lineStart } from './lines.ts';
import { XML_MOST_DEPTH, type XmlReason } from './xml-reason.ts';

/** How far an element is indented past the one it is in, in a file that shows no indentation. */
const UNIT = '  ';

/** What a character is written as in an element's text, but for a line end. */
const IN_TEXT: Readonly<Record<string, string>> = {
    '&': '&amp;',
    '<': '&lt;',
    '>': '&gt;',
    // A `\r` written as it is would be read as a line's end.
    '\r': '&#13;',
};

/** What a character is written as in an attribute's value, where white space reads as a space. */
const IN_VALUE: Readonly<Record<string, string>> = {
    '&': '&amp;',
    '<': '&lt;',
    '"': '&quot;',
    "'": '&apos;',
    '\t': '&#9;',
    '\n': '&#10;',
    '\r': '&#13;',
};

/** What the reader's refusals are named here, but elements nested too deep, which are a bound. */
const REASONS: Readonly<Record<Exclude<XmlRefusal['kind'], 'too_deep'>, XmlReason>> = {
    doctype: 'xml_doctype',
    entity: 'xml_entity',
    no_root: 'xml_no_root',
    malformed: 'xml',
};

/**
 * The value at `path` of the XML `text` as text: an attribute's value, or the text of an element,
 * nothing for one that holds elements.
 */
export function gotXml(text: string, path: readonly string[], limits: Limits): string | undefined {
    const [steps, attribute] = asked(path);
    const [element, left] = followed(read(text, limits), steps);
    return element === undefined || left.length > 0 ? undefined : said(element, attribute);
}

/**
 * The XML `text` with the value at `path` set to `value`, the elements on the way and the attribute
 * added where the file lacks them.
 */
export function setXml(
    text: string,
    path: readonly string[],
    value: string,
    limits: Limits,
): string {
    const [steps, attribute] = asked(path);
    const root = read(text, limits);
    // A path of more names than elements may be deep makes a file that is refused when it is read
    // back, and the elements it adds are built a level at a time, each over all those within it: so
    // it is refused before they are built, at no place, as the path is the reason.
    if (steps.filter((step) => stepIndex(step) === undefined).length > XML_MOST_DEPTH) {
        throw ConfigError.bound('too_deep', XML_MOST_DEPTH, undefined, path);
    }
    // An unpaired surrogate is written as the U+FFFD that UTF-8 holds in its place.
    const held = wellFormed(value);
    const written = new Edit(text, path, root, held, limits.mostBytes()).written(
        ...followed(root, steps),
        attribute,
    );
    // A step that is no name of XML would be read as anything else, so what is written is read back,
    // and is handed out where it says what was asked. A name that is found again is one, so nothing
    // else changed.
    if (readBack(written, path, limits) !== held) {
        throw new ConfigError('key', undefined, path);
    }
    return written;
}

/** What `written` says at `path`: nothing where it is not XML, for a step that is no name. */
function readBack(written: string, path: readonly string[], limits: Limits): string | undefined {
    try {
        return gotXml(written, path, limits);
    } catch (error) {
        // A file is refused with nothing but a `ConfigError`.
        if (thrownAs(error, ConfigError).isBound()) {
            throw error;
        }
        return undefined;
    }
}

/**
 * The names of the elements `path` goes through, with the indexes among them, and the name of the
 * attribute it ends at, where it ends at one.
 */
function asked(path: readonly string[]): readonly [readonly string[], string | undefined] {
    const last = path.at(-1);
    const attribute = last?.startsWith('@') === true ? last.slice(1) : undefined;
    const steps = attribute === undefined ? path : path.slice(0, -1);
    if (steps.length === 0 || attribute === '' || steps.some((step) => step.startsWith('@'))) {
        throw new ConfigError('path');
    }
    return [steps, attribute];
}

/** The root element of `text`, whole, each place in it counted from the start of `text`. */
function read(text: string, limits: Limits): XmlElement {
    linesOf(text, limits);
    // The reader leaves a byte order mark to its caller. A space in its place keeps every place, and
    // is no part of the document.
    const reader = new XmlReader(text.replace(/^\ufeff/u, ' '), XML_MOST_DEPTH);
    try {
        let event: XmlEvent = reader.read();
        // A document that ends before its root is refused, so one is found.
        while (!('start' in event)) {
            event = reader.read();
        }
        const root = reader.complete(event.start);
        while (!('eof' in event)) {
            event = reader.read();
        }
        return root;
    } catch (error) {
        // The reader refuses a file with nothing but an `XmlRefusal`.
        const { kind, at } = thrownAs(error, XmlRefusal);
        const place = placed(utf8(text), bytesBefore(text, at));
        throw kind === 'too_deep'
            ? ConfigError.bound('too_deep', XML_MOST_DEPTH, place)
            : ConfigError.xml(REASONS[kind], place);
    }
}

/** The elements `element` holds. */
function elements(element: XmlElement): XmlElement[] {
    return element.content.filter((node): node is XmlElement => 'content' in node);
}

/**
 * The element the longest start of `steps` leads to from the document that holds `root`, and the
 * steps that are left.
 */
function followed(
    root: XmlElement,
    steps: readonly string[],
): [XmlElement | undefined, readonly string[]] {
    let element: XmlElement | undefined;
    // The elements beside the one reached that have its name, for an index to pick from: none after
    // an index.
    let same: XmlElement[] = [];
    for (const [taken, step] of steps.entries()) {
        const index = stepIndex(step);
        let next: XmlElement | undefined;
        if (index === undefined) {
            const within = element === undefined ? [root] : elements(element);
            same = within.filter(({ name }) => name === step);
            [next] = same;
        } else {
            next = same[index];
            same = [];
        }
        if (next === undefined) {
            return [element, steps.slice(taken)];
        }
        element = next;
    }
    return [element, []];
}

/**
 * What `element` says, or its attribute of that name: nothing where it has no such attribute, and for
 * an element that holds elements.
 */
function said(element: XmlElement, attribute: string | undefined): string | undefined {
    if (attribute !== undefined) {
        return element.attributes.find(({ name }) => name === attribute)?.value;
    }
    return elements(element).length > 0 ? undefined : xmlOwnText(element);
}

/** Where a tag's last attribute, or its name where it has none, ends. */
function named({ attributes, start, name }: XmlElement): number {
    const last = attributes.at(-1);
    return last === undefined ? start + 1 + name.length : last.to + 1;
}

/** One value written into a file. */
class Edit {
    readonly #text: string;
    readonly #path: readonly string[];
    readonly #root: XmlElement;
    readonly #value: string;
    /** The most bytes the file may have, which the elements it adds stop once they pass. */
    readonly #most: number;

    constructor(
        text: string,
        path: readonly string[],
        root: XmlElement,
        value: string,
        most: number,
    ) {
        this.#text = text;
        this.#path = path;
        this.#root = root;
        this.#value = value;
        this.#most = most;
    }

    /** The text with the value at what `left` names in `element`, or at its attribute. */
    written(
        element: XmlElement | undefined,
        left: readonly string[],
        attribute: string | undefined,
    ): string {
        if (element === undefined) {
            throw this.#refused('no_path', this.#root);
        }
        const name = left.at(-1);
        if (name !== undefined) {
            return this.#added(element, left.slice(0, -1), name, attribute);
        }
        if (said(element, attribute) === this.#value) {
            return this.#text;
        }
        return attribute === undefined
            ? this.#asText(element)
            : this.#asAttribute(element, attribute);
    }

    /** The refusal of this edit at `element`. */
    #refused(reason: 'no_path' | 'mismatch' | 'not_scalar', element: XmlElement): ConfigError {
        const place = placed(utf8(this.#text), bytesBefore(this.#text, element.start));
        return new ConfigError(reason, place, this.#path);
    }

    /** The text with `written` in place of what stands from `from` to `to`. */
    #replaced(from: number, to: number, written: string): string {
        return spliced(this.#text, from, to, written);
    }

    /** The value, which XML has a way to write. */
    #writable(): string {
        if (!xmlHolds(this.#value)) {
            throw ConfigError.xml('xml_unwritable', undefined, this.#path);
        }
        return this.#value;
    }

    /** The value as it is written as an element's text, which no quote ends. */
    #inText(): string {
        const end = lineEnd(this.#text);
        // A `>` is escaped where XML requires it: after `]]`.
        return this.#writable().replace(/[&<\r\n]|(?<=\]\])>/gu, (found) => IN_TEXT[found] ?? end);
    }

    /** The value as it is written between `quote`s, as an attribute's. */
    #inValue(quote: string): string {
        return this.#writable().replace(/[&<"'\t\n\r]/gu, (found) =>
            /["']/u.test(found) && found !== quote ? found : String(IN_VALUE[found]),
        );
    }

    #asAttribute(element: XmlElement, attribute: string): string {
        const old = element.attributes.find(({ name }) => name === attribute);
        if (old === undefined) {
            const at = named(element);
            return this.#replaced(at, at, ` ${attribute}="${this.#inValue('"')}"`);
        }
        return this.#replaced(old.from, old.to, this.#inValue(this.#text.charAt(old.from - 1)));
    }

    #asText(element: XmlElement): string {
        if (element.marked || elements(element).length > 0) {
            throw this.#refused('not_scalar', element);
        }
        const value = this.#inText();
        return element.empty
            ? this.#replaced(named(element), element.inner, `>${value}</${element.name}>`)
            : this.#replaced(element.inner, element.end, value);
    }

    /**
     * The text with an element `name` that says the value, or whose `attribute` does, as the last in
     * `element`, within an element of each name in `outer`: on lines of its own where the elements
     * beside it, or `element` itself, have one, and on the line of `element` otherwise.
     */
    #added(
        element: XmlElement,
        outer: readonly string[],
        name: string,
        attribute: string | undefined,
    ): string {
        if ([...outer, name].some((step) => stepIndex(step) !== undefined)) {
            throw this.#refused('no_path', element);
        }
        // Beside words, an element is a part of what they say.
        if (/[^ \t\n\r]/u.test(xmlOwnText(element))) {
            throw this.#refused('mismatch', element);
        }
        const leaf =
            attribute === undefined
                ? `<${name}>${this.#inText()}</${name}>`
                : `<${name} ${attribute}="${this.#inValue('"')}"/>`;
        const own = this.#line(element);
        const last = elements(element).at(-1);
        // The end tag of an element that held none goes on a line of its own.
        const closing = own ?? '';
        if (last !== undefined) {
            const tail = this.#tail(element);
            return this.#replaced(tail, tail, this.#nested(outer, leaf, this.#line(last)));
        }
        const beside = own === undefined ? undefined : own + this.#unit();
        const added = this.#nested(outer, leaf, beside);
        if (element.empty) {
            const closed = `>${added}${closing}</${element.name}>`;
            return this.#replaced(named(element), element.inner, closed);
        }
        const tail = this.#tail(element);
        return own === undefined || /[\n\r]/u.test(this.#text.slice(tail, element.end))
            ? this.#replaced(tail, tail, added)
            : this.#replaced(tail, element.end, added + closing);
    }

    /** Where what `element` holds ends, but for the white space before its end tag. */
    #tail({ end }: XmlElement): number {
        let tail = end;
        // The `>` of its start tag, where nothing else is, stops this.
        while (/[ \t\n\r]/u.test(this.#text.charAt(tail - 1))) {
            tail--;
        }
        return tail;
    }

    /** `leaf` within an element of each name in `outer`, as {@link nested} writes them. */
    #nested(outer: readonly string[], leaf: string, line: string | undefined): string {
        const unit = line === undefined ? '' : this.#unit();
        return nested(outer, leaf, [line, unit], this.#most);
    }

    /** What stands before `element`: a line end, as the file has it, and white space alone, or nothing. */
    #line({ start }: XmlElement): string | undefined {
        const margin = this.#margin(start);
        return margin === undefined ? undefined : lineEnd(this.#text) + margin;
    }

    /** The white space `at` stands after on its line, where nothing else is before it. */
    #margin(at: number): string | undefined {
        const line = lineStart(this.#text, at);
        const first = this.#text.startsWith('\ufeff', line) ? line + 1 : line;
        const margin = indentAt(this.#text, first);
        return first + margin.length === at ? margin : undefined;
    }

    /** How far the file indents an element past the one it is in. */
    #unit(): string {
        const [first] = elements(this.#root);
        const margin = first === undefined ? undefined : this.#margin(first.start);
        return margin === undefined || margin === '' ? UNIT : margin;
    }
}

/**
 * @internal `leaf` within an element of each name in `outer`, each after `line`, a line end and its
 * indentation, and `unit` more than the one it is in, or all on one line where there is none.
 *
 * Each element is indented a step deeper than the one it is in, by as much as the file indents, so
 * the elements stop once what is written passes `most` bytes, the bytes the file may have: the file
 * is refused for its bytes once it is read back, at the same byte, as what comes before that byte
 * is written all the same.
 */
export function nested(
    outer: readonly string[],
    leaf: string,
    [line, unit]: readonly [string | undefined, string],
    most: number,
): string {
    let before = line ?? '';
    let opens = before;
    let size = utf8(opens).length;
    const closes: string[] = [];
    for (const name of outer) {
        if (size > most) {
            break;
        }
        closes.push(`${before}</${name}>`);
        before += unit;
        const open = `<${name}>${before}`;
        opens += open;
        size += utf8(open).length;
    }
    return opens + leaf + closes.toReversed().join('');
}
