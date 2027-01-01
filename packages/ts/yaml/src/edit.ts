// A scalar set at a path, with every other byte of the text as it was, as the Rust crate's `edit`
// sets one. A `Yaml` makes each edit on the text and the document it keeps.
//
// A file of settings that a person keeps by hand says why each setting is what it is in the
// comments around it. A writer that reads the values and writes them out again loses every
// comment, every blank line and the order the author chose, so a program that changes one setting
// in a file someone else owns changes the bytes of that one value and no others.
//
// No edit is a guess: the text an edit writes is read again, and it is handed back only where its
// events are those of the old text but for the ones the edit says it writes. A slip in where its
// characters are placed, which would change another value with it, is refused as `layout`.

import { firstLineEnd, stepIndex, utf8, wellFormed } from '@nightworksio/lunarlight-shared';

import { block, lineStop } from './block.ts';
import type { Document } from './document.ts';
import { YamlError, type Reason } from './error.ts';
import { utf8Length } from './input.ts';
import { membersOf, withKeys } from './items.ts';
import { blockOf, flowOf, holdsSome, type Layout, layoutOf } from './layout.ts';
import { type Event, Parser } from './parser.ts';
import { planted } from './plant.ts';
import { BLANKS, own, properties } from './properties.ts';
import { type Options, type Quoting, read } from './read.ts';
import { plain } from './scalar.ts';
import { isText, type Scalar, scalar, Tagged } from './spell.ts';
import type { ScalarStyle, Span } from './tokens.ts';
import { type Piece, pieces, type Tree, unsound } from './tree.ts';

/**
 * @internal Which keys on the way an edit adds: `nothing`, where a path that names nothing is refused;
 * `last`, those a block mapping does not have, after its last member; or the same before the member
 * at an index, from 0, where the number of its members is the place after the last.
 */
export type Adds = 'nothing' | 'last' | number;

/**
 * Whether the keys are added to a mapping of `count` members where `adds` says: before the one at the
 * index it answers, or after the last.
 *
 * @throws {YamlError} `no_path` at `at` of `chars` where the mapping has no such place
 */
function beforeOf(
    adds: Adds,
    count: number,
    chars: readonly string[],
    at: number,
): number | undefined {
    if (typeof adds !== 'number') {
        return undefined;
    }
    if (!Number.isInteger(adds) || adds < 0 || adds > count) {
        throw refusal('no_path', chars, at);
    }
    return adds === count ? undefined : adds;
}

/** What an edit writes: the text, and what it has in place of the old one's events. */
interface Made {
    readonly written: string;
    readonly pieces: readonly Piece[];
    /** The events of the old text it writes in place of, from the first to past the last. */
    readonly from: number;
    readonly to: number;
    /** Where it is refused where it says anything else. */
    readonly at: number;
}

/**
 * @internal `text`, which holds a document where `held` says so, with the scalar `path` names
 * written as `value`, and the keys on the way that a block mapping does not have added where `adds`
 * says; and the document the text it writes reads as. A text that holds no document is given one, a
 * mapping of the keys of `path`, and so is a value written as nothing that the path steps into.
 *
 * @throws {YamlError} as `Yaml.set`, `Yaml.put` and `Yaml.putAt` say
 */
export function edited(
    text: string,
    held: boolean,
    path: readonly string[],
    value: Tree,
    options: Options,
    adds: Adds,
): [string, Document] {
    const chars = Array.from(text);
    const old = readsOf(chars);
    const asked = { chars, old, path, value, options, adds, layout: layoutOf(chars, old) };
    const made = held ? placed(asked) : whole(asked);
    const document = read(made.written, options);
    const fresh = (events: readonly Read[], now: readonly string[]) =>
        writes(held ? events : inDocument(events), now, made.pieces, options.quoting());
    return [checked(chars, old, made.written, { ...made, fresh }), document];
}

/** What an edit is asked: the value to write at a path of a text, and how. */
interface Asked {
    readonly chars: readonly string[];
    readonly old: readonly Read[];
    readonly path: readonly string[];
    readonly value: Tree;
    readonly options: Options;
    readonly adds: Adds;
    readonly layout: Layout;
}

