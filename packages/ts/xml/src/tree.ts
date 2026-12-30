// The elements open while a page is read, and the events each token gives, as the `xml` crate's
// HTML reader gives them, with the rules of WHATWG's tree construction that end elements.
//
// A token can end several elements before it opens one, so the events it gives wait in a queue,
// and the elements open are kept as they will be once the queue is given. A browser keeps an
// insertion mode as it builds its tree; here the mode is the one WHATWG resets it to from the
// elements open: the innermost cell, row, table section, caption, column group, table, `select` or
// `head` decides it, and otherwise the rules of the body apply. A rule that would move a part or
// make one up is left out, and the tag stays where it is written.
//
// Every search of the elements open is a lookup of what they keep as each opens and closes
// (`open.ts`), so no tag costs the depth: a loop here closes an element each time round, and an
// element closes once.

import { lossy, sameAscii } from '@nightworksio/lunarlight-shared';

import { firstSaid } from './decode.ts';
import { XmlError } from './error.ts';
import { type Span, type Tag, rawEnd, token } from './lex.ts';
import {
    type Raw,
    type Space,
    breaksOut,
    closesP,
    endsInScope,
    folded,
    isHeadContent,
    isHeading,
    isImplied,
    isMathText,
    isTablePart,
    isVoid,
    rawOf,
} from './names.ts';
import { type Open, Elements } from './open.ts';
import { quirky } from './quirks.ts';

/** One step through a page: what a caller of the reader is given. */
export type Event =
    /** An element's start tag, of an element that opens, or that its own tag closes. */
    | { readonly kind: 'start'; readonly tag: Tag }
    /**
     * The end of an element: the bytes of its end tag, or none where HTML implies it, at the start
     * of what implies it, at the end of its own tag where that closes it, or at the page's end.
     */
    | { readonly kind: 'end'; readonly start: number; readonly end: number }
    /**
     * Text, between the bytes `start` and `end`: `raw` where it is the text of an element whose
     * text is raw, read to its end tag as written, in which a browser reads no reference but in a
     * `title` or a `textarea`.
     */
    | { readonly kind: 'text'; readonly start: number; readonly end: number; readonly raw: boolean }
    /**
     * A comment, a document type, a CDATA section, or a tag that is no part of the elements, as
     * `part` says, and the bytes of what it holds, which for a tag are none, at its end.
     */
    | {
          readonly kind: 'other';
          readonly part: Part;
          readonly start: number;
          readonly end: number;
          readonly holds: Span;
      }
    | { readonly kind: 'eof' };

/**
 * What an event of the kind `other` is: a comment, or what a browser reads as one; a document type;
 * a CDATA section, read only in SVG and `MathML`; or a tag that is no part of the elements, which
 * the Rust crate gives as stray.
 */
export type Part = 'comment' | 'doctype' | 'cdata' | 'stray';

/** Whether `open` is the HTML element `name`, which is folded. */
const is = (open: Open, name: string): boolean => open.space === 'html' && open.name === name;

/** Whether what `open` holds is read as HTML although it is in SVG or `MathML`. */
const integrates = (open: Open): boolean =>
    open.point ||
    (open.space === 'svg' &&
        (open.name === 'foreignobject' || open.name === 'desc' || open.name === 'title'));

/** What a start tag does, once the elements it ends are closed. */
type Outcome =
    /** It opens an element in the namespace. */
    | Space
    /** It opens an HTML element that its own tag closes: a `form` in a table. */
    | 'closed'
    /** It is passed over. */
    | 'stray';

/** How far a search for an open element looks before it stops. */
type Scope = 'default' | 'list' | 'button' | 'table';

/** What a rule does with a start tag: what it does, place it again, or leave it to the body. */
type Step = Outcome | 'again' | 'body';

/**
 * The elements past which a table's scope does not look. The `html` element, which WHATWG lists
 * with them, is open only outermost, where the search ends in any case.
 */
