// A scalar set at a path, with every other byte of the text as it was, as the Rust crate's `edit`
// sets one.
//
// A file of settings that a person keeps by hand says why each setting is what it is in the
// comments around it. A writer that reads the values and writes them out again loses every
// comment, every blank line and the order the author chose, so a program that changes one setting
// in a file someone else owns changes the bytes of that one value and no others.
//
// No edit is a guess: the text an edit writes is read again, and it is handed back only where its
// events are those of the old text but for the ones the edit says it writes. A slip in where its
// characters are placed, which would change another value with it, is refused as `layout`.

import { firstLineEnd, stepIndex, utf8, wellFormed } from '@nightworksio/lunarlight-bytes';

import { block } from './block.ts';
import { YamlError, type Reason } from './error.ts';
import { utf8Length } from './input.ts';
import { type Event, Parser } from './parser.ts';
import { BLANKS, own } from './properties.ts';
import { Options, type Quoting, read } from './read.ts';
import { plain } from './scalar.ts';
import { isText, key, type Scalar, scalar } from './spell.ts';
import type { ScalarStyle, Span } from './tokens.ts';

export type { Scalar } from './spell.ts';

/** How far a mapping made on the way is indented, where the text does not say. */
const STEP = 2;

/**
 * `text` with the scalar `path` names written as `value`.
 *
 * A step names a key of a mapping, or, where the value is a sequence, the item at an index written
 * in decimal digits, from 0, without a leading zero. The empty path names the document's own
 * value. Text keeps the style of the value it replaces where that style holds it, and is quoted
 * wherever a reader that the options' {@link Quoting} names would take it for anything else. A
 * value that already says what the new one says is left as it is.
 *
 * A text written over a block, after `|` or `>`, is a block of the same mark where one can hold it
 * there: its lines at the column the old ones stood at, the comment after its mark kept, and the
 * chomping indicator the one that says how the text ends. A folded block, after `>`, joins its lines
 * with spaces, so each line of the text is one line of it, with an empty line more where it would
 * join two. Where no block can hold the text, it is written as a text over any other scalar is, in
 * double quotes where it holds a line end.
 *
 * @throws {YamlError} whatever {@link read} refuses the text for; `no_path` where a key or an index
 * on the path is not there, `mismatch` where the path steps into a scalar or names an item by what
 * is no index, `not_scalar` where it names a sequence or a mapping, and `shared` where it reaches
 * its value through an alias or an anchor; the bounds over the text that would be written; and
 * `layout` at the old value where that text says anything else but the new value
 */
export function set(
    text: string,
    path: readonly string[],
    value: Scalar,
    options: Options = new Options(),
): string {
    return edit(text, path, value, options, false);
}

/**
 * `text` with the scalar `path` names written as `value`, as {@link set} writes it, and with the
 * keys on the way that a block mapping does not have added, each in a line of its own after the
 * mapping's last member, at the column of its keys and with the text's own line end. A text that
 * holds no document is an empty mapping.
 *
 * @throws {YamlError} as {@link set}, but for a key that is not there; `flow` where the key would be
 * added to a flow mapping, `no_path` where an index is not there, and `too_deep` where the path has
 * more steps than the depth of `options`, before anything is written, at the end of the mapping the
 * keys would be added to; and `layout` there where the text that would be written says anything
 * else but the keys added
 */
export function put(
    text: string,
    path: readonly string[],
    value: Scalar,
    options: Options = new Options(),
): string {
    return edit(text, path, value, options, true);
}

