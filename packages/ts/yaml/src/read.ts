// A text read as YAML, within the caller's bounds, as the Rust crate `lunarlight-yaml` reads it.

import { utf8 } from '@nightworksio/lunarlight-bytes';

import { Document, type Held, type Member, type Stored } from './document.ts';
import { type Reason, YamlError } from './error.ts';
import { type Event, Parser } from './parser.ts';
import { OVERFLOW, plain } from './scalar.ts';
import { utf8Length } from './input.ts';
import { type ScalarStyle, ScanError } from './tokens.ts';

/** A mebibyte, the most bytes a text has by default. */
export const BYTES: number = 1024 * 1024;

/** The deepest a text nests by default. */
export const DEPTH = 64;

/**
 * The most values a text holds by default, each alias counted as the value it names.
 *
 * The densest megabyte without an alias, `[a,a,a,…]`, holds half a million, and no file kept by
 * hand comes near a hundred thousand. A text that passes it is nearly always one whose aliases
 * multiply.
 */
export const VALUES = 100_000;

/**
 * What a text is read within: how many bytes, how deep and how many values.
 *
 * The bytes bound the text, and they bound what its values say too: a text whose values, each
 * alias counted as the value it names, say more than this many bytes is refused, so no text reads
 * as more than a text of the same limit could write out in full. The depth is the most sequences
 * and mappings within each other, aliases followed: `{}` is one deep, `[{}]` two, and `1` none.
 * The values are every scalar, sequence, mapping and key, each alias counted as the value it
 * names. By default a mebibyte, 64 deep and a hundred thousand values.
 */
export interface Options {
    readonly bytes?: number;
    readonly depth?: number;
    readonly values?: number;
    /**
     * Whether a tagged scalar is read, off by default. A file of settings may name a value it
     * keeps elsewhere by a tag its own program reads, as `password: !secret db_password` does;
     * with tags taken such a scalar is read as text, kept with its tag as written, which
     * {@link Node.tag} answers. A tag is not followed, so `!!int 5` is the text `5`, and a tag on a
     * sequence or a mapping is refused still.
     */
    readonly tags?: boolean;
}

/**
 * The one document `text` holds.
 *
 * @throws {YamlError} `too_large` for a text longer than the options allow, before anything is
 * read; `syntax` for a text that is not YAML, `empty` for one that holds no document and
 * `documents` at the second document of one that holds more; `tag`, `merge_key`, `key`,
 * `duplicate_key`, `alias` and `overflow` at the first value or key the reader does not take;
 * `too_many`, `too_long` and `too_deep` at the first value that passes a bound, each alias counted
 * as the value it names
 */
export function read(text: string, options: Options = {}): Document {
    const reading = new Reading(text, options);
    const document = reading.documents('one').pop();
    if (document === undefined) {
        throw reading.error('empty', reading.length);
    }
    return document;
}

/**
 * Every document `text` holds, in order: none for a text that is empty, or comments alone. The
 * bounds are those of the text, not of each document: the values of all of them together are
 * counted against the options.
 *
 * @throws {YamlError} as {@link read} does, but for `empty` and `documents`, which a stream is
 * never refused with
 */
export function readAll(text: string, options: Options = {}): Document[] {
    return new Reading(text, options).documents('all');
}

/**
 * How much a value holds once its aliases are expanded: how many values, how many bytes of text
 * they say, and how many levels of sequences and mappings it spans.
 */
interface Spread {
    readonly values: number;
    readonly bytes: number;
    readonly levels: number;
}

const NOTHING: Spread = { values: 0, bytes: 0, levels: 0 };

/** A value an anchor is on: which one, and how much it holds. */
interface Anchored {
    readonly node: Stored;
    readonly spread: Spread;
}

/** A sequence or a mapping that is open while the text is read. */
interface Open {
    /** The value it is, whose items or members are filled in when it closes. */
    readonly node: Stored;
    /** Its anchor, or 0 where it has none. */
    readonly anchor: number;
    /** What was held before it, so that what it holds is the difference when it closes. */
    readonly before: Spread;
    /** The deepest level reached inside it, counted from the document. */
    deepest: number;
    /** Its items, for a sequence. */
    readonly items: Stored[] | undefined;
    /** Its members so far, for a mapping. */
    readonly members: Member[];
    /** Every key so far, to find one written twice. */
    readonly names: Set<string>;
    /** Whether a key is next, for a mapping. */
    keyNext: boolean;
    /** The last key, with where it starts: once a key is read, its value is next. */
    key: readonly [string, number];
}