const TABLE_SCOPE: readonly string[] = ['table', 'template'];

/** The table sections, which a new one closes. */
const SECTIONS: readonly string[] = ['tbody', 'thead', 'tfoot'];

/** The headings, of which an end tag closes any. */
const HEADINGS: readonly string[] = ['h1', 'h2', 'h3', 'h4', 'h5', 'h6'];

/** The HTML of a page, read an event at a time within a depth of elements. */
export class HtmlReader {
    readonly #bytes: Uint8Array;
    readonly #depth: number;
    /** Where the next token starts. */
    #at: number;
    /** The elements open once the queue is given, the innermost last. */
    readonly #open = new Elements();
    readonly #queue: Event[] = [];
    /** The element just opened whose text is raw, and how. */
    #raw: readonly [Raw, string] | undefined;
    /** Whether a browser reads the page in quirks mode, once what decides it is read. */
    #quirks: boolean | undefined;
    /** Where the token being placed starts, where the ends it implies are. */
    #here = 0;
    /** Whether a `head` has opened. A second is passed over. */
    #head = false;

    /** A reader at the start of `bytes`, past its byte order mark, at most `depth` deep. */
    constructor(bytes: Uint8Array, depth: number) {
        this.#bytes = bytes;
        this.#depth = depth;
        this.#at = bytes[0] === 0xef && bytes[1] === 0xbb && bytes[2] === 0xbf ? 3 : 0;
    }

    /**
     * The next step through the page.
     *
     * @throws {XmlError} `too_deep` at a start tag past the depth, and `syntax` at a tag the page
     * ends in
     */
    next(): Event {
        if (this.#queue.length === 0) {
            this.#step();
        }
        return this.#queue.shift() ?? { kind: 'eof' };
    }

    /** Reads one token into the queue. At the page's end, with no element open, it adds none. */
    #step(): void {
        const at = this.#at;
        const raw = this.#raw;
        this.#raw = undefined;
        if (raw !== undefined) {
            const end = rawEnd(this.#bytes, at, raw[0], raw[1]);
            if (end > at) {
                this.#at = end;
                this.#queue.push({ kind: 'text', start: at, end, raw: true });
                return;
            }
        }
        const last = this.#last();
        const read = token(this.#bytes, at, last !== undefined && last.space !== 'html');
        switch (read.kind) {
            case 'eof':
                this.#here = this.#bytes.length;
                while (this.#open.length > 0) {
                    this.#pop();
                }
                return;
            case 'text':
                this.#text(read.start, read.end);
                return;
            case 'start':
                this.#start(read.tag);
                return;
            case 'end':
                this.#end(read.tag);
                return;
            case 'doctype':
                this.#quirks ??= quirky(read.inner);
                this.#other(read.kind, at, read.end, read.holds);
                return;
            case 'comment':
            case 'cdata':
                this.#other(read.kind, at, read.end, read.holds);
                return;
            case 'stray':
                this.#other('stray', at, read.end, [read.end, read.end]);
                return;
        }
    }

    #last(): Open | undefined {
        return this.#open.last();
    }

