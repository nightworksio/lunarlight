// How a document is written, for what an edit adds to it, and how a value of its own is written,
// compact or over lines, as the Rust crate's `Style` is.
//
// A value added to a file kept by hand should look as if its author had written it: on its own
// line where the members are, indented as theirs are, with the colon spaced as theirs is, and with
// the characters its strings escape escaped. Each of these is read from the file, and the caller's
// layout is used only where the file shows nothing. A value written on its own is written in one of
// two styles: compact, or indented over lines.

import { upper } from '@nightworksio/lunarlight-bytes';

import type { Marks } from './marks.ts';
import { type Indent, type LineEnd, NewValue } from './new.ts';

/** The bytes a value written for no file may take: as many as it needs. */
const UNBOUNDED = Number.POSITIVE_INFINITY;

/**
 * How what an edit adds is laid out where the document shows nothing of its own, as the Rust
 * crate's `Options` say: each level indented by `indent`, two spaces where it is left out, and
 * each line ended by `lineEnd`, `lf` where it is left out.
 */
export interface Layout {
    readonly indent?: Indent;
    readonly lineEnd?: LineEnd;
}

/** An array or object {@link Style.spell} has opened. */
interface Frame {
    /** Its members or elements still to be written, each with its key where it has one. */
    readonly rest: Iterator<readonly [string | undefined, NewValue]>;
    /** What is before it. */
    readonly lead: string;
    /** What is before each of its members or elements. */
    readonly inside: string;
    /** Whether none of them is written yet. */
    first: boolean;
    readonly close: string;
}

/**
 * The last line's end in `space` and what follows it, or all of `space` where it has none, so that
 * an empty line above a member is not repeated above one that is added.
 */
export function line(space: string): string {
    const at = space.lastIndexOf('\n');
    if (at === -1) {
        return space;
    }
    // Before the first character there is none, and so no `\r`.
    return space.slice(space[at - 1] === '\r' ? at - 1 : at);
}

/** What a text shows of what is between its values. */
export interface Shown {
    /** Whether a line in it ends with `\n`, `\r\n` among them, and whether the first does with `\r\n`. */
    readonly newline: boolean;
    readonly crlf: boolean;
    /** The space before the first member or element of its own value. */
    readonly space: string | undefined;
    /** What is between its first key and the value of that, the colon included. */
    readonly colon: string | undefined;
    /** What follows its first comma between members or elements on one line. */
    readonly comma: string | undefined;
}

/** What a {@link Style} is made of. */
interface Parts {
    readonly lead: string;
    readonly indent: string;
    readonly colon: string;
    readonly comma?: string;
    readonly wide?: boolean;
    readonly escape?: ReadonlySet<number>;
    readonly shortSlash?: boolean;
    readonly upper?: boolean;
    readonly whole?: boolean;
}

/** How a document writes what is between its values, and its strings. */
export class Style {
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
    /** Whether a character beyond ASCII is escaped as `\u`, as some encoders do by default. */
    readonly #wide: boolean;
    /** The ASCII punctuation that is escaped, such as `/`, or `<` and `>` in a file meant for HTML. */
    readonly #escape: ReadonlySet<number>;
    /** Whether `/` is escaped, and as `\/` rather than as its `\u` escape. */
    readonly #shortSlash: boolean;
    /** Whether the digits of a `\u` escape are in upper case. */
    readonly #upper: boolean;
    /**
     * Whether half of a pair of surrogates is written as U+FFFD, as the text's UTF-8 holds it,
     * rather than as its `\u` escape, which JSON allows and the reader refuses.
     */
    readonly #whole: boolean;

    private constructor(parts: Parts) {
        this.lead = parts.lead;
        this.indent = parts.indent;
        this.colon = parts.colon;
        this.comma = parts.comma;
        this.#wide = parts.wide ?? false;
        this.#escape = parts.escape ?? new Set();
        this.#shortSlash = parts.shortSlash ?? false;
        this.#upper = parts.upper ?? false;
        this.#whole = parts.whole ?? false;
    }

    /**
     * The style of a text that shows `shown`, and `marks` of how it writes its strings, where
     * `layout` says what it does not show. A character is escaped where the text escapes it and
     * never writes it as it is.
     */
    static of(shown: Shown, marks: Marks, layout: Layout): Style {
        const crlf = shown.crlf || (!shown.newline && layout.lineEnd === 'crlf');
        let lead = crlf ? '\r\n' : '\n';
        let indent = step(layout.indent ?? 2);
        if (shown.space !== undefined) {
            const space = line(shown.space);
            const at = space.lastIndexOf('\n') + 1;
            lead = space.slice(0, at);
            indent = space.slice(at);
        }
        const escape = marks.escapedOnly();
        return new Style({
            lead,
            indent,
            colon: shown.colon ?? ': ',
            ...(shown.comma === undefined ? {} : { comma: shown.comma }),
            wide: marks.wide(),
            escape,
            shortSlash: marks.shortSlash() && escape.has(0x2f),
            upper: marks.upper(),
            whole: true,
        });
    }

    /** Compact JSON, as `JSON.stringify` writes it: on one line, with no space. */
    static compact(): Style {
        return new Style({ lead: '', indent: '', colon: ':' });
    }

    /** JSON over lines, each ended by `lineEnd` and indented by `indent` for each level. */
    static indented(indent: Indent, lineEnd: LineEnd): Style {
        return new Style({
            lead: lineEnd === 'crlf' ? '\r\n' : '\n',
            indent: step(indent),
            colon: ': ',
        });
    }