/** One document while it is read. */
class Building {
    /** How many values are written. */
    length = 0;
    readonly open: Open[] = [];
    /**
     * Each anchor whose value is complete, by the parser's number for it. An anchor set again has
     * a new number, so an alias names the value its name was last on.
     */
    readonly anchors = new Map<number, Anchored>();
    /** The document's own value, which every document puts: one that says nothing is a null. */
    root: Stored = { at: 0, held: { kind: 'null' } };

    finish(): Document {
        return new Document(this.root, this.length);
    }

    /**
     * The value the anchor of number `anchor` is on. An anchor is known once its value is
     * complete. One that is on a sequence or a mapping still open names a value the alias is
     * inside. Any other is an anchor of an earlier document, which the parser numbers on and YAML
     * ends with its document.
     */
    anchored(anchor: number): Anchored | Reason {
        const anchored = this.anchors.get(anchor);
        if (anchored !== undefined) {
            return anchored;
        }
        return this.open.some((open) => open.anchor === anchor) ? 'alias' : 'syntax';
    }

    /** The innermost mapping, where the next node is a key of it. */
    awaitingKey(): Open | undefined {
        const last = this.open.at(-1);
        return last?.keyNext === true ? last : undefined;
    }

    /** A new value at `at`. */
    node(at: number, held: Held): Stored {
        this.length++;
        return { at, held };
    }

    /**
     * Puts the value `node` where the text stands: as the next item of the innermost sequence, as
     * the value of the innermost mapping's key, or as the document's own.
     */
    put(node: Stored): void {
        const last = this.open.at(-1);
        if (last === undefined) {
            this.root = node;
        } else if (last.items !== undefined) {
            last.items.push(node);
        } else {
            // A mapping is put a value only once its key is read.
            const [name, at] = last.key;
            last.members.push({ name, at, value: node });
            last.keyNext = true;
        }
    }
}

/** A text being read: its characters, where each starts in bytes, and the bounds. */
class Reading {
    readonly #text: Uint8Array;
    readonly #chars: string[];
    /** The byte each character starts at. */
    readonly #starts: number[];
    readonly #bytes: number;
    readonly #depth: number;
    readonly #values: number;
    readonly #tags: boolean;
    #spent: Spread = NOTHING;
    #document = new Building();

    constructor(text: string, options: Options) {
        this.#bytes = bound(options.bytes ?? BYTES);
        this.#depth = bound(options.depth ?? DEPTH);
        this.#values = bound(options.values ?? VALUES);
        this.#tags = options.tags === true;
        // A text is read as its UTF-8, where an unpaired surrogate is U+FFFD.
        this.#text = utf8(text);
        this.#chars = Array.from(text, (c) => (/^[\uD800-\uDFFF]$/u.test(c) ? '\uFFFD' : c));
        this.#starts = [];
        let at = 0;
        for (const c of this.#chars) {
            this.#starts.push(at);
            at += utf8Length(c);
        }
    }

    /** The length of the text, in bytes. */
    get length(): number {
        return this.#text.length;
    }

    error(reason: Reason, at: number): YamlError {
        return new YamlError(reason, this.#text, at, this.#limitOf(reason));
    }

    /** The bound `reason` says was passed, where it names one. */
    #limitOf(reason: Reason): number | undefined {
        switch (reason) {
            case 'too_large':
            case 'too_long':
                return this.#bytes;
            case 'too_deep':
                return this.#depth;
            case 'too_many':
                return this.#values;
            default:
                return undefined;
        }
    }

