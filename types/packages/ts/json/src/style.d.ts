import type { Source } from './document.ts';
import { type Indent, type LineEnd, NewValue } from './new.ts';
/**
 * How what an edit adds is laid out where the document shows nothing of its own, as the Rust
 * crate's `Options` say: each level indented by `indent`, two spaces where it is left out, and
 * each line ended by `lineEnd`, `lf` where it is left out.
 */
export interface Layout {
    readonly indent?: Indent;
    readonly lineEnd?: LineEnd;
}
/**
 * The last line's end in `space` and what follows it, or all of `space` where it has none, so that
 * an empty line above a member is not repeated above one that is added.
 */
export declare function line(space: string): string;
/** How a document writes what is between its values, and its strings. */
export declare class Style {
    #private;
    /**
     * What is before the members of the document's own value: a line's end where they are on lines
     * of their own, and nothing where the document is one line.
     */
    readonly lead: string;
    /** What one object within another adds to that. */
    readonly indent: string;
    /** What is between a key and its value, the colon included. */
    readonly colon: string;
    /**
     * What follows the first comma between members or elements on one line, for an object or
     * array on one line that has no comma of its own to follow.
     */
    readonly comma: string | undefined;
    private constructor();
    /**
     * The style of the document `source` holds, where `layout` says what it does not show.
     *
     * The layout is that of the first member or element of the document's own value, and the
     * colon that of the first key in the document. A character is escaped where the document
     * escapes it and never writes it as it is.
     */
    static of(source: Source, layout: Layout): Style;
    /** Compact JSON, as `JSON.stringify` writes it: on one line, with no space. */
    static compact(): Style;
    /** JSON over lines, each ended by `lineEnd` and indented by `indent` for each level. */
    static indented(indent: Indent, lineEnd: LineEnd): Style;
    /** What is before the members of an object or array added where `lead` is before its own. */
    inside(lead: string): string;
    /** What is before the `}` or `]` of such an object or array. */
    end(lead: string): string;
    /** `text` as this document writes a string, with the quotes. */
    quote(text: string): string;
    /**
     * `text` as this document writes the inside of a string. Half of a pair of surrogates, which
     * Rust's text cannot hold, is written in a document as U+FFFD, as its UTF-8 holds it, so that
     * every edit gives a text that reads again; written on its own, compact or over lines, it is
     * its `\u` escape, as `JSON.stringify` writes it.
     */
    escape(text: string): string;
    /**
     * `value` as this document writes it, where `lead` is before it: by default its own, which is
     * before the members of a value written on its own.
     *
     * The value is the caller's and may nest as deep as it likes, so it is written with a list of
     * what is open rather than a call for each level.
     */
    spell(value: NewValue, lead?: string): string;
    /** `value` within an object for each of `keys`, one within the other, where `lead` is before the outermost. */
    chain(keys: readonly string[], value: NewValue, lead: string): string;
}
