// A text read as YAML, within the caller's bounds, as the Rust crate `lunarlight-yaml` reads it.

import {
    counts,
    Limits as BytesLimits,
    thrownAs,
    utf8,
    wellFormed,
} from '@nightworksio/lunarlight-shared';

import { Document, type Held, type Member, type Stored } from './document.ts';
import { type Reason, YamlError } from './error.ts';
import { type Event, Parser } from './parser.ts';
import { properties } from './properties.ts';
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
 * The most a reader takes on: how many bytes, and how deep.
 *
 * The bytes bound the text, and they bound what its values say too: a text whose values, each
 * alias counted as the value it names, say more than this many bytes is refused, so no text reads
 * as more than a text of the same limit could write out in full. The depth is the most sequences
 * and mappings within each other, aliases followed: `{}` is one deep, `[{}]` two, and `1` none.
 * Nothing here recurses, so the depth does not guard this package's stack; it is there because the
 * code that takes a value from here may recurse over it.
 *
 * By default {@link BYTES} and {@link DEPTH}: a file of settings or a workflow kept by hand is
 * some tens of kilobytes, and nothing written by a person nests 64 deep. `new Limits()` gives
 * those, and each method that sets a bound answers new limits.
 */
export class Limits extends BytesLimits {
    /** At most `bytes` bytes, at most `depth` deep: a `RangeError` where either is no count. */
    constructor(bytes: number = BYTES, depth: number = DEPTH) {
        super(bytes, depth);
    }
}

/**
 * What a plain `<<` key is: `refused`, as `merge_key`, or `plain`, the key `<<` it is written as.
 *
 * In YAML 1.1 a key `<<` merges the members of the mappings its value names into the mapping it is
 * a key of. The core schema of YAML 1.2 has no such type, so to a reader of it alone `<<` is a key
 * like any other, as it is to GitHub's reader of workflows. Nothing here merges: the readers that
 * do disagree on what a merge says. Written in quotes, `"<<"` is the key `<<` whichever is set,
 * and with `plain` a key twice is refused still.
 */
export type MergeKeys = 'refused' | 'plain';

/** Every way a plain `<<` key is read, the default first, by the names the Rust crate gives them. */
export const MERGE_KEYS: readonly MergeKeys[] = Object.freeze(['refused', 'plain']);

/**
 * Which readers a text that an edit writes is quoted for: `core`, where the core schema of YAML 1.2
 * reads anything but text, or `yaml_1_1`, where YAML 1.1 does as well.
 *
 * Many programs still read YAML 1.1, whose types take more words and forms: `title: no` is false to
 * one, and `at: 1:30` ninety. By the definitions of <https://yaml.org/type/>, `yaml_1_1` quotes
 *
 * - a boolean: `y`, `yes`, `n`, `no`, `on` and `off`, in any case;
 * - an integer: `0b101`, `-0x1f`, `1_000`, and `1:30` in base 60;
 * - a float: `1_000.5`, `1:30.5`, and any digits and points after a point, `1.2.3` among them;
 * - a date and a time: `2001-12-14`, `2001-12-14 21:59:43.10 -5`;
 * - the merge key `<<` and the default value `=`.
 *
 * Where readers of YAML 1.1 differ on a form, such as `nO` or `01:30`, it is quoted. How a text is
 * read does not change: `no` written plainly is text here still.
 */
export type Quoting = 'core' | 'yaml_1_1';

/** Every choice of {@link Quoting}, the default first, by the names the Rust crate gives them. */
export const QUOTING: readonly Quoting[] = Object.freeze(['core', 'yaml_1_1']);

/**
 * What a text is read within: its {@link Limits}, how many values, whether a tagged scalar is read,
 * and what a plain `<<` key is; and which readers an edit quotes a text for.
 *
 * The values are every scalar, sequence, mapping and key, each alias counted as the value it
 * names. By default the default limits and a hundred thousand values. The count is checked when the
 * options are made, so no options are handed on whose count is none. Options cannot be changed once
 * made, so one set of them is safely shared.
 */
