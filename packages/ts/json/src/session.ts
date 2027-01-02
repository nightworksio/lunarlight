// Several edits made on one text, each seeing the ones before it, as the Rust crate's `Session`
// makes them.
//
// An edit planned on a `Document` is planned on the text it was read from, so a second edit planned
// on the same document knows nothing of the first: a key added and then set, or an object made and
// then filled, is not in it. A session plans each edit on the text as the edits before it left it,
// and makes it at once, so every one is planned, styled and bounded as it would be on its own.
//
// The text is read once, into a tree each edit changes in place, so a run of edits takes time
// about in proportion to the text and the edits together. Each part of the tree is a run of the
// text as it was given or of the text the edits added, so that `edits` answers the changes as byte
// ranges of that first text: a caller that keeps its own positions, as an editor's buffer does,
// replays them there. Every byte no edit touched is kept as it was, and an edit that undoes one
// before it leaves no change behind.
//
// Each run the tree holds keeps the whole text it was cut from. Once the text it was read from and
// what the edits wrote since are more than `COMPACTS_PAST` times as many bytes as the text is, the
// session compacts, as the Rust crate's does: it writes the text out, reads it again with where
// each byte of it was in the text as it was given, and lets go of the rest. A caller turns that off
// with `compaction` false.

import { itemAt, joined, lossy, same, utf8 } from '@nightworksio/lunarlight-shared';
import { inspectedAs } from '@nightworksio/lunarlight-secret';

import type { Document } from './document.ts';
import { type Planned, Planner, type Step } from './edit.ts';
import { Edits } from './edits.ts';
import { Live } from './live.ts';
import type { NewValue } from './new.ts';
import { Limits, parse } from './parse.ts';
import type { Layout } from './style.ts';

/**
 * How many times as many bytes as its text a session holds before it compacts, as the Rust crate's
 * `COMPACTS_PAST` is: enough that it reads its text again seldom, and few enough that what it holds
 * stays near what the text is.
 */
export const COMPACTS_PAST = 4;

/**
 * A run of the text a session's tree was read from, by where it starts there, and where it was in
 * the text as it was given, or `undefined` for one an edit wrote. Each goes on to where the next
 * starts.
 */
type Run = readonly [start: number, was: number | undefined];

/** A part of the text, and where it is in the text as it was given, where it is of that. */
interface Piece {
    readonly bytes: Uint8Array;
    readonly at: number | undefined;
}

/**
 * A text edited one edit after another, each planned on the text as the ones before it left it.
 *
 * Each method plans its edit as `Document`'s method of the same name does, on the text as it
 * is now, and makes it. A refused edit leaves the text as it was, and the session may go on: the
 * byte and the line a refusal names are in the text as the edits before it left it. What Node's
 * inspector and its JSON show is how long the text is and whether it changed, never the text: it
 * may hold a value a caller would not see in a log.
 */
export class Session {
    readonly #given: string;
    readonly #original: Uint8Array;
    readonly #layout: Layout;
    readonly #compacts: boolean;
    #live: Live;
    #planner: Planner;
    /** The bytes the tree was read from: the text as it was given, until the session compacts. */
    #base: Uint8Array;
    /** Where each byte of `#base` was in the text as it was given, once the session compacts. */
    #runs: readonly Run[] | undefined;
    /** How many bytes it holds: those it was read from, and what each edit wrote since. */
    #held: number;
    /** The text as the edits have left it, put together when it is asked for. */
    #text: string | undefined;

    /**
     * A session on `text`, read and edited within `limits`, what is added laid out as `layout`
     * says where the text shows no layout of its own, and compacting as it goes unless
     * `compaction` is false, as the Rust crate's `Options::compaction` says.
     *
     * @throws {JsonError} as {@link parse} where `text` is not JSON within the limits
     */
    constructor(
        text: string,
        limits: Limits = new Limits(),
        layout: Layout = {},
        compaction = true,
    ) {
        const { source } = parse(text, limits, layout);
        this.#given = text;
        this.#text = text;
        this.#original = source.bytes;
        this.#layout = layout;
        this.#compacts = compaction;
        this.#live = new Live(source);
        this.#planner = new Planner(this.#live);
        this.#base = source.bytes;
        this.#runs = undefined;
        this.#held = source.bytes.length;
    }

    /**
     * How many bytes it holds: those its tree was read from, and what each edit wrote since.
     *
     * @internal
     */
    get held(): number {
        return this.#held;
    }

    /**
     * How many runs of the text as it was given and of what the edits wrote its tree was read
     * from, once it has compacted: the fewest there can be.
     *
     * @internal
     */
    get runs(): number | undefined {
        return this.#runs?.length;
    }

    /** The text as the edits have left it, put together where one was made since it was last asked for. */
    text(): string {
        this.#text ??= lossy(this.#bytes());
        return this.#text;
    }

    /** The text as it was given. */
    original(): string {
        return this.#given;
    }

