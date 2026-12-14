// Why a sitemap is not read, or not written, by the name each reason has in every language, and the
// words the Rust crate says it in.

import { RefusedOnLine } from '@nightworksio/lunarlight-bytes';

/** Why a sitemap is not read. */
export type Kind = 'too_large' | 'encoding' | 'xml' | 'too_deep' | 'not_a_sitemap' | 'too_many';

/** What each kind says, without where or how much, in the order the Rust crate declares them. */
const WORDS: Readonly<Record<Kind, string>> = {
    too_large: 'the sitemap is larger than is read',
    encoding: 'the sitemap is not UTF-8',
    xml: 'the sitemap is not XML that is read',
    too_deep: 'the sitemap nests deeper than is read',
    not_a_sitemap: 'the document is no sitemap or sitemap index',
    too_many: 'the sitemap holds more entries than are read',
};

/** Every kind, in the order the Rust crate declares them, with what it says. */
export const KINDS: readonly (readonly [Kind, string])[] = Object.entries(WORDS) as [
    Kind,
    string,
][];

/**
 * Why a sitemap was refused, and where: `line 3: the document is no sitemap or sitemap index`, a
 * line ending at `\n` or `\r\n` alone, as XML readers count lines. It holds nothing of the sitemap,
 * as an address in one may carry what its site never meant to show.
 *
 * `at` is the byte the part that is wrong starts at: the root element that is no sitemap's, the
 * entry past the limit, the first byte that is not UTF-8, or the first byte past the limit of
 * bytes. Where an error of the XML is, is the reader's to say, and readers in other languages say
 * it at other bytes; its kind is the same in each.
 */
export class SitemapError extends RefusedOnLine<Kind> {
    override readonly name = 'SitemapError';
    /** The limit passed, for `too_large`, `too_deep` and `too_many`. */
    readonly limit: number | undefined;

    /** @internal */
    constructor(kind: Kind, bytes: Uint8Array, at: number, limit?: number) {
        super(kind, WORDS[kind], bytes, at, 'newline');
        this.limit = limit;
    }
}

/** Why a sitemap was not written. */
export type WriteKind = 'unwritable' | 'too_many' | 'too_large';

/** Every kind of `WriteError`, in the order the Rust crate declares them. */
export const WRITE_KINDS: readonly WriteKind[] = ['unwritable', 'too_many', 'too_large'];

/** What a sitemap not written for `kind` says, with the entry or the limit `count` is. */
function writeWords(kind: WriteKind, count: number): string {
    switch (kind) {
        case 'unwritable':
            return `entry ${count} holds a character XML cannot hold`;
        case 'too_many':
            return `a sitemap holds at most ${count} entries`;
        case 'too_large':
            return `a sitemap is at most ${count} bytes`;
    }
}

/**
 * Why a sitemap was not written. It names the entry at fault by where it is in the list it was
 * handed, and holds nothing of it.
 *
 * `unwritable` is an entry with a character no spelling makes XML: a control character other than a
 * tab, a line feed or a carriage return, `U+FFFE`, `U+FFFF`, or half of a character. `too_many` is
 * more entries than the protocol lets one sitemap hold, once each address is listed once, and
 * `too_large` more bytes: the caller splits them over several sitemaps, and lists those in an
 * index.
 */
export class WriteError extends Error {
    override readonly name = 'WriteError';
    /** The kind's name, the same in every language. */
    readonly kind: WriteKind;
    /** Where the entry is in the list, counted from 0, for `unwritable`. */
    readonly entry: number | undefined;
    /** The most entries or bytes of a sitemap, for `too_many` and `too_large`. */
    readonly limit: number | undefined;

    /** @internal */
    constructor(kind: WriteKind, count: number) {
        super(writeWords(kind, count));
        this.kind = kind;
        this.entry = kind === 'unwritable' ? count : undefined;
        this.limit = kind === 'unwritable' ? undefined : count;
    }
}