export class Options {
    readonly #limits: Limits;
    readonly #values: number;
    readonly #tags: boolean;
    readonly #mergeKeys: MergeKeys;
    readonly #quoting: Quoting;

    /**
     * Options of `given`, each left out its default. `tags` says whether a tagged scalar is read,
     * off by default. A file of settings may name a value it keeps elsewhere by a tag its own
     * program reads, as `password: !secret db_password` does; with tags taken such a scalar is read
     * as text, kept with its tag as written, which {@link Node.tag} answers. A tag is not followed,
     * so `!!int 5` is the text `5`, and a tag on a sequence or a mapping is refused still.
     * `mergeKeys` says what a plain `<<` key is, as {@link MergeKeys} says, `refused` by default, and
     * `quoting` which readers an edit quotes a text for, as {@link Quoting} says, `core` by default.
     *
     * @throws {RangeError} where `values` is no count: a whole number, and not negative; or where
     * `mergeKeys` is none of {@link MERGE_KEYS} or `quoting` none of {@link QUOTING}
     */
    constructor(
        given: {
            readonly limits?: Limits;
            readonly values?: number;
            readonly tags?: boolean;
            readonly mergeKeys?: MergeKeys;
            readonly quoting?: Quoting;
        } = {},
    ) {
        this.#limits = given.limits ?? new Limits();
        [this.#values] = counts(given.values ?? VALUES);
        this.#tags = given.tags === true;
        const mergeKeys = given.mergeKeys ?? 'refused';
        if (!MERGE_KEYS.includes(mergeKeys)) {
            throw new RangeError('`mergeKeys` is `refused` or `plain`');
        }
        this.#mergeKeys = mergeKeys;
        const quoting = given.quoting ?? 'core';
        if (!QUOTING.includes(quoting)) {
            throw new RangeError('`quoting` is `core` or `yaml_1_1`');
        }
        this.#quoting = quoting;
    }

    /** The bytes and the depth read. */
    limits(): Limits {
        return this.#limits;
    }

    /** The most values read, each alias counted as the value it names. */
    values(): number {
        return this.#values;
    }

    /** Whether a tagged scalar is read. */
    tags(): boolean {
        return this.#tags;
    }

    /** What a plain `<<` key is. */
    mergeKeys(): MergeKeys {
        return this.#mergeKeys;
    }

    /** Which readers an edit quotes a text for. */
    quoting(): Quoting {
        return this.#quoting;
    }
}

/**
 * The one document `text` holds.
 *
 * @throws {YamlError} `too_large` for a text longer in UTF-8 than the options allow, before any of
 * its characters is looked at; `syntax` for a text that is not YAML, `empty` for one that holds no
 * document and `documents` at the second document of one that holds more; `tag`, `merge_key` where
 * the options refuse a merge key, `key`, `duplicate_key`, `alias` and `overflow` at the first value
 * or key the reader does not take; `too_many`, `too_long` and `too_deep` at the first value that
 * passes a bound, each alias counted as the value it names
 */
export function read(text: string, options: Options = new Options()): Document {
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
export function readAll(text: string, options: Options = new Options()): Document[] {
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
    /**
     * The key whose value is next, with where it starts, for a mapping. A mapping without one
     * has a key next.
     */
    key: [string, number] | undefined;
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
        return last?.items === undefined && last?.key === undefined ? last : undefined;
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
            const [name, at] = last.key as readonly [string, number];
            last.members.push({ name, at, value: node });
            last.key = undefined;
        }
    }
}

/** A text being read: its characters, where each starts in bytes, and the bounds. */
class Reading {
    readonly #text: Uint8Array;
    readonly #chars: string[];
    /** The byte each character starts at. */
    readonly #starts: number[];
    /**
     * The UTF-16 code unit each character starts at, which a text value keeps for its node, and
     * last the length of the text in code units.
     */
    readonly #units: number[];
    readonly #bytes: number;
    readonly #depth: number;
    readonly #values: number;
    readonly #tags: boolean;
    readonly #mergeKeys: MergeKeys;
    #spent: Spread = NOTHING;
    #document = new Building();

