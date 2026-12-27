// What this package says to a person, each message a function of its arguments.
//
// Written from the crate's `messages/en.toml` by `lunarlight-check messages --write`, and never by
// hand: a test fails where the two differ.

import * as said from '@nightworksio/lunarlight-said';

/**
 * A sitemap is a file in which a site lists the addresses of its pages, each an entry.
 *
 * `crawl.kind.too_large`
 */
export function kindTooLarge(): said.Message {
    return new said.Message('crawl.kind.too_large', 'the sitemap is larger than is read');
}

/**
 * A sitemap is a file in which a site lists the addresses of its pages, each an entry. UTF-8 is the name of an encoding.
 *
 * `crawl.kind.encoding`
 */
export function kindEncoding(): said.Message {
    return new said.Message('crawl.kind.encoding', 'the sitemap is not UTF-8');
}

/**
 * A sitemap is a file in which a site lists the addresses of its pages, each an entry. It is written in XML.
 *
 * `crawl.kind.xml`
 */
export function kindXml(): said.Message {
    return new said.Message('crawl.kind.xml', 'the sitemap is not XML that is read');
}

/**
 * A sitemap is a file in which a site lists the addresses of its pages, each an entry. An element of XML may hold other elements.
 *
 * `crawl.kind.too_deep`
 */
export function kindTooDeep(): said.Message {
    return new said.Message('crawl.kind.too_deep', 'the sitemap nests deeper than is read');
}

/**
 * A sitemap is a file in which a site lists the addresses of its pages, each an entry. A sitemap index lists other sitemaps.
 *
 * `crawl.kind.not_a_sitemap`
 */
export function kindNotASitemap(): said.Message {
    return new said.Message('crawl.kind.not_a_sitemap', 'the document is no sitemap or sitemap index');
}

/**
 * A sitemap is a file in which a site lists the addresses of its pages, each an entry.
 *
 * `crawl.kind.too_many`
 */
export function kindTooMany(): said.Message {
    return new said.Message('crawl.kind.too_many', 'the sitemap holds more entries than are read');
}

/**
 * A sitemap is a file in which a site lists the addresses of its pages, each an entry. The entry is a number, counted from 0.
 *
 * `crawl.write.unwritable`
 */
export function writeUnwritable(entry: number | bigint): said.Message {
    return new said.Message('crawl.write.unwritable', `entry ${entry} holds a character XML cannot hold`, [
        said.publicly('entry', said.whole(entry)),
    ]);
}

/**
 * A sitemap is a file in which a site lists the addresses of its pages, each an entry.
 *
 * `crawl.write.too_many`
 */
export function writeTooMany(limit: number | bigint): said.Message {
    return new said.Message('crawl.write.too_many', `a sitemap holds at most ${limit} entries`, [
        said.publicly('limit', said.whole(limit)),
    ]);
}

/**
 * A sitemap is a file in which a site lists the addresses of its pages, each an entry.
 *
 * `crawl.write.too_large`
 */
export function writeTooLarge(limit: number | bigint): said.Message {
    return new said.Message('crawl.write.too_large', `a sitemap is at most ${limit} bytes`, [
        said.publicly('limit', said.whole(limit)),
    ]);
}