/** The value written at the path of a text that holds a document. */
function placed(asked: Asked): Made {
    const { chars, path, adds } = asked;
    const found = new Walker(chars, path, adds !== 'nothing').walk();
    if (found.scalar) {
        return over(asked, found);
    }
    if (adds === 'nothing' || !(found.place || found.mapping)) {
        throw refusal('no_path', chars, found.start);
    }
    if (!found.place) {
        throw refusal('flow', chars, found.start);
    }
    return beside(asked, found);
}

/** The value written over the scalar `target`, or as the keys on from it where it says nothing. */
function over({ chars, path, value, options, adds, layout }: Asked, target: Target): Made {
    const at = target.start;
    const rest = path.slice(target.depth);
    if (rest.length > 0) {
        beforeOf(adds, 0, chars, at);
        within(chars, path, at, options);
    }
    const written = soundPieces(chars, rest, value, target.flow, at, options);
    const text = replaced(chars, target, written, layout, options);
    return { written: text, pieces: written, from: target.event, to: target.event + 1, at };
}

/** The value written under the keys that the block mapping `missing` does not have. */
function beside(asked: Asked, missing: Missing): Made {
    const { chars, path, value, options, adds, layout } = asked;
    const members = membersOf(chars, missing.event);
    const before = beforeOf(adds, members.length / 2, chars, missing.start);
    const at = missing.end;
    within(chars, path, at, options);
    const whole = soundPieces(chars, path.slice(missing.depth), value, false, at, options);
    const written =
        before === undefined
            ? added(chars, missing, whole, layout, options)
            : withKeys(chars, missing.first, members, before, whole, layout, options);
    // The event the keys go before: a member's own, or the mapping's end.
    const from = members[(before ?? members.length) * 2]?.first ?? missing.close;
    // The mapping the keys go in is there already.
    return { written, pieces: whole.slice(1, -1), from, to: from, at };
}

/** The value written under the keys of the path, as the document of a text that holds none. */
function whole({ chars, old, path, value, options, adds, layout }: Asked): Made {
    const at = chars.length;
    beforeOf(adds, 0, chars, at);
    within(chars, path, at, options);
    const written = soundPieces(chars, path, value, false, at, options);
    const text = added(chars, { column: 0, end: at }, written, layout, options);
    // The document goes before the end of the stream.
    return { written: text, pieces: written, from: old.length - 1, to: old.length - 1, at };
}

/**
 * The pieces of `value` under the keys of `path`, written in a collection in brackets where `flow`
 * says so. @throws {YamlError} at `at`, where one of them cannot be written
 */
function soundPieces(
    chars: readonly string[],
    path: readonly string[],
    value: Tree,
    flow: boolean,
    at: number,
    options: Options,
): Piece[] {
    const written = pieces(path, value);
    const reason = unsound(written, flow, options);
    if (reason !== undefined) {
        throw refusal(reason, chars, at);
    }
    return written;
}

/** An event of the parser, and where it starts and ends. @internal */
export interface Read {
    readonly event: Event;
    readonly start: number;
    readonly end: number;
}

/**
 * @internal What an edit writes in place of the events of a text: those from `from` up to `to`, as
 * `fresh` takes them, each of the characters of the text written, and refused at `at` where the text
 * it writes says anything else.
 */
export interface Change {
    readonly from: number;
    readonly to: number;
    readonly at: number;
    readonly fresh: (events: readonly Read[], chars: readonly string[]) => boolean;
}

/**
 * @internal `written`, where its events say what `old`, those of `chars`, did but for what `change`
 * writes.
 *
 * @throws {YamlError} `layout` at the place `change` names where they say anything else
 */
export function checked(
    chars: readonly string[],
    old: readonly Read[],
    written: string,
    change: Change,
): string {
    const now = Array.from(written);
    const fresh = (events: readonly Read[]) => change.fresh(events, now);
    if (!but(old, readsOf(now), change.from, change.to, fresh)) {
        throw refusal('layout', chars, change.at);
    }
    return written;
}

/** @internal The events `chars` reads as, up to the first the parser refuses, each where it is. */
export function readsOf(chars: readonly string[]): Read[] {
    return Array.from(parsed(chars), ([event, span]) => ({
        event,
        start: span.start.index,
        end: span.end.index,
    }));
}

/** What `events` say, wherever they are: every event of a kind is made with its fields in one order. */
function said(events: readonly Read[]): string {
    return JSON.stringify(events.map(({ event }) => event));
}