    /** What is before the members of an object or array added where `lead` is before its own. */
    inside(lead: string): string {
        return lead.includes('\n') ? lead + this.indent : this.indent;
    }

    /** What is before the `}` or `]` of such an object or array. */
    end(lead: string): string {
        return lead.includes('\n') ? lead : this.indent;
    }

    /** `text` as this document writes a string, with the quotes. */
    quote(text: string): string {
        return `"${this.escape(text)}"`;
    }

    /**
     * `text` as this document writes the inside of a string. Half of a pair of surrogates, which
     * Rust's text cannot hold, is written in a document as U+FFFD, as its UTF-8 holds it, so that
     * every edit gives a text that reads again; written on its own, compact or over lines, it is
     * its `\u` escape, as `JSON.stringify` writes it.
     */
    escape(text: string): string {
        let out = '';
        for (const written of text) {
            const half = written.length === 1 && written >= '\ud800' && written < '\ue000';
            const character = half && this.#whole ? '\ufffd' : written;
            // A character of a text is never empty, so it has a code point.
            const code = Number(character.codePointAt(0));
            const short = SHORT[character];
            if (short !== undefined) {
                out += short;
            } else if (code === 0x2f && this.#shortSlash) {
                out += String.raw`\/`;
            } else if (code < 0x20 || this.#escapes(code)) {
                out += this.#unicode(character);
            } else {
                out += character;
            }
        }
        return out;
    }

    /** Whether `code`, which JSON lets a string hold as it is, is escaped in this document. */
    #escapes(code: number): boolean {
        if (code < 0x80) {
            return this.#escape.has(code);
        }
        return this.#wide || (code >= 0xd800 && code < 0xe000);
    }

    /** `character` as `\u` escapes, two for one beyond the first plane. */
    #unicode(character: string): string {
        let out = '';
        for (let at = 0; at < character.length; at += 1) {
            const hex = character.charCodeAt(at).toString(16).padStart(4, '0');
            out += String.raw`\u${this.#upper ? upper(hex) : hex}`;
        }
        return out;
    }

    /**
     * `value` as this document writes it, where `lead` is before it: by default its own, which is
     * before the members of a value written on its own.
     *
     * The value is the caller's and may nest as deep as it likes, so it is written with a list of
     * what is open rather than a call for each level.
     *
     * It is written only until it is longer than `most`: each level is indented a step deeper than
     * the one it is in, by as much as the document indents, so what a document of wide indentation
     * is given grows with the square of how deep it nests, and what passes the bytes a document may
     * have is refused for them. A string is no longer than its UTF-8, so one past `most` is past
     * as many bytes.
     */
    spell(value: NewValue, lead: string = this.lead, most: number = UNBOUNDED): string {
        const open: Frame[] = [];
        let out = this.#start(value, lead, open);
        for (let frame = open.at(-1); frame !== undefined; frame = open.at(-1)) {
            if (out.length > most) {
                return out;
            }
            const next = frame.rest.next();
            if (next.done === true) {
                out += this.end(frame.lead) + frame.close;
                open.pop();
                continue;
            }
            const [key, item] = next.value;
            out += (frame.first ? '' : ',') + frame.inside;
            frame.first = false;
            if (key !== undefined) {
                out += this.quote(key) + this.colon;
            }
            out += this.#start(item, frame.inside, open);
        }
        return out;
    }

    /** A scalar written whole, or the bracket that opens an array or object, which it opens. */
    #start(value: NewValue, lead: string, open: Frame[]): string {
        const held = NewValue.held(value);
        switch (held.kind) {
            case 'null':
                return 'null';
            case 'bool':
                return String(held.value);
            case 'number':
            case 'raw':
                return held.text;
            case 'string':
                return this.quote(held.text);
            case 'array':
                return this.#open(
                    held.items.map((item) => [undefined, item] as const),
                    ['[', ']'],
                    [lead, open],
                );
            case 'object':
                return this.#open(held.members, ['{', '}'], [lead, open]);
        }
    }

    /** `[]` or `{}` where there is nothing in it, or else its opening bracket, with it opened. */
    #open(
        rest: readonly (readonly [string | undefined, NewValue])[],
        [opening, close]: readonly [string, string],
        [lead, open]: readonly [string, Frame[]],
    ): string {
        if (rest.length === 0) {
            return opening + close;
        }
        open.push({ rest: rest.values(), lead, inside: this.inside(lead), first: true, close });
        return opening;
    }

    /**
     * `value` within an object for each of `keys`, one within the other, where `lead` is before the
     * outermost, written only until it is longer than `most`, as {@link Style.spell} writes it.
     */
    chain(
        keys: readonly string[],
        value: NewValue,
        lead: string,
        most: number = UNBOUNDED,
    ): string {
        const leads: string[] = [];
        let out = '';
        let current = lead;
        for (const key of keys) {
            if (out.length > most) {
                return out;
            }
            const inside = this.inside(current);
            out += `{${inside}${this.quote(key)}${this.colon}`;
            leads.push(current);
            current = inside;
        }
        out += this.spell(value, current, most - out.length);
        for (const outer of leads.reverse()) {
            out += `${this.end(outer)}}`;
        }
        return out;
    }
}

/** What one level of `indent` is. */
function step(indent: Indent): string {
    return indent === 'tab' ? '\t' : ' '.repeat(indent);
}

/** The escapes a string always writes short. */
const SHORT: Readonly<Record<string, string>> = {
    '"': String.raw`\"`,
    '\\': String.raw`\\`,
    '\n': String.raw`\n`,
    '\r': String.raw`\r`,
    '\t': String.raw`\t`,
    '\b': String.raw`\b`,
    '\f': String.raw`\f`,
};
