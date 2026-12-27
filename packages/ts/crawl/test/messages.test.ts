// Each message this package says, its English, its id and what of it leaves as JSON: the text of a
// failure is held where it fails, and the id and the arguments are what a client reads instead.
import { expect, test } from 'vitest';

import * as messages from '../src/messages.ts';

test.each([
    [messages.kindTooLarge(), 'the sitemap is larger than is read', 'crawl.kind.too_large', {}],
    [messages.kindEncoding(), 'the sitemap is not UTF-8', 'crawl.kind.encoding', {}],
    [messages.kindXml(), 'the sitemap is not XML that is read', 'crawl.kind.xml', {}],
    [messages.kindTooDeep(), 'the sitemap nests deeper than is read', 'crawl.kind.too_deep', {}],
    [
        messages.kindNotASitemap(),
        'the document is no sitemap or sitemap index',
        'crawl.kind.not_a_sitemap',
        {},
    ],
    [
        messages.kindTooMany(),
        'the sitemap holds more entries than are read',
        'crawl.kind.too_many',
        {},
    ],
    [
        messages.writeUnwritable(2),
        'entry 2 holds a character XML cannot hold',
        'crawl.write.unwritable',
        { entry: 2 },
    ],
    [
        messages.writeTooMany(2),
        'a sitemap holds at most 2 entries',
        'crawl.write.too_many',
        { limit: 2 },
    ],
    [
        messages.writeTooLarge(2),
        'a sitemap is at most 2 bytes',
        'crawl.write.too_large',
        { limit: 2 },
    ],
])('%s', (message, english, id, given) => {
    expect(message.english).toBe(english);
    expect(JSON.stringify(message.said)).toBe(JSON.stringify({ id, arguments: given }));
});
