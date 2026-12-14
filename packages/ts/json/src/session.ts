// Several edits made on one text, each seeing the ones before it, as the Rust crate's `Session`
// makes them.
//
// An edit planned on a `Document` is planned on the text it was read from, so a second edit planned
// on the same document knows nothing of the first: a key added and then set, or an object made and
// then filled, has to be read again between the two. A session does that reading: each edit is
// planned on the text as the edits before it left it, and made at once, so every one is planned,
// styled and bounded as it would be on its own.
//
// What the session has done is kept as pieces of the text it was given and of the text the edits
// added, so that `edits` answers the changes as byte ranges of that first text: a caller that keeps
// its own positions, as an editor's buffer does, replays them there. Every byte no edit touched is
// kept as it was, and an edit that undoes one before it leaves no change behind.

import { joined, lossy, same, utf8 } from '@nightworksio/lunarlight-bytes';
import { inspectedAs } from '@nightworksio/lunarlight-secret';

import type { Document } from './document.ts';
import type { Step } from './edit.ts';
import { Edits } from './edits.ts';
import type { NewValue } from './new.ts';
import { Limits, parse } from './parse.ts';
import type { Layout } from './style.ts';

/** A run of an edited text: bytes of the text as it was given, kept as they were, or added ones. */
type Piece = readonly [number, number] | Uint8Array;

/**
 * A text edited one edit after another, each planned on the text as the ones before it left it.
 *
 * Each method plans its edit as {@link Document}'s method of the same name does, on the text as it
 * is now, and makes it. A refused edit leaves the text as it was, and the session may go on: the
 * byte and the line a refusal names are in the text as the edits before it left it. What Node's
 * inspector and its JSON show is how long the text is and whether it changed, never the text: it
 * may hold a value a caller would not see in a log.
 */
export class Session {
    readonly #given: string;
    readonly #original: Uint8Array;
    #bytes: Uint8Array;
    #text: string;
    readonly #limits: Limits;
    readonly #layout: Layout;
    /** The text as the edits have left it, as runs of the text as it was given and of added text. */
    #pieces: Piece[];

    /**
     * A session on `text`, read and edited within `limits`, what is added laid out as `layout`
     * says where the text shows no layout of its own.
     *
     * @throws {JsonError} as {@link parse} where `text` is not JSON within the limits
     */
    constructor(text: string, limits: Limits = new Limits(), layout: Layout = {}) {
        const read = parse(text, limits, layout);
        this.#given = text;
        this.#original = read.source.bytes;
        this.#bytes = this.#original;
        this.#text = text;
        this.#limits = limits;
        this.#layout = layout;
        this.#pieces = [[0, this.#original.length]];
    }

    /** The text as the edits have left it. */
    text(): string {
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
        for (const piece of this.#pieces) {
            if (piece instanceof Uint8Array) {
                added.push(piece);
            } else {
                change(piece[0]);
                added = [];
                from = piece[1];
            }
        }
        change(this.#original.length);
        return edits;
    }

    /** Replaces the value `path` names, as {@link Document.set} does. */
    set(path: readonly Step[], value: NewValue): void {
        this.#edit((document) => document.set(path, value));
    }

    /** Sets the value `path` names, adding the keys on the way, as {@link Document.put} does. */
    put(path: readonly Step[], value: NewValue): void {
        this.#edit((document) => document.put(path, value));
    }

    /** Adds a member to the object `path` names, as {@link Document.insert} does. */
    insert(path: readonly Step[], key: string, value: NewValue): void {
        this.#edit((document) => document.insert(path, key, value));
    }

    /** Adds a member at `index` among those of the object `path` names, as {@link Document.insertAt} does. */
    insertAt(path: readonly Step[], index: number, key: string, value: NewValue): void {
        this.#edit((document) => document.insertAt(path, index, key, value));
    }

    /** Takes out the member or element `path` names, as {@link Document.remove} does. */
    remove(path: readonly Step[]): void {
        this.#edit((document) => document.remove(path));
    }

    /** Gives the member `path` names the key `key`, as {@link Document.rename} does. */
    rename(path: readonly Step[], key: string): void {
        this.#edit((document) => document.rename(path, key));
    }

    /** How long the text is, and whether it changed, and not the text. */
    toJSON(): { readonly bytes: number; readonly changed: boolean } {
        return { bytes: this.#bytes.length, changed: !same(this.#bytes, this.#original) };
    }

    /** Reads the text as it is now, plans an edit on it with `plan`, and makes it. */
    #edit(plan: (document: Document) => Edits): void {
        const edits = plan(parse(this.#text, this.#limits, this.#layout));
        const bytes = edits.applied(this.#bytes);
        this.#pieces = spliced(this.#pieces, edits);
        this.#bytes = bytes;
        this.#text = lossy(bytes);
    }
}

inspectedAs(Session, 'Session', (session) => session.toJSON());

/** `pieces` with the changes of `edits`, which are planned on the text they make, made. */
function spliced(pieces: readonly Piece[], edits: Edits): Piece[] {
    const out: Piece[] = [];
    let from = 0;
    for (const { range, text } of edits.replacements()) {
        within(pieces, [from, range[0]], out);
        // Nothing added is a piece of no bytes, which every change reads as nothing.
        push(out, utf8(text));
        from = range[1];
    }
    within(pieces, [from, pieces.reduce((sum, piece) => sum + length(piece), 0)], out);
    return out;
}

/** The bytes `range` of the text `pieces` make, as pieces, onto `out`. */
function within(
    pieces: readonly Piece[],
    [start, end]: readonly [number, number],
    out: Piece[],
): void {
    let at = 0;
    for (const piece of pieces) {
        const next = at + length(piece);
        const [from, to] = [Math.max(start, at) - at, Math.min(end, next) - at];
        if (from < to) {
            push(
                out,
                piece instanceof Uint8Array
                    ? piece.subarray(from, to)
                    : [piece[0] + from, piece[0] + to],
            );
        }
        at = next;
    }
}

/** Puts `piece` after `pieces`, joined to the last where both are kept and meet, or both added. */
function push(pieces: Piece[], piece: Piece): void {
    const last = pieces.at(-1);
    if (last instanceof Uint8Array && piece instanceof Uint8Array) {
        pieces[pieces.length - 1] = joined([last, piece]);
    } else if (
        last !== undefined &&
        !(last instanceof Uint8Array) &&
        !(piece instanceof Uint8Array) &&
        last[1] === piece[0]
    ) {
        pieces[pieces.length - 1] = [last[0], piece[1]];
    } else {
        pieces.push(piece);
    }
}

/** How many bytes `piece` is. */
function length(piece: Piece): number {
    return piece instanceof Uint8Array ? piece.length : piece[1] - piece[0];
}