/**
 * @internal Whether `fresh` says what `old` does but for the events of `old` from `from` up to `to`,
 * which an edit writes as the events `written` takes: those of `fresh` from `from` on, up to the
 * ones that say what the rest of `old` does.
 */
export function but(
    old: readonly Read[],
    fresh: readonly Read[],
    from: number,
    to: number,
    written: (events: readonly Read[]) => boolean,
): boolean {
    const end = fresh.length - (old.length - to);
    return (
        end >= from &&
        said(fresh.slice(0, from)) === said(old.slice(0, from)) &&
        said(fresh.slice(end)) === said(old.slice(to)) &&
        written(fresh.slice(from, end))
    );
}

/** The events of the document that `events` are, without where it starts and ends; none of anything else. */
function inDocument(events: readonly Read[]): readonly Read[] {
    const framed =
        events[0]?.event.kind === 'DocumentStart' && events.at(-1)?.event.kind === 'DocumentEnd';
    return framed ? events.slice(1, -1) : [];
}

/**
 * @internal Whether `events`, each where it is in `chars`, are one for one what `written` is written
 * as, each text what it is to the readers `quoting` names. None has an anchor, and none a tag but a
 * scalar written with that one.
 */
export function writes(
    events: readonly Read[],
    chars: readonly string[],
    written: readonly Piece[],
    quoting: Quoting,
): boolean {
    return (
        events.length === written.length &&
        events.every((one, at) =>
            written.slice(at, at + 1).every((piece) => saysPiece(one, chars, piece, quoting)),
        )
    );
}

/** Whether `event`, which starts at `start` of `chars`, is what `piece` is written as. */
function saysPiece(
    { event, start }: Read,
    chars: readonly string[],
    piece: Piece,
    quoting: Quoting,
): boolean {
    if (piece.kind === 'close') {
        return event.kind === (piece.mapping ? 'MappingEnd' : 'SequenceEnd');
    }
    if (!('anchor' in event) || event.kind === 'Alias' || event.anchor !== 0) {
        return false;
    }
    if (piece.kind === 'open') {
        return event.kind === (piece.mapping ? 'MappingStart' : 'SequenceStart') && !event.tagged;
    }
    if (event.kind !== 'Scalar') {
        return false;
    }
    if (piece.kind === 'key') {
        return !event.tagged && event.text === piece.name;
    }
    const { value } = piece;
    if (value instanceof Tagged) {
        return properties(chars, start).tag === value.tag && event.text === value.text;
    }
    return !event.tagged && same(event.text, event.style, value, quoting);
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
 * Refuses the keys of `path` added at `at` where the text would then nest deeper than `options`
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
    at: number,
    options: Options,
): void {
    const limit = options.limits().mostDepth();
    if (path.length > limit) {
        throw refusal('too_deep', chars, at, limit);
    }
}

/** What a path names in a text that was read, its places counted in characters. */
type Found = Target | Missing;

/** The scalar a path names. @internal */
export interface Target {
    readonly scalar: true;
    /**
     * How many steps of the path name it: all, but where it is written as nothing and the steps after
     * it are keys to add under it.
     */
    readonly depth: number;
    /** Its event. */
    readonly event: number;
    /** Where its characters start and end, a block scalar's at its last line of text. */
    readonly start: number;
    readonly end: number;
    readonly style: ScalarStyle;
    readonly text: string;
    /** Whether it stands inside a flow collection. */
    readonly flow: boolean;
    /** What holds it: a mapping, a sequence, or the document, whose own value it is. */
    readonly around: 'mapping' | 'sequence' | 'document';
    /** Whether it is written with a tag, which a new value takes the place of. */
    readonly tagged: boolean;
    /**
     * The column of what holds it, which a block's indentation indicator counts from: a block
     * mapping's keys, or the `-` of a block sequence's item where the `-` is on its line. A
     * mapping's value written as nothing is told by it from what follows the mapping.
     */
    readonly holder: number | undefined;
}

/** A collection on a path that does not have the next step. */
interface Missing extends Place {
    readonly scalar: false;
    /** Where it starts, and the event it starts with. */
    readonly start: number;
    readonly event: number;
    /** The event of its end. */
    readonly close: number;
    /** How many steps of the path name values that are there. */
    readonly depth: number;
    readonly mapping: boolean;
    /** Whether a key can be added to it: a block mapping. */
    readonly place: boolean;
    /** Where the first key of a block mapping is marked. */
    readonly first: number;
}

