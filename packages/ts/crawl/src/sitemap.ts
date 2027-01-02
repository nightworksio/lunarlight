// Sitemaps and sitemap indexes, read through the XML reader the packages share and written, as the
// sitemap protocol writes them.

import {
    byteLength,
    textOf,
    thrownAs,
    trimmed,
    validUpTo,
    type XmlElement,
    type XmlEvent,
    XmlReader,
    XmlRefusal,
    xmlChild,
    xmlChildren,
    xmlOwnText,
} from '@nightworksio/lunarlight-shared';
import { Url } from '@nightworksio/lunarlight-url';

import { type Kind, SitemapError, WriteError } from './error.ts';
import { Limits } from './limits.ts';

/**
 * The most bytes of a sitemap that is written, as the sitemap protocol has it: 50 MiB, uncompressed.
 */
export const MOST_SITEMAP_BYTES = 52_428_800;

/** The most entries of a sitemap that is written, as the sitemap protocol has it. */
export const MOST_ENTRIES = 50_000;

/** The most images written for one page: the most a search engine reads of one. */
export const MOST_IMAGES = 1000;

/**
 * How deep a sitemap's elements nest when it is read. A sitemap's own are three deep, `urlset`,
 * `url` and `loc`, and the extensions add two, as an image's `image:image` and `image:loc` do; what
 * nests deeper is no sitemap's.
 */
export const MOST_DEPTH = 16;

/** The namespace of the sitemap protocol. */
export const NAMESPACE = 'http://www.sitemaps.org/schemas/sitemap/0.9';

/** The namespace of the image extension a page's images are written in. */
export const IMAGE_NAMESPACE = 'http://www.google.com/schemas/sitemap-image/1.1';

/** The white space XML trims around a value it reads as a word. */
const SPACE = ' \t\n\r';

/** What every sitemap starts with. */
const DECLARATION = '<?xml version="1.0" encoding="UTF-8"?>\n';

/** The characters XML holds, in no spelling of which the others can be written. */
const UNWRITABLE = /[^\t\n\r\u0020-\ud7ff\ue000-\ufffd\u{10000}-\u{10ffff}]/u;

/**
 * A page of a sitemap, or a sitemap of an index: its address, and what the protocol lets a site
 * say of it.
 *
 * Each text is as the file writes it, its white space trimmed: when it changed is a W3C datetime,
 * how often it changes is one of the protocol's words, and its priority a number from 0.0 to 1.0,
 * each of which a reader takes as a hint, so none is read further here.
 */
export class Entry {
    /** Its address. */
    readonly loc: string;
    /** When its page or sitemap last changed, where it says. */
    readonly lastmod: string | undefined;
    /** How often its page changes, where it says. An index does not write it. */
    readonly changefreq: string | undefined;
    /** How its page ranks among the site's, where it says. An index does not write it. */
    readonly priority: string | undefined;
    /** The addresses of the images on its page, in order. An index does not write them. */
    readonly images: readonly string[];

    /** The entry of the address `loc`, which says nothing more. */
    constructor(
        loc: string,
        lastmod?: string,
        changefreq?: string,
        priority?: string,
        images: readonly string[] = [],
    ) {
        this.loc = loc;
        this.lastmod = lastmod;
        this.changefreq = changefreq;
        this.priority = priority;
        this.images = images;
    }

    /** The same entry, saying when its page or sitemap last changed. */
    withLastmod(lastmod: string): Entry {
        return new Entry(this.loc, lastmod, this.changefreq, this.priority, this.images);
    }

    /** The same entry, saying how often its page changes. */
    withChangefreq(changefreq: string): Entry {
        return new Entry(this.loc, this.lastmod, changefreq, this.priority, this.images);
    }

    /** The same entry, saying how its page ranks among the site's. */
    withPriority(priority: string): Entry {
        return new Entry(this.loc, this.lastmod, this.changefreq, priority, this.images);
    }

    /** The same entry, with the address of an image on its page after the ones it has. */
    withImage(image: string): Entry {
        return new Entry(this.loc, this.lastmod, this.changefreq, this.priority, [
            ...this.images,
            image,
        ]);
    }
}

/**
 * A sitemap, which lists a site's pages, or a sitemap index, which lists its sitemaps.
 */
export class Sitemap {
    /** Whether it is an index, listing sitemaps, rather than a sitemap listing pages. */
    readonly isIndex: boolean;
    /** Its entries, in order. */
    readonly entries: readonly Entry[];
    /** How many entries a sitemap that was read had with no address. */
    readonly skipped: number;

    private constructor(isIndex: boolean, entries: readonly Entry[], skipped: number) {
        this.isIndex = isIndex;
        this.entries = entries;
        this.skipped = skipped;
    }