function edit(
    text: string,
    path: readonly string[],
    value: Scalar,
    options: Options,
    adds: boolean,
): string {
    const chars = Array.from(text);
    const quoting = options.quoting();
    const document = holdsOne(text, options, adds && path.length > 0);
    let written: string;
    let change: Change;
    if (document) {
        const found = new Walker(chars, path).walk();
        if (found.scalar) {
            written = replaced(chars, found, value, quoting);
            const fresh = (events: readonly Event[]) => holds(events, value, quoting);
            change = { from: found.event, to: found.event + 1, at: found.start, fresh };
        } else if (adds && found.place) {
            within(chars, path, found, options);
            const rest = path.slice(found.depth);
            written = added(chars, found, rest, value, options);
            const fresh = (events: readonly Event[]) => keyed(events, rest, value, quoting);
            change = { from: found.close, to: found.close, at: found.end, fresh };
        } else {
            throw refusal(adds && found.mapping ? 'flow' : 'no_path', chars, found.start);
        }
    } else {
        const empty = { column: 0, step: STEP, end: chars.length };
        within(chars, path, empty, options);
        written = added(chars, empty, path, value, options);
        const fresh = (events: readonly Event[]) => documented(events, path, value, quoting);
        change = { from: -1, to: -1, at: chars.length, fresh };
    }
    read(written, options);
    return checked(chars, written, change);
}

/**
 * Whether `text` holds a document, which it is refused for holding none of but where `adds` a key,
 * which makes one.
 *
 * @throws {YamlError} whatever {@link read} refuses the text for
 */
function holdsOne(text: string, options: Options, adds: boolean): boolean {
    try {
        read(text, options);
        return true;
    } catch (error) {
        if (adds && error instanceof YamlError && error.kind === 'empty') {
            return false;
        }
        throw error;
    }
}

/**
 * @internal What an edit writes in place of the events of a text: those from `from` up to `to`, a
 * negative place counted back from the end, as `fresh` takes them, and refused at `at` where the
 * text it writes says anything else.
 */
export interface Change {
    readonly from: number;
    readonly to: number;
    readonly at: number;
    readonly fresh: (events: readonly Event[]) => boolean;
}

/**
 * @internal `written`, where its events say what those of `chars` did but for what `change` writes.
 *
 * @throws {YamlError} `layout` at the place `change` names where they say anything else
 */
export function checked(chars: readonly string[], written: string, change: Change): string {
    const old = eventsOf(chars);
    const from = change.from < 0 ? old.length + change.from : change.from;
    const to = change.to < 0 ? old.length + change.to : change.to;
    if (!but(old, eventsOf(Array.from(written)), from, to, change.fresh)) {
        throw refusal('layout', chars, change.at);
    }
    return written;
}

/** @internal The events `chars` reads as, up to the first the parser refuses. */
export function eventsOf(chars: readonly string[]): Event[] {
    return Array.from(parsed(chars), ([event]) => event);
}

/**
 * @internal What each of `events` says, wherever it is: every event of a kind is made with its
 * fields in one order.
 */
export function said(events: readonly Event[]): string[] {
    return events.map((event) => JSON.stringify(event));
}

/**
 * @internal Whether `fresh` says what `old` does but for the events of `old` from `from` up to `to`,
 * which an edit writes as the events `written` takes: those of `fresh` from `from` on, up to the
 * ones that say what the rest of `old` does.
 */
export function but(
    old: readonly Event[],
    fresh: readonly Event[],
    from: number,
    to: number,
    written: (events: readonly Event[]) => boolean,
): boolean {
    const end = fresh.length - (old.length - to);
    const agree = (one: readonly Event[], other: readonly Event[]) =>
        JSON.stringify(said(one)) === JSON.stringify(said(other));
    return (
        end >= from &&
        agree(fresh.slice(0, from), old.slice(0, from)) &&
        agree(fresh.slice(end), old.slice(to)) &&
        written(fresh.slice(from, end))
    );
}

/**
 * @internal Whether `events` is one scalar that says what `value` does, to the readers `quoting`
 * names, with no anchor and no tag: what an edit writes in a scalar's place, or as an item.
 */
export function holds(events: readonly Event[], value: Scalar, quoting: Quoting): boolean {
    return events.length === 1 && saysAlone(events[0], value, quoting);
}

/** Whether `event` is a scalar that says what `value` does, with no anchor and no tag. */
function saysAlone(event: Event | undefined, value: Scalar, quoting: Quoting): boolean {
    return (
        event?.kind === 'Scalar' &&
        event.anchor === 0 &&
        !event.tagged &&
        same(event.text, event.style, value, quoting)
    );
}