/** @internal Where a block mapping is added a key: its keys' column, and where its last member ends. */
export interface Place {
    readonly column: number;
    readonly end: number;
}

/** A sequence or a mapping that is open while the path is looked for. */
interface Frame {
    readonly mapping: boolean;
    readonly flow: boolean;
    /** Where it starts, and the event it starts with. */
    readonly at: number;
    readonly event: number;
    /** How many steps of the path name it, where it is on the path. */
    readonly depth: number | undefined;
    key: string | undefined;
    index: number;
    /** The column its keys start at, for a block mapping. */
    readonly column: number | undefined;
    /** Where its first key is marked, for a block mapping. */
    readonly first: number;
    end: number;
}

/** The walk of a text's events, looking for what a path names, in characters. */
class Walker {
    readonly #chars: readonly string[];
    readonly #path: readonly string[];
    readonly #open: Frame[] = [];
    /** Whether keys are added, which a null the path steps into takes as a mapping does. */
    readonly #adds: boolean;

    constructor(chars: readonly string[], path: readonly string[], adds: boolean) {
        this.#chars = chars;
        this.#path = path;
        this.#adds = adds;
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
                this.#opened(event, number, start, end);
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
        // A value written as nothing holds no key, so one that is added under it makes it a mapping.
        const holds = this.#adds && anchor === 0 && isNull(event);
        if (depth < this.#path.length && !holds) {
            throw refusal('mismatch', this.#chars, start);
        }
        if (anchor !== 0) {
            throw refusal('shared', this.#chars, start);
        }
        const frame = this.#open.at(-1);
        return {
            scalar: true,
            depth,
            event: number,
            start,
            end: scalarEnd(this.#chars, start, end, style),
            style,
            text,
            flow,
            around: aroundOf(frame),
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
     * column of the mapping's keys or deeper is the mapping's own, so the value ends there, past a
     * `:`, on a line of the mapping: the `:` of an empty key, and that of a key after `?` on a line
     * before it, has indentation alone before it, or nothing. What stands less deep is the line
     * after the mapping.
     */
    #last(start: number, end: number): number {
        const keys = this.#open.at(-1)?.column;
        const own = start === end && keys !== undefined && column(this.#chars, end) >= keys;
        if (!own) {
            return unindented(this.#chars, end);
        }
        return this.#chars[end] === ':' ? end + 1 : end;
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

    /** The collection whose event `event`, the `number`th, is from `start` to `end`, opens. */
    #opened(
        { kind, anchor }: Event & { kind: 'SequenceStart' | 'MappingStart' },
        number: number,
        start: number,
        end: number,
    ): void {
        const mapping = kind === 'MappingStart';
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
        this.#open.push({
            mapping,
            flow,
            at: start,
            event: number,
            depth,
            key: undefined,
            index: 0,
            column: at,
            first: end,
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
                event: closed.event,
                close: number,
                depth: closed.depth,
                mapping: closed.mapping,
                place: closed.mapping && !closed.flow,
                first: closed.first,
                column: closed.column ?? 0,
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

/** What `frame`, the innermost collection that is open, is to a scalar in it. */
function aroundOf(frame: Frame | undefined): Target['around'] {
    if (frame === undefined) {
        return 'document';
    }
    return frame.mapping ? 'mapping' : 'sequence';
}

/**
 * Whether `event` is a null that says nothing of itself, by a tag: a value written as nothing, or as
 * one of the words for it. @internal
 */
export function isNull(event: Event): boolean {
    return event.kind === 'Scalar' && !event.tagged && same(event.text, event.style, null, 'core');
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
 * alone: that of the item a scalar at `start` is. @internal
 */
export function dash(chars: readonly string[], start: number): number | undefined {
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
    const at = lineStop(chars, end);
    const pair = chars[at] === '\r' && chars[at + 1] === '\n';
    return Math.min(at + (pair ? 2 : 1), chars.length);
}

/**
 * The text with the target written as `written`, or as it is where it says the same already.
 *
 * @throws {YamlError} `no_path` for a value written as nothing that no new value has a place after,
 * as {@link afterNothing} says
 */
function replaced(
    chars: readonly string[],
    target: Target,
    written: readonly Piece[],
    layout: Layout,
    options: Options,
): string {
    const quoting = options.quoting();
    const [first] = written;
    // `written` is one whole value, so a scalar first is all of it.
    const value = first?.kind === 'scalar' ? first.value : undefined;
    if (value !== undefined && says(chars, target, value, quoting)) {
        return chars.join('');
    }
    const [tag, text] = value instanceof Tagged ? [`${value.tag} `, value.text] : ['', value];
    // A block takes a text as a block where one can hold it.
    const marked = target.style === 'literal' || target.style === 'folded';
    const held =
        marked && typeof text === 'string'
            ? block(chars, own(chars, target.start), target.holder, text, lineEnd(chars))
            : undefined;
    if (held !== undefined) {
        const before = chars.slice(0, target.start).join('');
        return `${before}${tag}${held[1]}${chars.slice(held[0]).join('')}`;
    }
    const nothing = target.text === '' && target.style === 'plain' && !target.tagged;
    const from = nothing ? afterNothing(chars, target) : target.start;
    const to = nothing ? from : target.end;
    if (holdsSome(written) && !target.flow) {
        return planted(chars, target, [from, to], written, layout, options);
    }
    const spelled =
        value === undefined
            ? flowOf(written, quoting)
            : scalar(value, target.style, target.flow, quoting);
    const before = chars[from - 1];
    // What is written where nothing was is parted from its `:` or its `-`. What follows it is white
    // space, a line end, `,`, `]` or `}`, or the end of the text, as a value written as nothing ends
    // there.
    const gap = nothing && before !== ' ' && before !== '\t' ? ' ' : '';
    return [...chars.slice(0, from), gap, spelled, ...chars.slice(to)].join('');
}

/**
 * Where a new value goes in the place of the target, which is written as nothing: after its key's
 * `:`, or its item's `-`.
 *
 * The parser places a value of a mapping written as nothing at its key's `:`, white space before the
 * `:` or not. A value whose key has no `:` is placed at whatever comes next, which can be a `:` that
 * begins a plain scalar, as `:a` does after `?` alone on its line: that `:` is no key's, and writing
 * after it would change the scalar. So can a `:` less deep than the keys of the value's block
 * mapping, as the one after `a:`, `  ? k` is at the start of its line: it is the `:` of a key written
 * as nothing in the mapping around, and what is written after it is that key's value. A flow mapping
 * has no such column, and nothing is less deep than none.
 *
 * @throws {YamlError} `no_path` for one that has no place: one whose key has no `:` after it, as
 * `? a` and `{a}` are written, whatever `:` of another mapping follows it, or one that stands at the
 * start of a line, as the value of a document that says nothing
 */
function afterNothing(chars: readonly string[], target: Target): number {
    const { start } = target;
    const member = target.around === 'mapping';
    if (
        member &&
        (chars[start] !== ':' ||
            !endsNothing(chars[start + 1], target.flow) ||
            column(chars, start) < (target.holder ?? 0))
    ) {
        throw refusal('no_path', chars, start);
    }
    const place = member ? start + 1 : afterDash(chars, start);
    const before = chars[place - 1];
    if (before === '\n' || before === '\r') {
        throw refusal('no_path', chars, start);
    }
    return place;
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
function says(chars: readonly string[], target: Target, value: Scalar, quoting: Quoting): boolean {
    if (value instanceof Tagged) {
        const { tag } = properties(chars, target.start);
        return target.tagged && tag === value.tag && target.text === value.text;
    }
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
 * @internal The text with the members of the mapping `written` is added after the line the place's
 * `end` is on, at its column.
 */
export function added(
    chars: readonly string[],
    place: Place,
    written: readonly Piece[],
    layout: Layout,
    options: Options,
): string {
    const end = lineEnd(chars);
    const [from, to, lead] = opening(chars, place.end);
    const before = chars.slice(0, from).join('');
    const room = options.limits().mostBytes() - utf8(before).length;
    const lines = blockOf(written, layout, place.column, room, end, options.quoting());
    const margin = ' '.repeat(place.column);
    return [before, lead, margin, lines, end, ...chars.slice(to)].join('');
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