    /** The byte the character `index` starts at: the end of the text for one past it. */
    #byte(index: number): number {
        return this.#starts[index] ?? this.#text.length;
    }

    documents(stream: 'one' | 'all'): Document[] {
        if (this.#text.length > this.#bytes) {
            throw this.error('too_large', this.#bytes);
        }
        const documents: Document[] = [];
        const parser = new Parser(this.#chars);
        for (;;) {
            let parsed;
            try {
                parsed = parser.next();
            } catch (error) {
                throw this.error('syntax', this.#byte((error as ScanError).mark.index));
            }
            if (parsed === undefined) {
                return documents;
            }
            const [event, span] = parsed;
            const at = this.#byte(span.start.index);
            if (event.kind === 'DocumentStart' && stream === 'one' && documents.length > 0) {
                throw this.error('documents', at);
            }
            if (event.kind === 'DocumentEnd') {
                documents.push(this.#document.finish());
                this.#document = new Building();
            }
            const refused = this.#take(event, at, span.start.index);
            if (refused !== undefined) {
                throw this.error(refused, at);
            }
        }
    }

    /** Takes in one event of the parser, which is written at `at`. */
    #take(event: Event, at: number, index: number): Reason | undefined {
        const document = this.#document;
        const mapping = document.awaitingKey();
        switch (event.kind) {
            case 'Scalar':
            case 'SequenceStart':
            case 'MappingStart':
                if (event.tagged && (event.kind !== 'Scalar' || !this.#tags)) {
                    return 'tag';
                }
                if (event.kind === 'Scalar') {
                    return mapping === undefined
                        ? this.#scalar(
                              event.text,
                              event.style,
                              event.anchor,
                              at,
                              event.tagged,
                              index,
                          )
                        : this.#key(mapping, event.text, event.style, event.anchor, at);
                }
                if (mapping !== undefined) {
                    return 'key';
                }
                return this.#open(event.anchor, at, event.kind === 'SequenceStart');
            case 'Alias':
                return mapping === undefined ? this.#alias(event.anchor) : 'key';
            case 'SequenceEnd':
            case 'MappingEnd':
                // An end has the collection it ends open.
                for (const closed of document.open.splice(-1)) {
                    this.#close(closed);
                }
                return undefined;
            default:
                return undefined;
        }
    }

    /** Takes in the node `anchor` names again, where it may be put here. */
    #alias(anchor: number): Reason | undefined {
        const document = this.#document;
        const anchored = document.anchored(anchor);
        if (typeof anchored === 'string') {
            return anchored;
        }
        const refused = this.#reach(anchored.spread);
        if (refused === undefined) {
            document.put(anchored.node);
        }
        return refused;
    }

    /** Counts a value of `spread` where the text stands, and refuses the first that passes a bound. */
    #reach(spread: Spread): Reason | undefined {
        this.#spent = {
            values: this.#spent.values + spread.values,
            bytes: this.#spent.bytes + spread.bytes,
            levels: this.#spent.levels,
        };
        const open = this.#document.open;
        const deepest = open.length + spread.levels;
        const last = open.at(-1);
        if (last !== undefined) {
            last.deepest = Math.max(last.deepest, deepest);
        }
        if (this.#spent.values > this.#values) {
            return 'too_many';
        }
        if (this.#spent.bytes > this.#bytes) {
            return 'too_long';
        }
        return deepest > this.#depth ? 'too_deep' : undefined;
    }

    /** A scalar that is a key of `last`: the text it says, however it is written. */
    #key(
        last: Open,
        text: string,
        style: ScalarStyle,
        anchor: number,
        at: number,
    ): Reason | undefined {
        if (style === 'plain' && text === '<<') {
            return 'merge_key';
        }
        const document = this.#document;
        if (last.names.has(text)) {
            return 'duplicate_key';
        }
        last.names.add(text);
        const spread = { values: 1, bytes: bytesOf(text), levels: 0 };
        const refused = this.#reach(spread);
        if (refused !== undefined) {
            return refused;
        }
        if (anchor !== 0) {
            // An alias to a key names the value the key's scalar is.
            const value = held(text, style, true);
            if (value === 'overflow') {
                return value;
            }
            document.anchors.set(anchor, { node: document.node(at, value), spread });
        }
        last.key = [text, at];
        last.keyNext = false;
        return undefined;
    }

    /** A scalar that is a value. */
    #scalar(
        text: string,
        style: ScalarStyle,
        anchor: number,
        at: number,
        tagged: boolean,
        index: number,
    ): Reason | undefined {
        const spread = { values: 1, bytes: bytesOf(text), levels: 0 };
        const refused = this.#reach(spread);
        if (refused !== undefined) {
            return refused;
        }
        // A tagged scalar is text, whatever its tag says, and its tag is as it is written, which
        // white space and comments alone stand between and the other properties.
        const value: Held | 'overflow' = tagged
            ? { kind: 'string', value: text, style, anchored: anchor !== 0 }
            : held(text, style, anchor !== 0);
        const tag = tagged ? writtenTag(this.#chars, index) : undefined;
        if (value === 'overflow') {
            return value;
        }
        const document = this.#document;
        const node = document.node(at, value);
        if (tag !== undefined) {
            node.tag = tag;
        }
        if (anchor !== 0) {
            document.anchors.set(anchor, { node, spread });
        }
        document.put(node);
        return undefined;
    }

    /** A sequence or a mapping starts. */
    #open(anchor: number, at: number, sequence: boolean): Reason | undefined {
        const before = this.#spent;
        const refused = this.#reach({ values: 1, bytes: 0, levels: 1 });
        if (refused !== undefined) {
            return refused;
        }
        const document = this.#document;
        // Its items and members are known when it closes.
        const node = document.node(at, { kind: 'null' });
        document.open.push({
            node,
            anchor,
            before,
            deepest: document.open.length + 1,
            items: sequence ? [] : undefined,
            members: [],
            names: new Set(),
            keyNext: !sequence,
            key: ['', at],
        });
        return undefined;
    }

    /** The sequence or mapping `closed`, the innermost, ends. */
    #close(closed: Open): void {
        const document = this.#document;
        closed.node.held =
            closed.items === undefined
                ? { kind: 'mapping', members: closed.members }
                : { kind: 'sequence', items: closed.items };
        const parent = document.open.at(-1);
        if (parent !== undefined) {
            parent.deepest = Math.max(parent.deepest, closed.deepest);
        }
        if (closed.anchor !== 0) {
            const spread = {
                values: this.#spent.values - closed.before.values,
                bytes: this.#spent.bytes - closed.before.bytes,
                levels: closed.deepest - document.open.length,
            };
            document.anchors.set(closed.anchor, { node: closed.node, spread });
        }
        document.put(closed.node);
    }
}