    /**
     * Every change the session has made, as the bytes each replaces of the text as it was given:
     * applied to it, they give {@link text}.
     *
     * Bytes no edit touched are in no change, and neither is text an edit added and a later one
     * took out again, nor bytes a later edit wrote back as they were, so the changes are as few and
     * as small as the edits leave them.
     */
    edits(): Edits {
        const edits = new Edits();
        let from = 0;
        let added: Uint8Array[] = [];
        const change = (to: number): void => {
            const text = joined(added);
            if (!same(this.#original.subarray(from, to), text)) {
                edits.replace(from, to, lossy(text));
            }
        };
        for (const { bytes, at } of this.#pieces()) {
            if (at === undefined) {
                added.push(bytes);
            } else {
                change(at);
                added = [];
                from = at + bytes.length;
            }
        }
        change(this.#original.length);
        return edits;
    }

    /** Replaces the value `path` names, as `Document.set` does. */
    set(path: readonly Step[], value: NewValue): void {
        this.#edit(this.#planner.set(path, value));
    }

    /** Sets the value `path` names, adding the keys on the way, as `Document.put` does. */
    put(path: readonly Step[], value: NewValue): void {
        this.#edit(this.#planner.put(path, value));
    }

    /** Adds a member to the object `path` names, as `Document.insert` does. */
    insert(path: readonly Step[], key: string, value: NewValue): void {
        this.#edit(this.#planner.insert(path, key, value));
    }

    /** Adds a member at `index` among those of the object `path` names, as `Document.insertAt` does. */
    insertAt(path: readonly Step[], index: number, key: string, value: NewValue): void {
        this.#edit(this.#planner.insertAt(path, index, key, value));
    }

    /** Takes out the member or element `path` names, as `Document.remove` does. */
    remove(path: readonly Step[]): void {
        this.#edit(this.#planner.remove(path));
    }

    /** Gives the member `path` names the key `key`, as `Document.rename` does. */
    rename(path: readonly Step[], key: string): void {
        this.#edit(this.#planner.rename(path, key));
    }

    /** How long the text is, and whether it changed, and not the text. */
    toJSON(): { readonly bytes: number; readonly changed: boolean } {
        // Told from its parts, so that a line of a log puts no text together.
        let bytes = 0;
        let kept = true;
        for (const span of this.#live.spans()) {
            const part = span.slice();
            const end = bytes + part.length;
            kept &&= same(part, this.#original.subarray(bytes, end));
            bytes = end;
        }
        return { bytes, changed: !kept || bytes !== this.#original.length };
    }

    #bytes(): Uint8Array {
        return joined(this.#live.spans().map((span) => span.slice()));
    }

    /** Each part of the text in order, with where it is in the text as it was given. */
    *#pieces(): Generator<Piece> {
        for (const span of this.#live.spans()) {
            if (span.source !== this.#base) {
                yield { bytes: span.slice(), at: undefined };
            } else if (this.#runs === undefined) {
                yield { bytes: span.slice(), at: span.start };
            } else {
                yield* split(this.#runs, span.slice(), span.start);
            }
        }
    }

    /** Makes the edit that is planned, and compacts where the session holds too much. */
    #edit({ edits, make }: Planned): void {
        make();
        this.#text = undefined;
        for (const { text } of edits.replacements()) {
            this.#held += utf8(text).length;
        }
        if (this.#compacts && this.#held > this.#live.size * COMPACTS_PAST) {
            this.#compact();
        }
    }

    /**
     * Reads the text as the edits have left it again, with where each of its bytes was in the text
     * as it was given, and lets go of the rest.
     */
    #compact(): void {
        const runs: [number, number | undefined][] = [];
        const parts: Uint8Array[] = [];
        let length = 0;
        // None is of no bytes, which would cut a run in two: a span of none is nowhere in a text.
        for (const { bytes, at } of this.#pieces()) {
            // A run goes on where it is the same kind, and where what was given goes on there too.
            const last = runs.at(-1);
            const goesOn =
                last !== undefined &&
                (last[1] === undefined ? at === undefined : last[1] + (length - last[0]) === at);
            if (!goesOn) {
                runs.push([length, at]);
            }
            parts.push(bytes);
            length += bytes.length;
        }
        let read: Document;
        try {
            read = parse(lossy(joined(parts)), this.#live.limits, this.#layout);
        } catch {
            // Each edit was held to the limits, so the text is within them; were it not, the
            // session goes on as it was, holding what it holds.
            return;
        }
        const { source } = read;
        this.#live = new Live(source);
        this.#planner = new Planner(this.#live);
        this.#base = source.bytes;
        this.#runs = runs;
        this.#held = source.bytes.length;
    }
}

/**
 * The bytes `part`, which are at `at` in the text a compacted session's tree was read from, as
 * pieces, each with where it was in the text as it was given, where it was in that.
 */
function* split(runs: readonly Run[], part: Uint8Array, at: number): Generator<Piece> {
    const end = at + part.length;
    // The last run that starts at or before `at`.
    let low = 0;
    let high = runs.length;
    while (low < high) {
        const middle = Math.floor((low + high) / 2);
        if (itemAt(runs, middle)[0] <= at) {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    for (let index = Math.max(low - 1, 0); index < runs.length; index += 1) {
        const [start, was] = itemAt(runs, index);
        if (start >= end) {
            break;
        }
        const from = Math.max(at, start);
        const to = Math.min(end, runs[index + 1]?.[0] ?? end);
        yield {
            bytes: part.subarray(from - at, to - at),
            at: was === undefined ? undefined : was + (from - start),
        };
    }
}

inspectedAs(Session, 'Session', (session) => session.toJSON());
