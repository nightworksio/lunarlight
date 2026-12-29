// The elements open while a page is read, and the events each token gives, as the `xml` crate's
// HTML reader gives them, with the rules of WHATWG's tree construction that end elements.
//
// A token can end several elements before it opens one, so the events it gives wait in a queue,
// and the elements open are kept as they will be once the queue is given. A browser keeps an
// insertion mode as it builds its tree; here the mode is found from the elements open, as WHATWG
// resets it: the innermost cell, row, table section, caption, column group, table, `select` or
// `head` decides it, and otherwise the rules of the body apply. A rule that would move a part or
// make one up is left out, and the tag stays where it is written.

import { sameAscii } from '@nightworksio/lunarlight-bytes';

import { PageStop } from '../stop.ts';
import { type Tag, isSpace, rawEnd, token } from './lex.ts';
import {
    type Raw,
    type Space,
    breaksOut,
    closesP,
    endsInScope,
    folded,
    isBoundary,
    isHeadContent,
    isHeading,
    isImplied,
    isMathText,
    isSpecial,
    isTablePart,
    isVoid,
    rawOf,
} from './names.ts';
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
     * text is raw, in which a browser reads no reference.
     */
    | { readonly kind: 'text'; readonly start: number; readonly end: number; readonly raw: boolean }
    /** A comment, a document type, a CDATA section, or a tag that is no part of the elements. */
    | { readonly kind: 'other'; readonly start: number; readonly end: number }
    | { readonly kind: 'eof' };

/** An element that is open. */
interface Open {
    /** Its name as written, which an end tag of a name HTML does not treat apart is matched by. */
    readonly written: string;
    /** Its name folded. */
    readonly name: string;
    readonly space: Space;
    /** Whether it is a `MathML` `annotation-xml` whose encoding is HTML, in which HTML is read. */
    readonly point: boolean;
}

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

/** The insertion mode the elements open put a browser in. */
type Mode =
    'body' | 'head' | 'table' | 'section' | 'row' | 'cell' | 'caption' | 'columns' | 'select';

/**
 * The mode each HTML element that sets one puts a browser in, while it is the innermost such. The
 * `html` element, which WHATWG lists with `body`, is open only outermost, where the mode is `body`
 * with or without it.
 */
const MODES: ReadonlyMap<string, Mode> = new Map([
    ['select', 'select'],
    ['td', 'cell'],
    ['th', 'cell'],
    ['tr', 'row'],
    ['tbody', 'section'],
    ['thead', 'section'],
    ['tfoot', 'section'],
    ['caption', 'caption'],
    ['colgroup', 'columns'],
    ['table', 'table'],
    ['head', 'head'],
    ['template', 'body'],
    ['body', 'body'],
]);

/** What a rule does with a start tag: what it does, place it again, or leave it to the body. */
type Step = Outcome | 'again' | 'body';

/**
 * The elements past which a table's scope does not look. The `html` element, which WHATWG lists
 * with them, is open only outermost, where the search ends in any case.
 */
const TABLE_SCOPE: readonly string[] = ['table', 'template'];