    /**
     * The sitemap the bytes `bytes` are, read within `limits`: a `urlset`, whose entries are its
     * `url`s, or a `sitemapindex`, whose entries are its `sitemap`s.
     *
     * The bytes are UTF-8, as the protocol asks, with a byte order mark or without. Elements are
     * told by their local names, whatever prefix or namespace they are written with, as the readers
     * a site writes for read them. An entry with no `loc`, or an empty one, is no entry, and
     * `skipped` counts it. No document type is read, and no entity XML does not define. White space
     * before the XML declaration and `--` in a comment, which XML does not allow and real sitemaps
     * have, are read past.
     *
     * @throws {SitemapError} `too_large` for bytes past `Limits.mostSitemapBytes`, before any is
     * read; `encoding` for bytes that are not UTF-8; `xml` for a text that is not XML; `too_deep`
     * for elements nested past `MOST_DEPTH`; `not_a_sitemap` for a root element that is neither;
     * and `too_many` for more entries than `Limits.mostEntries`.
     */
    static read(bytes: Uint8Array, limits: Limits = new Limits()): Sitemap {
        const most = limits.mostSitemapBytes();
        if (bytes.length > most) {
            throw new SitemapError('too_large', bytes.subarray(0, most), most, most);
        }
        const text = textOf(bytes);
        if (text === undefined) {
            throw new SitemapError('encoding', bytes, validUpTo(bytes));
        }
        const source = new Source(bytes, text);
        const index = source.root().local === 'sitemapindex';
        const named = index ? 'sitemap' : 'url';
        const entries: Entry[] = [];
        let skipped = 0;
        for (let next = source.read(); !('eof' in next); next = source.read()) {
            // Every element the loop is handed is in the root: those within one are read with it.
            if (!('start' in next)) {
                continue;
            }
            const element = source.complete(next.start);
            if (element.local !== named) {
                continue;
            }
            if (entries.length + skipped === limits.mostEntries()) {
                throw source.refused('too_many', element.start, limits.mostEntries());
            }
            const entry = entryOf(element, index);
            if (entry === undefined) {
                skipped++;
            } else {
                entries.push(entry);
            }
        }
        return new Sitemap(index, entries, skipped);
    }

    /**
     * Whether `entry`'s address is within the site of this sitemap, read from `url`, as the sitemap
     * protocol holds an address to it: the same scheme, host and port, and for a page, a path under
     * the directory the sitemap is in, so that one at `https://shop.example/catalog/sitemap.xml`
     * lists `https://shop.example/catalog/` and what is under it. An index lists sitemaps anywhere
     * on its site. An address or a `url` that is no URL is within nothing.
     *
     * Reading keeps every entry, since a site may list another's pages where that site's
     * robots.txt names the sitemap. Whoever fetches what a sitemap lists asks this first, and
     * decides what to do with an address that is not within: otherwise a sitemap points the
     * crawler at any host it names.
     */
    within(url: string, entry: Entry): boolean {
        const [sitemap, loc] = [urlOf(url), urlOf(entry.loc)];
        if (sitemap === undefined || loc === undefined) {
            return false;
        }
        // A `blob` URL has the origin of the URL it holds, which is no address of the site's own,
        // and an opaque origin is the same as none.
        if (loc.scheme() !== sitemap.scheme() || !loc.origin().sameOrigin(sitemap.origin())) {
            return false;
        }
        if (this.isIndex) {
            return true;
        }
        // A URL with a scheme, host and port has a path that starts with its `/`.
        const path = sitemap.path();
        return loc.path().startsWith(path.slice(0, path.lastIndexOf('/') + 1));
    }

    /** A sitemap of the pages `entries`, to be written. */
    static urls(entries: readonly Entry[]): Sitemap {
        return new Sitemap(false, entries, 0);
    }

    /** A sitemap index of the sitemaps `entries`, to be written. */
    static index(entries: readonly Entry[]): Sitemap {
        return new Sitemap(true, entries, 0);
    }

    /**
     * It, written as the sitemap protocol writes it: UTF-8, with its declaration, its namespace,
     * and each entry on a line of its own.
     *
     * Each address is listed once, the first time it is given; an entry with an empty address is
     * none. A page's images are written with the image extension, each once and at most
     * `MOST_IMAGES`, and its namespace is declared only in a sitemap that has one. A text is
     * escaped so that it reads back as it was given and can close no element: `&`, `<`, `>` and a
     * carriage return are written as references. An empty text of an entry is not written.
     *
     * @throws {WriteError} `unwritable` for an entry with a character no spelling makes XML,
     * `too_many` for more than `MOST_ENTRIES` addresses, and `too_large` for more than
     * `MOST_SITEMAP_BYTES` written: the caller splits the entries over several sitemaps and lists
     * those in an index.
     */
    write(): string {
        const [root, item]: [string, string] = this.isIndex
            ? ['sitemapindex', 'sitemap']
            : ['urlset', 'url'];
        const seen = new Set<string>();
        let lines = '';
        let pictured = false;
        for (const [at, entry] of this.entries.entries()) {
            if (entry.loc === '' || seen.has(entry.loc)) {
                continue;
            }
            seen.add(entry.loc);
            if (seen.size > MOST_ENTRIES) {
                throw new WriteError('too_many', MOST_ENTRIES);
            }
            let line = `<${item}>${element('loc', entry.loc, at)}`;
            line += optional('lastmod', entry.lastmod, at);
            if (!this.isIndex) {
                line += optional('changefreq', entry.changefreq, at);
                line += optional('priority', entry.priority, at);
                const images = [...new Set(entry.images)].filter((image) => image !== '');
                for (const image of images.slice(0, MOST_IMAGES)) {
                    pictured = true;
                    line += `<image:image>${element('image:loc', image, at)}</image:image>`;
                }
            }
            lines += `  ${line}</${item}>\n`;
        }
        const images = pictured ? ` xmlns:image="${IMAGE_NAMESPACE}"` : '';
        const text = `${DECLARATION}<${root} xmlns="${NAMESPACE}"${images}>\n${lines}</${root}>\n`;
        if (byteLength(text) > MOST_SITEMAP_BYTES) {
            throw new WriteError('too_large', MOST_SITEMAP_BYTES);
        }
        return text;
    }
}