    constructor(text: string, options: Options) {
        const limits = options.limits();
        this.#bytes = limits.mostBytes();
        this.#depth = limits.mostDepth();
        this.#values = options.values();
        this.#tags = options.tags();
        this.#mergeKeys = options.mergeKeys();
        // A text is read as its UTF-8, where an unpaired surrogate is U+FFFD, and is held to the
        // bound before any of its characters is looked at. Each UTF-16 code unit is at least one
        // byte, so no more than one unit past the bound is encoded: a text with more is too large
        // whatever it holds, and what was encoded is enough for the line the error names, as a
        // `\r` just before the bound ends no line where a `\n` follows it.
        this.#text = utf8(text.slice(0, this.#bytes + 1));
        if (this.#text.length > this.#bytes) {
            throw this.error('too_large', this.#bytes);
        }
        this.#chars = Array.from(wellFormed(text));
        this.#starts = [];
        this.#units = [];
        let at = 0;
        let unit = 0;
        for (const c of this.#chars) {
            this.#starts.push(at);
            this.#units.push(unit);
            at += utf8Length(c);
            unit += c.length;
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

    /**
     * The code unit the character `index` starts at: the end of the text for one past it, which is
     * held after the last character's, so that every index a scalar is found at is one held.
     */
    #unit(index: number): number {
        return Number(this.#units[index]);
    }

    /** The byte the character `index` starts at: the end of the text for one past it. */
    #byte(index: number): number {
        return this.#starts[index] ?? this.#text.length;
    }

    documents(stream: 'one' | 'all'): Document[] {
        const documents: Document[] = [];
        const parser = new Parser(this.#chars);
        for (;;) {
            let parsed;
            try {
                parsed = parser.next();
            } catch (error) {
                throw this.error('syntax', this.#byte(thrownAs(error, ScanError).mark.index));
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
                        : this.#key(mapping, event.text, event.style, event.anchor, at, index);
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
        // A refusal ends the reading, so what is put before it is never read.
        document.put(anchored.node);
        return this.#reach(anchored.spread);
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

    /**
     * A scalar that is a key of `last`: the text it says, however it is written, but for a plain
     * `<<` that the options refuse.
     */
    #key(
        last: Open,
        text: string,
        style: ScalarStyle,
        anchor: number,
        at: number,
        index: number,
    ): Reason | undefined {
        if (style === 'plain' && text === '<<' && this.#mergeKeys === 'refused') {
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
            const value = held(text, style, this.#unit(index));
            if (value === 'overflow') {
                return value;
            }
            document.anchors.set(anchor, { node: document.node(at, value), spread });
        }
        last.key = [text, at];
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
            ? {
                  kind: 'string',
                  value: text,
                  style,
                  anchored: anchor !== 0,
                  unit: this.#unit(index),
              }
            : held(text, style, this.#unit(index));
        const tag = tagged ? properties(this.#chars, index).tag : undefined;
        if (value === 'overflow') {
            return value;
        }
        const document = this.#document;
        const node = document.node(at, value);
        if (tag !== undefined) {
            node.tag = tag;
        }
        // An anchor of 0 is none, which no alias names, so what is held under it is never read.
        document.anchors.set(anchor, { node, spread });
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
            key: undefined,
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
        // An anchor of 0 is none, which no alias names, so what is held under it is never read.
        const spread = {
            values: this.#spent.values - closed.before.values,
            bytes: this.#spent.bytes - closed.before.bytes,
            levels: closed.deepest - document.open.length,
        };
        document.anchors.set(closed.anchor, { node: closed.node, spread });
        document.put(closed.node);
    }
}

/**
 * What the scalar `text` is: by the core schema where it is written plainly, and text otherwise,
 * which says how it is written and the code `unit` it starts at. Such text is never written as
 * nothing plainly, which only a tag makes text, so whether it is anchored says nothing of it.
 */
function held(text: string, style: ScalarStyle, unit: number): Held | 'overflow' {
    if (style !== 'plain') {
        return { kind: 'string', value: text, style, unit };
    }
    const value = plain(text);
    if (value === OVERFLOW) {
        return 'overflow';
    }
    if (value === undefined) {
        return { kind: 'string', value: text, style, unit };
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