/**
 * @internal Whether `events` is what adding the keys of `path` writes, each a mapping within the one
 * before but the last, which holds `value`: each key, a mapping opened after each but the last,
 * `value`, and the mappings closed again. None has an anchor or a tag.
 */
export function keyed(
    events: readonly Event[],
    path: readonly string[],
    value: Scalar,
    quoting: Quoting,
): boolean {
    const opened = path.length - 1;
    let at = 0;
    for (const [number, name] of path.entries()) {
        const named = events[at++];
        if (named?.kind !== 'Scalar' || named.anchor !== 0 || named.tagged || named.text !== name) {
            return false;
        }
        if (number < opened) {
            const mapping = events[at++];
            if (mapping?.kind !== 'MappingStart' || mapping.anchor !== 0 || mapping.tagged) {
                return false;
            }
        }
    }
    const closed = events.slice(at + 1);
    return (
        saysAlone(events[at], value, quoting) &&
        closed.length === opened &&
        closed.every(({ kind }) => kind === 'MappingEnd')
    );
}

/**
 * @internal Whether `events` is the document that adding the keys of `path` to a text that holds
 * none writes: a mapping that holds them, as {@link keyed} has them.
 */
export function documented(
    events: readonly Event[],
    path: readonly string[],
    value: Scalar,
    quoting: Quoting,
): boolean {
    const kinds = [events[0], events[1], events.at(-2), events.at(-1)].map((event) => event?.kind);
    const framed = ['DocumentStart', 'MappingStart', 'MappingEnd', 'DocumentEnd'];
    const [, mapping] = events;
    return (
        JSON.stringify(kinds) === JSON.stringify(framed) &&
        mapping?.kind === 'MappingStart' &&
        mapping.anchor === 0 &&
        !mapping.tagged &&
        keyed(events.slice(2, -2), path, value, quoting)
    );
}

/**
 * @internal The error of `reason` at character `at` of `chars`, with the byte it is at, and the
 * bound passed where it is one of passing a bound.
 */
export function refusal(
    reason: Reason,
    chars: readonly string[],
    at: number,
    limit?: number,
): YamlError {
    const before = chars.slice(0, at);
    const byte = before.reduce((sum, character) => sum + utf8Length(character), 0);
    return new YamlError(reason, utf8(chars.join('')), byte, limit);
}

/**
 * Refuses the keys of `path` added at `place` where the text would then nest deeper than `options`
 * allow: each step of a path is a collection within the one before, the document's own value the
 * first, so the mapping the last key is added to is as deep as the path is long.
 *
 * Such a text is refused once it is read back, but each key added is on a line of its own,
 * indented a step deeper than the one before, so what is written grows with the square of their
 * number: it is refused before it is written, where the keys would be added. @throws {YamlError}
 * `too_deep`
 */
function within(
    chars: readonly string[],
    path: readonly string[],
    place: Place,
    options: Options,
): void {
    const limit = options.limits().mostDepth();
    if (path.length > limit) {
        throw refusal('too_deep', chars, place.end, limit);
    }
}

/** What a path names in a text that was read, its places counted in characters. */
type Found =
    | {
          readonly scalar: true;
          /** Its event. */
          readonly event: number;
          /** Where its characters start and end, a block scalar's at its last line of text. */
          readonly start: number;
          readonly end: number;
          readonly style: ScalarStyle;
          readonly text: string;
          /** Whether it stands inside a flow collection. */
          readonly flow: boolean;
          /** Whether it is a mapping's value. */
          readonly member: boolean;
          /** Whether it is written with a tag, which a new value takes the place of. */
          readonly tagged: boolean;
          /**
           * The column of what holds it, which a block's indentation indicator counts from: a block
           * mapping's keys, or the `-` of a block sequence's item where the `-` is on its line. A
           * mapping's value written as nothing is told by it from what follows the mapping.
           */
          readonly holder: number | undefined;
      }
    | {
          readonly scalar: false;
          /** Where the collection starts. */
          readonly start: number;
          /** The event of its end. */
          readonly close: number;
          /** How many steps of the path name values that are there. */
          readonly depth: number;
          readonly mapping: boolean;
          /** Whether a key can be added to it: a block mapping. */
          readonly place: boolean;
          readonly column: number;
          readonly step: number;
          /** Where its last member ends. */
          readonly end: number;
      };