/**
 * What the scalar `text` is: by the core schema where it is written plainly, and text otherwise,
 * which says how it is written and whether it is `anchored`.
 */
function held(text: string, style: ScalarStyle, anchored: boolean): Held | 'overflow' {
    if (style !== 'plain') {
        return { kind: 'string', value: text, style, anchored };
    }
    const value = plain(text);
    if (value === OVERFLOW) {
        return 'overflow';
    }
    if (value === undefined) {
        return { kind: 'string', value: text, style, anchored };
    }
    if (value === null) {
        return { kind: 'null' };
    }
    if (typeof value === 'boolean') {
        return { kind: 'bool', value };
    }
    return typeof value === 'bigint' ? { kind: 'integer', value } : { kind: 'float', value };
}

/** How many bytes of UTF-8 `text` takes. */
function bytesOf(text: string): number {
    let bytes = 0;
    for (const c of text) {
        bytes += utf8Length(c);
    }
    return bytes;
}

/** `limit` where it is a limit: whole, and not negative. */
function bound(limit: number): number {
    if (!Number.isInteger(limit) || limit < 0) {
        throw new RangeError('a limit is a whole number, and not negative');
    }
    return limit;
}

/** The white space and the line ends between properties; nothing past the text is none. */
const BLANKS: readonly (string | undefined)[] = [' ', '\t', '\n', '\r'];

/** What ends a tag or an anchor: white space, a line end, or a flow indicator. */
const ENDS: readonly (string | undefined)[] = [...BLANKS, ',', '[', ']', '{', '}'];

/**
 * The tag written among the properties that start at character `index` of `chars`: an anchor and a
 * tag, in either order, before the scalar, white space and comments between them. A tag is `!` and what follows up to a space, a line end
 * or a flow indicator, or a verbatim tag, `!<` up to its `>`. @internal
 */
export function writtenTag(chars: readonly string[], index: number): string | undefined {
    let at = index;
    for (;;) {
        let end = at;
        if (chars[at] === '!' && chars[at + 1] === '<') {
            while (end < chars.length && chars[end] !== '>') {
                end++;
            }
            end = Math.min(end + 1, chars.length);
        } else {
            while (end < chars.length && !ENDS.includes(chars[end])) {
                end++;
            }
        }
        const property = chars.slice(at, end).join('');
        if (property.startsWith('!')) {
            return property;
        }
        if (!property.startsWith('&')) {
            return undefined;
        }
        at = skipBlank(chars, end);
        while (chars[at] === '#') {
            while (at < chars.length && chars[at] !== '\n' && chars[at] !== '\r') {
                at++;
            }
            at = skipBlank(chars, at);
        }
    }
}

/** Where the white space from `at` on ends. */
function skipBlank(chars: readonly string[], at: number): number {
    let index = at;
    while (BLANKS.includes(chars[index])) {
        index++;
    }
    return index;
}
