// Text and values written for HTML so that a reader reads back what was meant, as the Rust crate's
// `HtmlEscape` writes them.

import { isControl } from '@nightworksio/lunarlight-shared';

/**
 * What an {@link HtmlEscape} writes for a control character: a C0 control other than the tab, the
 * line feed, the form feed and the carriage return, or one of U+007F to U+009F.
 *
 * HTML has no spelling for one that a reader takes without complaint: written as it is, WHATWG's
 * HTML Living Standard calls it a parse error, and written as a reference it is one as well. A
 * browser reads one written as it is as itself, but for NUL, which it drops from text.
 *
 * `kept` writes it as it is, so the text written is the text given, and `dropped` leaves it out, so
 * what is written is HTML with no parse error in it.
 */
export type Controls = 'kept' | 'dropped';

/** Every way of writing a control character, in the order the Rust crate declares them. */
export const CONTROLS: readonly Controls[] = ['kept', 'dropped'];

/** The ASCII whitespace that is a C0 control and that HTML reads as itself: tab, LF, FF and CR. */
const SPACE: ReadonlySet<number> = new Set([0x09, 0x0a, 0x0c, 0x0d]);

/** Whether HTML calls the character `code` a control character it takes in no spelling. */
const control = (code: number): boolean => isControl(code) && !SPACE.has(code);

/**
 * How text and values are escaped for HTML, as WHATWG's HTML Living Standard reads them: `&` as
 * `&amp;`, `<` as `&lt;`, `>` as `&gt;`, and, unless told not to, `"` as `&quot;` and `'` as
 * `&#39;`.
 *
 * One escape serves text between tags and a value between either quote, so a template that writes
 * the same value in both, or does not know which quote it is in, writes it once; `text` writes
 * text that stays between tags with only the `&` and `<` it needs escaped. `'` is written
 * `&#39;`, which every HTML reader knows by its number. The tab, the line feed and the carriage
 * return are written as they are. The raw text of a `script` or a `style` reads no references, so
 * it is not written with this.
 *
 * `new HtmlEscape()` escapes both quotes and keeps control characters, and each method that sets
 * one answers a new escape.
 */
export class HtmlEscape {
    readonly #controls: Controls;
    readonly #quotes: boolean;

    constructor(controls: Controls = 'kept', quotes = true) {
        this.#controls = controls;
        this.#quotes = quotes;
    }

    /** The same escape, writing a control character as `controls` says. */
    controls(controls: Controls): HtmlEscape {
        return new HtmlEscape(controls, this.#quotes);
    }

    /**
     * The same escape, writing `"` and `'` as they are where `quotes` is false: for text between
     * tags alone, which no quote ends. A value between quotes is written with them escaped.
     */
    quotes(quotes: boolean): HtmlEscape {
        return new HtmlEscape(this.#controls, quotes);
    }

    /**
     * `text` written as HTML: as the text of an element and, with the quotes escaped, as a value
     * between either quote.
     */
    escape(text: string): string {
        return this.#write(text, true, this.#quotes);
    }

    /**
     * `text` written as the text of an element, and nowhere else: `&` as `&amp;` and `<` as `&lt;`,
     * with `>` and both quotes written as they are, whatever `quotes` says. A control character is
     * written as `controls` says.
     *
     * Between tags a reader takes `&` to begin a reference and `<` to begin a tag, and every other
     * character as itself: a quote ends only a value, and `>` ends only a tag. A value between
     * quotes, or text that may become one, is written with `escape`.
     */
    text(text: string): string {
        return this.#write(text, false, false);
    }

    /**
     * `text` with `&` and `<` escaped, `>` too where `greater` says so, and both quotes where
     * `quotes` does.
     */
    #write(text: string, greater: boolean, quotes: boolean): string {
        const dropped = this.#controls === 'dropped';
        let written = '';
        for (const character of text) {
            if (character === '&') {
                written += '&amp;';
            } else if (character === '<') {
                written += '&lt;';
            } else if (character === '>' && greater) {
                written += '&gt;';
            } else if (character === '"' && quotes) {
                written += '&quot;';
            } else if (character === "'" && quotes) {
                written += '&#39;';
            } else if (!(dropped && control(Number(character.codePointAt(0))))) {
                written += character;
            }
        }
        return written;
    }
}