/**
 * The element `name` that holds `text`, escaped so that it reads back as it is and closes nothing:
 * `>` is written as a reference too, as a sitemap's readers that are not XML readers look for its
 * tags in the text.
 *
 * @throws {WriteError} `unwritable`, naming the entry `at`, where a character of it is none XML
 * holds
 */
function element(name: string, text: string, at: number): string {
    if (UNWRITABLE.test(text)) {
        throw new WriteError('unwritable', at);
    }
    const escaped = text
        .replaceAll('&', '&amp;')
        .replaceAll('<', '&lt;')
        .replaceAll('>', '&gt;')
        .replaceAll('\r', '&#13;');
    return `<${name}>${escaped}</${name}>`;
}

/** The element `name`, where `text` is there and says something. */
function optional(name: string, text: string | undefined, at: number): string {
    return text === undefined || text === '' ? '' : element(name, text, at);
}

/** The entry `element` is, or none where it has no address. */
function entryOf(element: XmlElement, index: boolean): Entry | undefined {
    const loc = said(element, 'loc');
    if (loc === undefined) {
        return undefined;
    }
    const lastmod = said(element, 'lastmod');
    if (index) {
        return new Entry(loc, lastmod);
    }
    const images = xmlChildren(element, 'image').flatMap((image) => said(image, 'loc') ?? []);
    return new Entry(loc, lastmod, said(element, 'changefreq'), said(element, 'priority'), images);
}

/**
 * The text of the first element named `name` in `element`, its white space trimmed, or none where
 * there is no such element or it says nothing.
 */
function said(element: XmlElement, name: string): string | undefined {
    const found = xmlChild(element, name);
    const text = found === undefined ? '' : trimmed(xmlOwnText(found), SPACE);
    return text === '' ? undefined : text;
}

/** A sitemap's text, read an event at a time, each refusal of it said as this package's. */
class Source {
    readonly #bytes: Uint8Array;
    readonly #text: string;
    readonly #reader: XmlReader;

    constructor(bytes: Uint8Array, text: string) {
        this.#bytes = bytes;
        this.#text = text;
        this.#reader = new XmlReader(text, MOST_DEPTH, true);
    }

    /** The next event of the document. */
    read(): XmlEvent {
        try {
            return this.#reader.read();
        } catch (error) {
            throw this.#xml(thrownAs(error, XmlRefusal));
        }
    }

    /**
     * The root element, the first the document starts, refused where it is neither a sitemap's
     * `urlset` nor an index's `sitemapindex`.
     */
    root(): XmlElement {
        let event = this.read();
        while (!('start' in event)) {
            event = this.read();
        }
        const root = event.start;
        if (root.local !== 'urlset' && root.local !== 'sitemapindex') {
            throw this.refused('not_a_sitemap', root.start);
        }
        return root;
    }

    /** `element`, which was just read, read to its end. */
    complete(element: XmlElement): XmlElement {
        try {
            return this.#reader.complete(element);
        } catch (error) {
            throw this.#xml(thrownAs(error, XmlRefusal));
        }
    }

    /** The refusal of `kind` at the unit `at` of the text. */
    refused(kind: Kind, at: number, limit?: number): SitemapError {
        const byte = byteLength(this.#text.slice(0, at));
        return new SitemapError(kind, this.#bytes, byte, limit);
    }

    /** The reader's `refusal`, as this package's. */
    #xml(refusal: XmlRefusal): SitemapError {
        switch (refusal.kind) {
            case 'too_deep':
                return this.refused('too_deep', refusal.at, MOST_DEPTH);
            case 'no_root':
                return this.refused('not_a_sitemap', refusal.at);
            default:
                return this.refused('xml', refusal.at);
        }
    }
}

/** The URL `text` writes, or none where it is no URL: the URL package throws for nothing else. */
function urlOf(text: string): Url | undefined {
    try {
        return Url.parse(text);
    } catch {
        return undefined;
    }
}
