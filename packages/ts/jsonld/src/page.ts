// The JSON-LD blocks of a page, found as a browser finds them, as the Rust crate finds them.

import { lossy, utf8 } from '@nightworksio/lunarlight-bytes';
import { inspectedAs } from '@nightworksio/lunarlight-secret';

import { Data } from './data.ts';
import { unescape } from './html/decode.ts';
import type { Tag } from './html/lex.ts';
import { type Event, HtmlReader } from './html/tree.ts';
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
     * Its raw text with HTML's references read and each raw carriage return, line feed or tab
     * inside one of its strings written as its escape.
     */
    readonly text: string;

    /** @internal */
    constructor(span: readonly [number, number], text: string) {
        this.span = span;
        this.text = text;
    }

    /** Where it is and how long its text is, and not what it says. */
    toJSON(): { readonly span: readonly [number, number]; readonly length: number } {
        return { span: this.span, length: this.text.length };
    }
}

inspectedAs(Block, 'Block', (one) => one.toJSON());

/** A page's JSON-LD blocks, in the order they are written, and where reading it stopped. */
export class Page {
    /** Every block found, in order. */
    readonly blocks: readonly Block[];
    /**
     * Where reading the page stopped before its end, `too_deep` or `syntax`, and why; nothing where
     * the whole page was read. Every block before the stop is kept.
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
    return type !== undefined && sameAscii(trimmed(type.value), TYPE);
}

/** `text` without the space HTML counts around it. */
function trimmed(text: string): string {
    return text.replace(/^[\t\n\f\r ]+|[\t\n\f\r ]+$/gu, '');
}

/** Whether `one` and `other` are the same, whatever their ASCII case. */
function sameAscii(one: string, other: string): boolean {
    const lower = (text: string): string =>
        text.replace(/[A-Z]/gu, (capital) => capital.toLowerCase());
    return lower(one) === lower(other);
}

/**
 * The JSON-LD blocks of `html`, found through an HTML reader that reads it as the Rust crate's
 * `xml` reads it, as deep as `options` allow.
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
    const bytes = utf8(html);
    const reader = new HtmlReader(bytes, options.mostHtmlDepth());
    const blocks: Block[] = [];
    // The block whose start tag was just read, waiting for its text: where that tag ends.
    let opened: number | undefined;
    let stop: PageStop | undefined;
    for (;;) {
        let event: Event;
        try {
            event = reader.next();
        } catch (error) {
            if (!(error instanceof PageStop)) {
                throw error;
            }
            stop = error;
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
                blocks.push(new Block([event.start, event.end], repaired(unescape(raw))));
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