/** @internal Where a block mapping is added a key. */
export interface Place {
    readonly column: number;
    readonly step: number;
    readonly end: number;
}

/** A sequence or a mapping that is open while the path is looked for. */
interface Frame {
    readonly mapping: boolean;
    readonly flow: boolean;
    readonly at: number;
    /** How many steps of the path name it, where it is on the path. */
    readonly depth: number | undefined;
    key: string | undefined;
    index: number;
    /** The column its keys start at, for a block mapping. */
    readonly column: number | undefined;
    end: number;
}

/** The walk of a text's events, looking for what a path names, in characters. */
class Walker {
    readonly #chars: readonly string[];
    readonly #path: readonly string[];
    readonly #open: Frame[] = [];
    /** How far the text indents a block mapping within another, once a mapping has shown it. */
    #step: number | undefined;

    constructor(chars: readonly string[], path: readonly string[]) {
        this.#chars = chars;
        this.#path = path;
    }

    /**
     * What the path names. The document's own value is on the path, so the walk ends at the value
     * the path names, or at a collection on the path that closes without the next step: a text
     * that reads has one or the other.
     */
    walk(): Found {
        // A text is read as its UTF-8, where an unpaired surrogate is U+FFFD.
        const parser = new Parser(readable(this.#chars));
        for (let number = 0; ; number++) {
            // A text that reads has the value or the collection the walk ends at, before its end.
            const [event, span] = parser.next() as readonly [Event, Span];
            const found = this.#take(event, number, span.start.index, span.end.index);
            if (found !== undefined) {
                return found;
            }
        }
    }

    #take(event: Event, number: number, start: number, end: number): Found | undefined {
        switch (event.kind) {
            case 'Scalar': {
                const frame = this.#open.at(-1);
                if (frame?.mapping === true && frame.key === undefined) {
                    this.#key(frame, event.text);
                    return undefined;
                }
                return this.#scalar(event, number, start, end);
            }
            case 'Alias':
                if (this.#slot()[0] !== undefined) {
                    throw refusal('shared', this.#chars, start);
                }
                this.#ended(end);
                return undefined;
            case 'SequenceStart':
            case 'MappingStart':
                this.#opened(event.kind === 'MappingStart', event.anchor, start, end);
                return undefined;
            case 'SequenceEnd':
            case 'MappingEnd':
                // An end has the collection it ends open.
                return this.#open.splice(-1).map((closed) => this.#closed(closed, number, end))[0];
            default:
                return undefined;
        }
    }

    #scalar(
        event: Event & { kind: 'Scalar' },
        number: number,
        start: number,
        end: number,
    ): Found | undefined {
        const { text, style, anchor, tagged } = event;
        const [depth, flow] = this.#slot();
        if (depth === undefined) {
            this.#ended(this.#last(start, end));
            return undefined;
        }
        if (depth < this.#path.length) {
            throw refusal('mismatch', this.#chars, start);
        }
        if (anchor !== 0) {
            throw refusal('shared', this.#chars, start);
        }
        const frame = this.#open.at(-1);
        return {
            scalar: true,
            event: number,
            start,
            end: scalarEnd(this.#chars, start, end, style),
            style,
            text,
            flow,
            member: frame?.mapping === true,
            tagged,
            holder: this.#holderOf(frame, start),
        };
    }

    /**
     * Where a value off the path, from `start` to `end`, ends in the collection that holds it.
     *
     * A block scalar ends past the blank lines after it, which stay with it where a key is added
     * after it: a block that keeps its last line breaks reads them as its own. The parser's goes
     * on over the indentation of the line after them too, which is that line's.
     *
     * A value written as nothing has no characters, and the parser places it at what is written
     * next: its key's `:`, or, for a key without one, whatever follows the key. What stands at the
     * column of the mapping's keys or deeper is the mapping's own, so the value ends there, on a
     * line of the mapping: the `:` of an empty key, and that of a key after `?` on a line before
     * it, has indentation alone before it. What stands less deep is the line after the mapping.
     */
    #last(start: number, end: number): number {
        const keys = this.#open.at(-1)?.column;
        const own = start === end && keys !== undefined && column(this.#chars, end) >= keys;
        return own ? end : unindented(this.#chars, end);
    }

    /**
     * The column of what holds the scalar at `start` in `frame`, a block: its mapping's keys' or
     * its sequence's dash. Nothing in a flow collection or at the root.
     */
    #holderOf(frame: Frame | undefined, start: number): number | undefined {
        if (frame === undefined || frame.flow) {
            return undefined;
        }
        return frame.mapping ? frame.column : dash(this.#chars, start);
    }

    /** The mapping `frame` has the key `name`, which starts at `start`. */
    #key(frame: Frame, name: string): void {
        frame.key = name;
    }

    #opened(mapping: boolean, anchor: number, start: number, end: number): void {
        const [depth] = this.#slot();
        if (depth !== undefined) {
            if (depth === this.#path.length) {
                throw refusal('not_scalar', this.#chars, start);
            }
            if (anchor !== 0) {
                throw refusal('shared', this.#chars, start);
            }
            if (!mapping && stepIndex(String(this.#path[depth])) === undefined) {
                throw refusal('mismatch', this.#chars, start);
            }
        }
        // A mapping of one pair inside a flow sequence, `[a: 1]`, has no bracket of its own, and is
        // flow as all it stands in is.
        const last = this.#open.at(-1);
        const flow = last?.flow === true || opensFlow(this.#chars, start, end);
        // A block mapping's event ends where its first entry starts, at its key or at the `?`
        // before it, past any anchor: the column its keys are written at.
        const at = mapping && !flow ? column(this.#chars, end) : undefined;
        const parent = last?.column;
        // A block mapping within another stands deeper than it.
        if (this.#step === undefined && parent !== undefined && at !== undefined) {
            this.#step = at - parent;
        }
        this.#open.push({
            mapping,
            flow,
            at: start,
            depth,
            key: undefined,
            index: 0,
            column: at,
            end,
        });
    }

    /** The innermost collection, `closed`, closes, its event the `number`th and ending at `end`. */
    #closed(closed: Frame, number: number, end: number): Found | undefined {
        const last = closed.flow ? end : closed.end;
        // A collection on the path that has the next step never closes: the walk ends at the value
        // that step names, or deeper. One that closes does not have it.
        if (closed.depth !== undefined) {
            return {
                scalar: false,
                start: closed.at,
                close: number,
                depth: closed.depth,
                mapping: closed.mapping,
                place: closed.mapping && !closed.flow,
                column: closed.column ?? 0,
                step: this.#step ?? STEP,
                end: last,
            };
        }
        this.#ended(last);
        return undefined;
    }

    /**
     * Where the value the text stands at is on the path: how many steps of it name the value, where
     * they all do, and whether it stands in a flow collection. The innermost collection moves on to
     * its next key or item.
     */
    #slot(): readonly [number | undefined, boolean] {
        const frame = this.#open.at(-1);
        if (frame === undefined) {
            return [0, false];
        }
        const name = frame.key;
        frame.key = undefined;
        const next = frame.index++;
        const step = frame.depth === undefined ? undefined : this.#path[frame.depth];
        if (frame.depth === undefined || step === undefined) {
            return [undefined, frame.flow];
        }
        const names = frame.mapping ? name === step : stepIndex(step) === next;
        return [names ? frame.depth + 1 : undefined, frame.flow];
    }

    /** A value ends at `end`, and so does the last of every open collection, all of which hold it. */
    #ended(end: number): void {
        for (const frame of this.#open) {
            frame.end = Math.max(frame.end, end);
        }
    }
}

/**
 * Whether the event of a collection from `start` to `end` opens one in brackets. Such an event goes
 * on past its bracket, and past the white space and the comment after it. A block collection's is
 * empty, or ends at its first entry after an anchor, which may start with a bracket of its own, as
 * the item of `- [a]` does. @internal
 */
export function opensFlow(chars: readonly string[], start: number, end: number): boolean {
    const at = own(chars, start);
    return end > at && (chars[at] === '[' || chars[at] === '{');
}

/**
 * Where the scalar of `style` whose event is from `start` to `end` ends itself: a quoted one past its
 * closing quote, where the parser's goes on over the comment after it, and a block with its last
 * line that holds anything. No other scalar ends in white space. @internal
 */
export function scalarEnd(
    chars: readonly string[],
    start: number,
    end: number,
    style: ScalarStyle,
): number {
    const quoted = style === 'single' || style === 'double';
    return quoted ? closing(chars, start) : trimmed(chars, end);
}

/**
 * Where the quoted scalar whose properties start at `start` ends: past its closing quote. A `'` is
 * written twice inside single quotes, and `\` escapes the character after it inside double quotes.
 */
function closing(chars: readonly string[], start: number): number {
    const at = own(chars, start);
    const quote = chars[at];
    // The parser read the scalar, so its closing quote stands before the end of the text.
    for (let index = at + 1; ; index++) {
        const character = chars[index];
        if (quote === '"' && character === '\\') {
            index++;
        } else if (character === quote) {
            // A `'` written twice inside single quotes is one. The parser refuses a `'` right after
            // a closing `"`, so only a single quote is ever doubled.
            if (chars[index + 1] !== "'") {
                return index + 1;
            }
            index++;
        }
    }
}

/**
 * The column of character `at`: how many characters stand before it on its line, past a byte order
 * mark that starts the line, which is no part of it to the parser. @internal
 */
export function column(chars: readonly string[], at: number): number {
    let line = at;
    while (line > 0 && chars[line - 1] !== '\n' && chars[line - 1] !== '\r') {
        line--;
    }
    // What `at` names is a key or a dash, never a mark.
    while (chars[line] === '\uFEFF') {
        line++;
    }
    return at - line;
}

/**
 * The column of the `-` that the line of character `start` holds just before it, past white space
 * alone: that of the item a scalar at `start` is.
 */
function dash(chars: readonly string[], start: number): number | undefined {
    let at = start;
    while (chars[at - 1] === ' ' || chars[at - 1] === '\t') {
        at--;
    }
    return chars[at - 1] === '-' ? column(chars, at - 1) : undefined;
}

/** `end` moved back over the white space and the line breaks before it. */
function trimmed(chars: readonly string[], end: number): number {
    let at = end;
    while (BLANKS.includes(chars[at - 1])) {
        at--;
    }
    return at;
}

/**
 * A scalar's `end` moved back over the indentation of its line, where something is written after
 * it on that line: to the start of the line.
 *
 * Spaces before a scalar's end are always the indentation of a line: a block scalar's span runs on
 * past its last character, over line breaks and onto the next line's indentation, which is spaces
 * alone, and a value written as nothing stands where the next thing is written, which the walker
 * tells from a line of the value's own mapping before it asks. Every other scalar ends on a
 * character of its own, and stays where it is. @internal
 */
export function unindented(chars: readonly string[], end: number): number {
    let at = end;
    while (chars[at - 1] === ' ') {
        at--;
    }
    const next = chars[end];
    return next !== undefined && !BLANKS.includes(next) ? at : end;
}

/** The line end of the text's first line, or `\n` for a text of one line. */
export function lineEnd(chars: readonly string[]): string {
    // YAML reads a lone `\r` as a line break, so it is one a text may be written with.
    return firstLineEnd(chars) ?? '\n';
}

/** Where the line `end` is on ends, past its line end, or `end` itself where a line starts. */
export function afterLine(chars: readonly string[], end: number): number {
    if (end === 0 || chars[end - 1] === '\n' || chars[end - 1] === '\r') {
        return end;
    }
    const rest = chars.slice(end).findIndex((c) => c === '\n' || c === '\r');
    if (rest < 0) {
        return chars.length;
    }
    const at = end + rest;
    return at + (chars[at] === '\r' && chars[at + 1] === '\n' ? 2 : 1);
}

/**
 * The text with the target written as `value`, or as it is where it says the same already.
 *
 * @throws {YamlError} `no_path` for a value written as nothing that no new value has a place after:
 * one whose key has no `:` after it, as `? a` and `{a}` are written, whatever `:` of another mapping
 * follows it, or one that stands at the start of a line, as the value of a document that says
 * nothing
 */
function replaced(
    chars: readonly string[],
    target: Found & { scalar: true },
    value: Scalar,
    quoting: Quoting,
): string {
    if (says(target, value, quoting)) {
        return chars.join('');
    }
    // A block takes a text as a block where one can hold it.
    const written =
        (target.style === 'literal' || target.style === 'folded') && typeof value === 'string'
            ? block(chars, own(chars, target.start), target.holder, value, lineEnd(chars))
            : undefined;
    if (written !== undefined) {
        return [...chars.slice(0, target.start), written[1], ...chars.slice(written[0])].join('');
    }
    let spelled = scalar(value, target.style, target.flow, quoting);
    let [start, end] = [target.start, target.end];
    if (target.text === '' && target.style === 'plain' && !target.tagged) {
        // The parser places a value of a mapping written as nothing at its key's `:`, white space
        // before the `:` or not, so it is written after the `:`, a space before it. A value whose
        // key has no `:` is placed at whatever comes next, which can be a `:` that begins a plain
        // scalar, as `:a` does after `?` alone on its line: that `:` is no key's, and writing after
        // it would change the scalar. So can a `:` less deep than the keys of the value's block
        // mapping, as the one after `a:`, `  ? k` is at the start of its line: it is the `:` of a
        // key written as nothing in the mapping around, and what is written after it is that key's
        // value. A flow mapping has no such column, and nothing is less deep than none.
        if (
            target.member &&
            (chars[start] !== ':' ||
                !endsNothing(chars[start + 1], target.flow) ||
                column(chars, start) < (target.holder ?? 0))
        ) {
            throw refusal('no_path', chars, target.start);
        }
        const placed = target.member ? start + 1 : afterDash(chars, start);
        const before = chars[placed - 1];
        if (before === '\n' || before === '\r') {
            throw refusal('no_path', chars, target.start);
        }
        // A space parts it from what stands before it. What follows it is white space, a line end,
        // `,`, `]` or `}`, or the end of the text, as a value written as nothing ends there.
        const lead = before === ' ' || before === '\t' ? '' : ' ';
        [start, end, spelled] = [placed, placed, lead + spelled];
    }
    return [...chars.slice(0, start), spelled, ...chars.slice(end)].join('');
}

/**
 * Whether a value written as nothing ends where `next` stands: at white space, a line end or the
 * end of the text. A `:` before anything else begins a plain scalar. In a flow collection the
 * parser ends such a value at nothing else but `,`, `]` and `}`, so it always ends there.
 */
function endsNothing(next: string | undefined, flow: boolean): boolean {
    return (
        flow ||
        next === undefined ||
        next === ' ' ||
        next === '\t' ||
        next === '\r' ||
        next === '\n'
    );
}

/**
 * Where an item written as nothing at `start` is written: there, or, where a comment stands before
 * `start` on its line, straight after the item's `-`. Where there is a comment and no `-`, it is the
 * start of the line, after the line end before it, where nothing can be written: no such item is on
 * the first line, since a document that holds nothing but a comment there holds no document.
 * @internal
 */
export function afterDash(chars: readonly string[], start: number): number {
    const line = start - column(chars, start);
    const onLine = chars.slice(line, start);
    const hash = onLine.indexOf('#');
    if (hash < 0) {
        return start;
    }
    return line + onLine.slice(0, hash).lastIndexOf('-') + 1;
}

/** Whether the target already says what `value` says, a text to the readers `quoting` names. */
function says(target: Found & { scalar: true }, value: Scalar, quoting: Quoting): boolean {
    // A tag says something of the value the new one does not.
    return !target.tagged && same(target.text, target.style, value, quoting);
}

/**
 * Whether the scalar `text` of `style` says what `value` does, a text to the readers `quoting`
 * names.
 */
function same(text: string, style: ScalarStyle, value: Scalar, quoting: Quoting): boolean {
    const held = style === 'plain' ? plain(text) : text;
    return held === value || (text === value && isText(text, quoting));
}

/**
 * @internal The text with the keys of `path` added after the line `end` is on, at the place's
 * column, each a mapping within the one before but the last, which holds `value`.
 *
 * Each line is indented a step deeper than the one before, by as much as the text indents, so the
 * lines stop once the text passes its bytes: it is refused for them once it is read back, at the
 * same byte, as what comes before that byte is written all the same.
 */
export function added(
    chars: readonly string[],
    place: Place,
    path: readonly string[],
    value: Scalar,
    options: Options,
): string {
    const quoting = options.quoting();
    const end = lineEnd(chars);
    const [from, to, lead] = opening(chars, place.end);
    const before = chars.slice(0, from).join('');
    const room = options.limits().mostBytes() - utf8(before).length;
    let lines = lead;
    let size = utf8(lead).length;
    for (const [number, name] of path.entries()) {
        if (size > room) {
            break;
        }
        let line = `${' '.repeat(place.column + number * place.step)}${key(name, quoting)}:`;
        if (number === path.length - 1) {
            line += ` ${scalar(value, undefined, false, quoting)}`;
        }
        line += end;
        lines += line;
        size += utf8(line).length;
    }
    return [before, lines, ...chars.slice(to)].join('');
}

/**
 * Where a line is added after the one that `end` is on: the characters it takes the place of, from
 * the first to past the last, and the line end it is given before it.
 *
 * A text that does not end in a line end is given one before the line, but for one whose last line
 * is spaces alone: a block that keeps its line ends reads such a line as one of them where a line
 * end follows it, and at the end of the text only where it is as deep as the block's lines, or
 * where the block has no other line. Where ending the line would make it one more, it holds nothing
 * the text says, and what is added takes its place. A tab may be a block's text, and is never taken
 * away. @internal
 */
export function opening(
    chars: readonly string[],
    end: number,
): readonly [from: number, to: number, lead: string] {
    const at = afterLine(chars, end);
    const last = chars.at(-1);
    if (at < chars.length || last === undefined || last === '\n' || last === '\r') {
        return [at, at, ''];
    }
    const lead = lineEnd(chars);
    // A line that holds more than spaces reads the same with a line end after it, as the end of the
    // text ends it, so only one of spaces alone can be made one more.
    if (alike(chars, [...chars, ...Array.from(lead)])) {
        return [at, at, lead];
    }
    return [Math.max(chars.lastIndexOf('\n'), chars.lastIndexOf('\r')) + 1, at, ''];
}

/** `chars` as the parser reads them: an unpaired surrogate as U+FFFD, as its UTF-8 is read. */
function readable(chars: readonly string[]): string[] {
    return Array.from(wellFormed(chars.join('')));
}

/**
 * Whether two texts read as the same events, wherever each is. A text the parser refuses reads as
 * the events before the refusal.
 */
export function alike(one: readonly string[], other: readonly string[]): boolean {
    // Every event of a kind is made with its fields in one order.
    const events = (chars: readonly string[]) => Array.from(parsed(chars), ([event]) => event);
    return JSON.stringify(events(one)) === JSON.stringify(events(other));
}

/**
 * The events `chars` reads as, up to the first the parser refuses, each with where it is.
 * @internal
 */
export function* parsed(chars: readonly string[]): Generator<readonly [Event, Span]> {
    const parser = new Parser(readable(chars));
    try {
        for (let next = parser.next(); next !== undefined; next = parser.next()) {
            yield next;
        }
    } catch {
        // What the parser refuses ends the events.
    }
}