    /** A part that is no element nor text, from `start` to `end`, holding `holds`. */
    #other(part: Part, start: number, end: number, holds: Span): void {
        this.#at = end;
        this.#queue.push({ kind: 'other', part, start, end, holds });
    }

    /**
     * Text between tags. Where it says more than space, it ends a `head` or a `colgroup` it is in,
     * at its first character that is not space: the space before that stays in the element, and is
     * given first. A reference counts as what it says, so `&#32;` is space and `&nbsp;` is not.
     */
    #text(start: number, end: number): void {
        let until = end;
        const said = firstSaid(lossy(this.#bytes.subarray(start, end)));
        if (said !== undefined) {
            const written = start + said;
            this.#quirks ??= true;
            const last = this.#last();
            if (last !== undefined && (is(last, 'head') || is(last, 'colgroup'))) {
                if (written > start) {
                    until = written;
                } else {
                    this.#here = start;
                    this.#pop();
                }
            }
        }
        this.#at = until;
        this.#queue.push({ kind: 'text', start, end: until, raw: false });
    }

    #start(tag: Tag): void {
        this.#at = tag.end;
        this.#here = tag.start;
        this.#quirks ??= true;
        const name = folded(tag.name, tag.length);
        const outcome = this.#place(name, tag);
        if (outcome === 'stray') {
            this.#other('stray', tag.start, tag.end, [tag.end, tag.end]);
            return;
        }
        const space: Space = outcome === 'closed' ? 'html' : outcome;
        if (this.#open.length >= this.#depth) {
            throw new XmlError('too_deep', this.#bytes, tag.start, this.#depth);
        }
        const point =
            space === 'math' &&
            name === 'annotation-xml' &&
            tag.attributes.some(
                (attribute) =>
                    sameAscii(attribute.name, 'encoding') &&
                    (sameAscii(attribute.value, 'text/html') ||
                        sameAscii(attribute.value, 'application/xhtml+xml')),
            );
        // A void element, and one of SVG or MathML written with `/>`, is closed by its own tag.
        const closed =
            outcome === 'closed' ||
            (space === 'html' && isVoid(name)) ||
            (space !== 'html' && tag.slash);
        this.#queue.push({ kind: 'start', tag });
        if (closed) {
            this.#queue.push({ kind: 'end', start: tag.end, end: tag.end });
            return;
        }
        this.#open.push(tag.name, name, space, point);
        if (space === 'html') {
            const raw = rawOf(name);
            this.#raw = raw === undefined ? undefined : [raw, name];
        }
    }

    #end(tag: Tag): void {
        this.#at = tag.end;
        this.#here = tag.start;
        this.#quirks ??= true;
        const index = this.#close(folded(tag.name, tag.length), tag.name);
        if (index === undefined) {
            this.#other('stray', tag.start, tag.end, [tag.end, tag.end]);
        } else {
            this.#popUntil(index, tag);
        }
    }

    /**
     * Closes the innermost open element, its end implied where the token placed starts. It is
     * called only where an element is open.
     */
    #pop(): void {
        this.#open.pop();
        this.#queue.push({ kind: 'end', start: this.#here, end: this.#here });
    }

    /**
     * Closes the element open at `index` and every element in it: those in it where the token
     * placed starts, and it at its end tag where `tag` is that.
     */
    #popUntil(index: number, tag?: Tag): void {
        while (this.#open.length > index + 1) {
            this.#pop();
        }
        this.#open.pop();
        const start = tag?.start ?? this.#here;
        this.#queue.push({ kind: 'end', start, end: tag?.end ?? start });
    }

    /**
     * Closes what the start tag `tag` of `name` ends, and says what it does then. Every rule that
     * places a tag again has closed at least one element first, so the loop ends.
     */
    #place(name: string, tag: Tag): Outcome {
        const foreign = this.#foreign(name);
        if (foreign !== undefined) {
            const styled = tag.attributes.some((attribute) =>
                ['color', 'face', 'size'].some((styling) => sameAscii(attribute.name, styling)),
            );
            if (!breaksOut(name, styled)) {
                return foreign;
            }
            this.#breakOut();
        }
        for (;;) {
            const step = this.#rule(name);
            if (step === 'body') {
                return this.#inBody(name);
            }
            if (step !== 'again') {
                return step;
            }
        }
    }

    /**
     * What the mode the elements open put a browser in does with a start tag of `name`.
     *
     * Where WHATWG closes the element that set the mode only if it is in table scope, it is closed
     * outright: no `table` or `template` is open inside it, as either would set the mode itself,
     * and the check falls short only for a fragment, which is never read here.
     */
    #rule(name: string): Step {
        const found = this.#open.mode();
        if (found === undefined) {
            return 'body';
        }
        const [mode, at] = found;
        switch (mode) {
            case 'head':
                return isHeadContent(name) ? 'body' : this.#closeMode(at);
            case 'columns':
                return name === 'col' || name === 'template' ? 'body' : this.#closeMode(at);
            case 'caption':
            case 'cell':
                return isTablePart(name) ? this.#closeMode(at) : 'body';
            case 'row':
                return this.#inRow(name, at);
            case 'section':
                return this.#inSection(name, at);
            case 'table':
                return this.#inTable(name);
            case 'select':
                return this.#inSelect(name, at);
            case 'body':
                return 'body';
        }
    }

    /**
     * Where a start tag of `name` is placed by the rules of SVG and `MathML`, not HTML's: the space
     * of the element it is in, which is one of those. Nothing where HTML's rules place it.
     */
    #foreign(name: string): Space | undefined {
        const current = this.#last();
        if (current === undefined || current.space === 'html') {
            return undefined;
        }
        if (current.space === 'math' && isMathText(current.name)) {
            return name === 'mglyph' || name === 'malignmark' ? current.space : undefined;
        }
        // An `svg` in an `annotation-xml` is placed by HTML's rules, as WHATWG has it for MathML's:
        // in SVG's, which has no rule of its own for it, they place it in SVG as SVG's do.
        if (current.name === 'annotation-xml' && name === 'svg') {
            return undefined;
        }
        return integrates(current) ? undefined : current.space;
    }

    /** Closes the SVG or `MathML` open, to the nearest element in which HTML is read. */
    #breakOut(): void {
        for (let current = this.#last(); current !== undefined; current = this.#last()) {
            const readsHtml =
                current.space === 'html' ||
                integrates(current) ||
                (current.space === 'math' && isMathText(current.name));
            if (readsHtml) {
                return;
            }
            this.#pop();
        }
    }

    #inRow(name: string, at: number): Step {
        switch (name) {
            case 'td':
            case 'th':
                this.#clearTo(['tr']);
                return 'html';
            case 'caption':
            case 'col':
            case 'colgroup':
            case 'tbody':
            case 'tfoot':
            case 'thead':
            case 'tr':
                return this.#closeMode(at);
            default:
                return this.#inTable(name);
        }
    }

    #inSection(name: string, at: number): Step {
        switch (name) {
            case 'tr':
            case 'td':
            case 'th':
                this.#clearTo(['tbody', 'thead', 'tfoot']);
                return 'html';
            case 'caption':
            case 'col':
            case 'colgroup':
            case 'tbody':
            case 'tfoot':
            case 'thead':
                return this.#closeMode(at);
            default:
                return this.#inTable(name);
        }
    }

    #inTable(name: string): Step {
        if (isTablePart(name)) {
            this.#clearTo(['table']);
            return 'html';
        }
        if (name === 'table') {
            return this.#closeTable();
        }
        if (name === 'form') {
            return this.#formOpen() ? 'stray' : 'closed';
        }
        return 'body';
    }

    /** As {@link HtmlReader.#rule}, in the `select` open at `at`. */
    #inSelect(name: string, at: number): Step {
        // An option closes the current option, which the rules of the body do.
        if (name === 'optgroup' || name === 'hr') {
            this.#closeCurrent('option');
            this.#closeCurrent('optgroup');
            return 'html';
        }
        if (name === 'select') {
            this.#popUntil(at);
            return 'stray';
        }
        if (
            name === 'input' ||
            name === 'keygen' ||
            name === 'textarea' ||
            name === 'table' ||
            isTablePart(name)
        ) {
            this.#popUntil(at);
            return 'again';
        }
        return 'body';
    }

    #inBody(name: string): Outcome {
        switch (name) {
            case 'html':
                if (this.#open.length > 0) {
                    return 'stray';
                }
                break;
            case 'head': {
                // An `html` opens only where nothing is open, so where the innermost element is
                // one, it is the only one.
                const last = this.#last();
                if (this.#head || (last !== undefined && !is(last, 'html'))) {
                    return 'stray';
                }
                this.#head = true;
                break;
            }
            case 'body':
                if (this.#open.named('html', 'body') >= 0) {
                    return 'stray';
                }
                break;
            case 'form':
                if (this.#formOpen()) {
                    return 'stray';
                }
                this.#closeP();
                break;
            case 'hr':
            case 'xmp':
            case 'plaintext':
                this.#closeP();
                break;
            case 'li':
                this.#closeItem(['li']);
                this.#closeP();
                break;
            case 'dd':
            case 'dt':
                this.#closeItem(['dd', 'dt']);
                this.#closeP();
                break;
            case 'button':
            case 'a':
            case 'nobr':
                this.#closeOpen(name);
                break;
            case 'table':
                if (this.#quirks !== true) {
                    this.#closeP();
                }
                break;
            case 'option':
            case 'optgroup':
                this.#closeCurrent('option');
                break;
            case 'rb':
            case 'rtc':
            case 'rp':
            case 'rt':
                this.#closeRuby(name);
                break;
            case 'svg':
                return 'svg';
            case 'math':
                return 'math';
            default:
                this.#closeBefore(name);
        }
        return 'html';
    }

    /** Closes the element `name` names where one is open in scope: a second does not nest in it. */
    #closeOpen(name: string): void {
        const index = this.#scope([name], 'default');
        if (index !== undefined) {
            this.#popUntil(index);
        }
    }

    /**
     * Closes, where a `ruby` is in scope, the elements whose end tags may be left out before a ruby
     * part `name`: all of them before an `rb` or an `rtc`, and all but an `rtc` before an `rp` or
     * an `rt`, which an `rtc` holds.
     */
    #closeRuby(name: string): void {
        if (this.#scope(['ruby'], 'default') !== undefined) {
            this.#implied(name === 'rp' || name === 'rt' ? 'rtc' : undefined);
        }
    }

    /**
     * Closes what an element `name` that has no rule of its own in the body closes: an open `p`
     * before a heading or an element that closes one, and before a heading, a heading that is the
     * innermost element.
     */
    #closeBefore(name: string): void {
        if (isHeading(name)) {
            this.#closeP();
            const last = this.#last();
            if (last?.space === 'html' && isHeading(last.name)) {
                this.#pop();
            }
        } else if (closesP(name)) {
            this.#closeP();
        }
    }

    /** Whether a `form` is open outside a `template`, in which a second is passed over. */
    #formOpen(): boolean {
        return this.#open.named('html', 'form') >= 0 && this.#open.named('html', 'template') < 0;
    }

    /** Closes an open `p`, where one is in button scope. */
    #closeP(): void {
        const index = this.#scope(['p'], 'button');
        if (index !== undefined) {
            this.#popUntil(index);
        }
    }

    /**
     * Closes the innermost list item of `items`, unless a special element other than `address`,
     * `div` or `p` stands in the way. A list item is such an element itself, so the innermost such
     * is it or one inside it, and it is closed where it is the innermost.
     */
    #closeItem(items: readonly string[]): void {
        const index = this.#open.anyNamed(items);
        if (index >= 0 && this.#open.item() === index) {
            this.#popUntil(index);
        }
    }

    /** Closes the element open at `at` and what it holds, and places the tag again. */
    #closeMode(at: number): Step {
        this.#popUntil(at);
        return 'again';
    }

    /**
     * Closes the innermost table, where it is in table scope, and places the tag again; otherwise
     * the tag is passed over.
     */
    #closeTable(): Step {
        const index = this.#scope(['table'], 'table');
        return index === undefined ? 'stray' : this.#closeMode(index);
    }

    /** Closes the innermost element, where it is the HTML element `name`. */
    #closeCurrent(name: string): void {
        const last = this.#last();
        if (last !== undefined && is(last, name)) {
            this.#pop();
        }
    }

    /**
     * Closes elements until the innermost is one of `names`: in the mode one of them sets, which is
     * the innermost element that sets a mode, so nothing between is passed over.
     */
    #clearTo(names: readonly string[]): void {
        for (let last = this.#last(); last !== undefined; last = this.#last()) {
            const current = last;
            if (names.some((name) => is(current, name))) {
                return;
            }
            this.#pop();
        }
    }

    /** Closes the elements whose end tags may be left out, from the innermost out, but `except`. */
    #implied(except: string | undefined): void {
        // HTML's rules place the tag, so the innermost element is HTML or one HTML is read in, and
        // none of those is any whose end tag may be left out; nor is the element that holds one.
        for (let last = this.#last(); last !== undefined; last = this.#last()) {
            if (!isImplied(last.name) || last.name === except) {
                return;
            }
            this.#pop();
        }
    }

    /**
     * Where the innermost HTML element of `names` is open, if it is in `scope`: if no element that
     * bounds the scope is open inside it. An element that is both is in scope, as the search meets
     * it first.
     */
    #scope(names: readonly string[], scope: Scope): number | undefined {
        const index = this.#open.anyNamed(names);
        if (index < 0) {
            return undefined;
        }
        const open = this.#open;
        const bound =
            scope === 'table'
                ? open.anyNamed(TABLE_SCOPE)
                : Math.max(
                      open.boundary(),
                      scope === 'list' ? open.anyNamed(['ol', 'ul']) : -1,
                      scope === 'button' ? open.named('html', 'button') : -1,
                  );
        return bound <= index ? index : undefined;
    }

    /**
     * Where the element an end tag of `name`, written `written`, closes is open, or nothing where
     * it closes none and is passed over.
     */
    #close(name: string, written: string): number | undefined {
        const foreign = this.#closeForeign(name, written);
        if (foreign !== 'html') {
            return foreign;
        }
        // An end tag of `head` or `colgroup` closes only the current element, and one of `br` none,
        // which the searches below come to: what a `head` or a `colgroup` holds is special, void,
        // or in a `template`, which bounds a table's scope, and no element is named `br`, which is
        // void in HTML and breaks out of SVG and `MathML`.
        const matching = [name];
        if (name === 'p') {
            return this.#scope(matching, 'button');
        }
        if (name === 'li') {
            return this.#scope(matching, 'list');
        }
        if (name === 'template') {
            const index = this.#open.named('html', 'template');
            return index < 0 ? undefined : index;
        }
        if (isTablePart(name) || name === 'table') {
            return this.#scope(matching, 'table');
        }
        if (isHeading(name)) {
            return this.#scope(HEADINGS, 'default');
        }
        if (endsInScope(name)) {
            return this.#scope(matching, 'default');
        }
        return this.#anyOther(written);
    }

    /**
     * Where the element an end tag of `name`, written `written`, closes is open, where the
     * innermost element is of SVG or `MathML`: `html` where HTML's rules decide, as they do where
     * the innermost element is HTML. A `br` or a `p` breaks out of SVG and `MathML` first.
     */
    #closeForeign(name: string, written: string): number | 'html' {
        const last = this.#last();
        if (last === undefined || last.space === 'html') {
            return 'html';
        }
        if (name === 'br' || name === 'p') {
            this.#breakOut();
            return 'html';
        }
        // An end tag in SVG or MathML closes the nearest element of its name, as far as the nearest
        // HTML element; past that, HTML's rules decide, which with no HTML element open find none,
        // so the tag is passed over.
        const index = this.#open.foreign(written);
        return index < 0 ? 'html' : index;
    }

    /**
     * Where the element an end tag WHATWG has no rule of its own for closes: the innermost element
     * of its name, unless a special element stands in the way. Only an HTML element is looked for,
     * as the `xml` crate looks: every element of SVG or `MathML` before the nearest HTML element
     * was looked at already, and HTML is read in those past it only inside one that is special.
     */
    #anyOther(written: string): number | undefined {
        const index = this.#open.named('html', written);
        return index >= 0 && this.#open.special() <= index ? index : undefined;
    }
}
