// The JSON-LD blocks of a page, found as a browser finds them, as the Rust crate finds them.

import {
    byteLength,
    longerThan,
    lossy,
    sameAscii,
    trimmed,
    utf8,
} from '@nightworksio/lunarlight-shared';
import { JsonError, type Limits as JsonLimits, parse } from '@nightworksio/lunarlight-json';
import { inspectedAs } from '@nightworksio/lunarlight-secret';
import {
    type Event,
    HtmlReader,
    type Tag,
    type XmlError,
    unescape,
} from '@nightworksio/lunarlight-xml';

import { Data } from './data.ts';
import { Options } from './options.ts';
import { repaired } from './repair.ts';
import { PageStop } from './stop.ts';

/** The type of a script that holds JSON-LD: `application/ld+json`. */
export const TYPE = 'application/ld+json';

/** One JSON-LD block of a page: where its text is, and the text its JSON is read from. */
export class Block {
    /** The bytes of the page's UTF-8 its raw text stands at, from its first to past its last. */
    readonly span: readonly [number, number];
    /**
     * Its text as a browser reads it, each line's end made `\n`, and each raw carriage return,
     * line feed or tab inside one of its strings written as its escape. Only where that is not JSON
     * and holds a `&` are HTML's references read in it, for the writers that escape JSON-LD as
     * HTML.
     */
    readonly text: string;

    /** @internal */
    constructor(span: readonly [number, number], text: string) {
        this.span = span;
        this.text = text;
    }

    /** Where it is and how many bytes of UTF-8 its text is, as in Rust, and not what it says. */
    toJSON(): { readonly span: readonly [number, number]; readonly length: number } {
        return { span: this.span, length: byteLength(this.text) };
    }
}

inspectedAs(Block, 'Block', (one) => one.toJSON());

/** A page's JSON-LD blocks, in the order they are written, and where reading it stopped. */
export class Page {
    /** Every block found, in order. */
    readonly blocks: readonly Block[];
    /**
     * Where reading the page stopped before its end, and why: `too_large` for a page past the bytes
     * of the limits, which is not read at all, `too_deep` or `syntax`; nothing where the whole page
     * was read. Every block before the stop is kept.
     */
    readonly stop: PageStop | undefined;
    /** The options it was read with, which its data is read with. */
    readonly options: Options;

    /** @internal */
    constructor(blocks: readonly Block[], stop: PageStop | undefined, options: Options) {
        this.blocks = blocks;
        this.stop = stop;
        this.options = options;
    }

    /** Each block read as JSON, within the options' limits, and the things the blocks describe. */
    data(): Data {
        return new Data(this);
    }

    /** Its blocks and its stop, and not what the blocks say. */
    toJSON(): {
        readonly blocks: readonly Block[];
        readonly stop: { readonly kind: string; readonly at: number } | undefined;
    } {
        const { stop } = this;
        return {
            blocks: this.blocks,
            stop: stop === undefined ? undefined : { kind: stop.kind, at: stop.at },
        };
    }
}

inspectedAs(Page, 'Page', (one) => one.toJSON());

/** Whether `tag` opens a script whose type is {@link TYPE}. */
function holdsJsonLd(tag: Tag): boolean {
    if (!sameAscii(tag.name, 'script')) {
        return false;
    }
    // The first attribute of the name counts, as a browser keeps the first of two.
    const type = tag.attributes.find((attribute) => sameAscii(attribute.name, 'type'));
    // Without the space HTML counts around it.
    return type !== undefined && sameAscii(trimmed(type.value, '\t\n\f\r '), TYPE);
}

/**
 * The JSON-LD blocks of `html`, found through an HTML reader that reads it as the Rust crate's
 * `xml` reads it, within the limits of `options`.
 *
 * A page of more bytes of UTF-8 than the limits read is not read: it has no blocks, and stops with
 * `too_large` at the first byte past them. Any other is read as deep as the limits allow.
 *
 * A block is a `script` element whose `type` is {@link TYPE}. Its text is the raw text up to where
 * a browser ends the element: the first `</script`, but inside a `<!--` that holds a `<script`,
 * where a browser reads that one as the end of the inner script. A `</script` written inside a
 * string of the JSON so ends the block early, and leaves JSON that no reader takes, as it leaves a
 * browser none: a reader that looked past it to where the JSON ends would read a block no browser
 * reads, and the rest of the page as JSON. A script in SVG or `MathML` is read as a browser reads
 * it there, as markup: its block is the text before the first tag or comment in it. A script in a
 * comment, a `textarea`, a `title`, a `style` or any other element whose text is raw is text and
 * no block.
 */
export function read(html: string, options: Options = new Options()): Page {
    const limits = options.readWithin();
    const most = limits.mostPageBytes();
    if (longerThan(html, most)) {
        // As many characters as the limit has bytes are as many bytes or more, so the line of the
        // limit is told from them and the rest of the page is left alone.
        const held = utf8(html.slice(0, most));
        return new Page([], new PageStop('too_large', held, most, most), options);
    }
    const bytes = utf8(html);
    const reader = new HtmlReader(bytes, limits.mostHtmlDepth());
    const blocks: Block[] = [];
    // The block whose start tag was just read, waiting for its text: where that tag ends.
    let opened: number | undefined;
    let stop: PageStop | undefined;
    for (;;) {
        let event: Event;
        try {
            event = reader.next();
        } catch (error) {
            // The reader throws nothing but where and why it stops, which a page says as its own.
            const refused = error as XmlError;
            stop = new PageStop(refused.kind, bytes, refused.at, refused.limit);
            break;
        }
        if (event.kind === 'eof') {
            break;
        }
        if (opened !== undefined) {
            const at = opened;
            opened = undefined;
            if (event.kind === 'text') {
                const raw = lossy(bytes.subarray(event.start, event.end));
                const text = blockText(raw, event.raw, limits.jsonLimits());
                blocks.push(new Block([event.start, event.end], text));
                continue;
            }
            blocks.push(new Block([at, at], ''));
        }
        if (event.kind === 'start' && holdsJsonLd(event.tag)) {
            opened = event.tag.end;
        }
    }
    // A page that stops, or ends, straight after a block's start tag leaves that block with no
    // text.
    if (opened !== undefined) {
        blocks.push(new Block([opened, opened], ''));
    }
    return new Page(blocks, stop, options);
}

/**
 * What a block's JSON is read from: its text as a browser reads it, and, where that holds a `&` and
 * is not JSON, its text with HTML's references read.
 *
 * A browser reads no reference in a script, so a page whose JSON is right is read as it is
 * written: a string that holds `&quot;` keeps it, and cannot end itself and start members of its
 * own. Only a text that is not JSON as written is read again with its references read. A text past
 * the limits as written is refused as written, as reading it again shorter could make it JSON that
 * says something else. `rawText` says whether the reader took the text as raw, as in an HTML
 * `script`, or as markup, as in SVG, where a browser reads its references.
 */
function blockText(raw: string, rawText: boolean, limits: JsonLimits): string {
    const said = rawText ? raw.replaceAll('\r\n', '\n').replaceAll('\r', '\n') : unescape(raw);
    const written = repaired(said);
    if (said.includes('&') && notJson(written, limits)) {
        return repaired(unescape(raw));
    }
    return written;
}

/** Whether `text` is refused as JSON for what it is, and not for its size or its depth. */
function notJson(text: string, limits: JsonLimits): boolean {
    try {
        parse(text, limits);
        return false;
    } catch (error) {
        if (!(error instanceof JsonError)) {
            throw error;
        }
        return error.kind !== 'too_large' && error.kind !== 'too_deep';
    }
}