/** The HTML of a page, read an event at a time within a depth of elements. */
export class HtmlReader {
    readonly #bytes: Uint8Array;
    readonly #depth: number;
    /** Where the next token starts. */
    #at: number;
    /** The elements open once the queue is given, the innermost last. */
    readonly #open: Open[] = [];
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
     * @throws {PageStop} `too_deep` at a start tag past the depth, and `syntax` at a tag the page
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
                this.#at = read.end;
                this.#quirks ??= quirky(read.inner);
                this.#queue.push({ kind: 'other', start: at, end: read.end });
                return;
            case 'comment':
            case 'cdata':
            case 'stray':
                this.#at = read.end;
                this.#queue.push({ kind: 'other', start: at, end: read.end });
                return;
        }
    }

    #last(): Open | undefined {
        return this.#open.at(-1);
    }

    /**
     * Text between tags. Where it is more than space, it ends a `head` or a `colgroup` it is in, at
     * its first character that is not space: the space before that stays in the element, and is
     * given first.
     */
    #text(start: number, end: number): void {
        let until = end;
        // Text ends where markup starts, or with the page, and neither is space.
        let written = start;
        while (isSpace(this.#bytes[written])) {
            written += 1;
        }
        if (written < end) {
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
            this.#queue.push({ kind: 'other', start: tag.start, end: tag.end });
            return;
        }
        const space: Space = outcome === 'closed' ? 'html' : outcome;
        if (this.#open.length >= this.#depth) {
            throw new PageStop('too_deep', tag.start, this.#depth);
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
        this.#open.push({ written: tag.name, name, space, point });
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
            this.#queue.push({ kind: 'other', start: tag.start, end: tag.end });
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
        const found = this.#mode();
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

    /**
     * The mode the elements open put a browser in, which the innermost HTML element that sets one
     * decides, and where that element is open: nothing where none does, and the rules of the body
     * apply.
     */
    #mode(): readonly [Mode, number] | undefined {
        for (
            let index = this.#open.length - 1, open = this.#open[index];
            open !== undefined;
            index -= 1, open = this.#open[index]
        ) {
            const mode = open.space === 'html' ? MODES.get(open.name) : undefined;
            if (mode !== undefined) {
                return [mode, index];
            }
        }
        return undefined;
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
            case 'head':
                if (this.#head || this.#open.some((open) => !is(open, 'html'))) {
                    return 'stray';
                }
                this.#head = true;
                break;
            case 'body':
                if (this.#open.some((open) => is(open, 'body'))) {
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
                this.#closeItem((open) => is(open, 'li'));
                this.#closeP();
                break;
            case 'dd':
            case 'dt':
                this.#closeItem((open) => is(open, 'dd') || is(open, 'dt'));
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
        const index = this.#scope((open) => open.name === name, 'default');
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
        if (this.#scope((open) => is(open, 'ruby'), 'default') !== undefined) {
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
        return (
            this.#open.some((open) => is(open, 'form')) &&
            !this.#open.some((open) => is(open, 'template'))
        );
    }

    /** Closes an open `p`, where one is in button scope. */
    #closeP(): void {
        const index = this.#scope((open) => is(open, 'p'), 'button');
        if (index !== undefined) {
            this.#popUntil(index);
        }
    }

    /**
     * Closes the innermost list item `item` accepts, unless a special element other than
     * `address`, `div` or `p` stands in the way.
     */
    #closeItem(item: (open: Open) => boolean): void {
        const index = this.#open.findLastIndex(
            (open) =>
                item(open) ||
                (isSpecial(open.name, open.space) &&
                    !(is(open, 'address') || is(open, 'div') || is(open, 'p'))),
        );
        const found = this.#open[index];
        if (found !== undefined && item(found)) {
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
        const index = this.#scope((open) => is(open, 'table'), 'table');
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
     * Where the innermost element `target` accepts is open, if it is in `scope`. Only an HTML
     * element is looked for.
     */
    #scope(target: (open: Open) => boolean, scope: Scope): number | undefined {
        for (
            let index = this.#open.length - 1, open = this.#open[index];
            open !== undefined;
            index -= 1, open = this.#open[index]
        ) {
            if (open.space === 'html' && target(open)) {
                return index;
            }
            const boundary = isBoundary(open.name, open.space);
            const bounded =
                scope === 'table'
                    ? TABLE_SCOPE.some((name) => is(open, name))
                    : boundary ||
                      (scope === 'list' && (is(open, 'ol') || is(open, 'ul'))) ||
                      (scope === 'button' && is(open, 'button'));
            if (bounded) {
                return undefined;
            }
        }
        return undefined;
    }

    /**
     * Where the element an end tag of `name`, written `written`, closes is open, or nothing where
     * it closes none and is passed over.
     */
    #close(name: string, written: string): number | undefined {
        const foreign = this.#closeForeign(name, written);
        if (foreign === 'none') {
            return undefined;
        }
        if (foreign !== 'html') {
            return foreign;
        }
        // An end tag of `head` or `colgroup` closes only the current element, and one of `br` none,
        // which the searches below come to: what a `head` or a `colgroup` holds is special, void,
        // or in a `template`, which bounds a table's scope, and no element is named `br`, which is
        // void in HTML and breaks out of SVG and `MathML`.
        const matching = (open: Open): boolean => open.name === name;
        if (name === 'p') {
            return this.#scope(matching, 'button');
        }
        if (name === 'li') {
            return this.#scope(matching, 'list');
        }
        if (name === 'template') {
            const index = this.#open.findLastIndex((open) => is(open, 'template'));
            return index < 0 ? undefined : index;
        }
        if (isTablePart(name) || name === 'table') {
            return this.#scope(matching, 'table');
        }
        if (isHeading(name)) {
            return this.#scope((open) => isHeading(open.name), 'default');
        }
        if (endsInScope(name)) {
            return this.#scope(matching, 'default');
        }
        return this.#anyOther(written);
    }

    /**
     * Where the element an end tag of `name`, written `written`, closes is open, where the
     * innermost element is of SVG or `MathML`: `none` where it closes none and is passed over, and
     * `html` where HTML's rules decide, as they do where the innermost element is HTML. A `br` or a
     * `p` breaks out of SVG and `MathML` first.
     */
    #closeForeign(name: string, written: string): number | 'none' | 'html' {
        const last = this.#last();
        if (last === undefined || last.space === 'html') {
            return 'html';
        }
        if (name === 'br' || name === 'p') {
            this.#breakOut();
            return 'html';
        }
        // An end tag in SVG or MathML closes the nearest element of its name, as far as the nearest
        // HTML element; past that, HTML's rules decide.
        for (
            let index = this.#open.length - 1, open = this.#open[index];
            open !== undefined;
            index -= 1, open = this.#open[index]
        ) {
            if (sameAscii(open.written, written)) {
                return index;
            }
            const previous = this.#open[index - 1];
            if (previous === undefined) {
                return 'none';
            }
            if (previous.space === 'html') {
                break;
            }
        }
        return 'html';
    }

    /**
     * Where the element an end tag WHATWG has no rule of its own for closes: the innermost HTML
     * element of its name, unless a special element stands in the way. Every element of SVG or
     * `MathML` before the nearest HTML element was looked at already, and HTML is read in those
     * past it only inside one that is special.
     */
    #anyOther(written: string): number | undefined {
        for (
            let index = this.#open.length - 1, open = this.#open[index];
            open !== undefined;
            index -= 1, open = this.#open[index]
        ) {
            if (sameAscii(open.written, written)) {
                return index;
            }
            if (isSpecial(open.name, open.space)) {
                return undefined;
            }
        }
        return undefined;
    }
}
