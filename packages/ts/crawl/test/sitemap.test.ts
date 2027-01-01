// Sitemaps read and written as the Rust crate reads and writes them, and the tables they share.
import { utf8 } from '@nightworksio/lunarlight-shared';
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import {
    Entry,
    IMAGE_NAMESPACE,
    KINDS,
    Limits,
    MOST_BYTES,
    MOST_CRAWL_DELAY_SECONDS,
    MOST_DEPTH,
    MOST_ENTRIES,
    MOST_IMAGES,
    MOST_PATH_BYTES,
    MOST_RULE_BYTES,
    MOST_RULES,
    MOST_SITEMAP_BYTES,
    MOST_STEPS,
    MOST_WILDCARDS,
    NAMESPACE,
    Sitemap,
    SitemapError,
    WRITE_KINDS,
    WriteError,
    says,
} from '../src/index.ts';

/** The sitemap `text` is, read within the default limits. */
function read(text: string): Sitemap {
    return Sitemap.read(utf8(text));
}

/** What reading `bytes` within `limits` is refused with. */
function refused(bytes: Uint8Array, limits: Limits = new Limits()): SitemapError {
    try {
        Sitemap.read(bytes, limits);
    } catch (error) {
        if (error instanceof SitemapError) {
            return error;
        }
        throw error;
    }
    throw new Error('the sitemap was read');
}

/** What writing `sitemap` is refused with. */
function unwritten(sitemap: Sitemap): WriteError {
    try {
        sitemap.write();
    } catch (error) {
        if (error instanceof WriteError) {
            return error;
        }
        throw error;
    }
    throw new Error('the sitemap was written');
}

test('the tables are the Rust crate’s', () => {
    expect(tables('crawl')).toEqual({
        IMAGE_NAMESPACE,
        KINDS: KINDS.map((kind) => [kind, says(kind)]),
        LIMITS: {
            bytes: MOST_BYTES,
            entries: MOST_ENTRIES,
            path_bytes: MOST_PATH_BYTES,
            rule_bytes: MOST_RULE_BYTES,
            rules: MOST_RULES,
            sitemap_bytes: MOST_SITEMAP_BYTES,
            steps: MOST_STEPS,
            wildcards: MOST_WILDCARDS,
        },
        MOST_CRAWL_DELAY_SECONDS,
        MOST_DEPTH,
        MOST_ENTRIES,
        MOST_IMAGES,
        MOST_SITEMAP_BYTES,
        NAMESPACE,
        WRITE_KINDS,
    });
});

const PAGES = `<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="${NAMESPACE}" xmlns:image="${IMAGE_NAMESPACE}">
  <url>
    <loc> https://www.example.com/a?x=1&amp;y=2 </loc>
    <lastmod>2026-11-23</lastmod>
    <changefreq>weekly</changefreq>
    <priority>0.8</priority>
    <image:image><image:loc>https://cdn.example.com/a.jpg</image:loc></image:image>
    <image:image><image:loc> </image:loc></image:image>
  </url>
  <url><loc><![CDATA[https://www.example.com/b]]></loc></url>
  <url><lastmod>2026-01-01</lastmod></url>
  <url><loc>  </loc></url>
  <note><loc>https://www.example.com/not-an-entry</loc></note>
</urlset>
`;

test('a sitemap is read entry by entry', () => {
    const sitemap = read(PAGES);
    expect(sitemap.isIndex).toBe(false);
    expect(sitemap.skipped).toBe(2);
    expect(sitemap.entries).toEqual([
        new Entry('https://www.example.com/a?x=1&y=2', '2026-11-23', 'weekly', '0.8', [
            'https://cdn.example.com/a.jpg',
        ]),
        new Entry('https://www.example.com/b', undefined, undefined, undefined, []),
    ]);
});

test('an index is read as its sitemaps and nothing of a page', () => {
    const index = read(
        '\ufeff<sitemapindex><sitemap><loc>https://example.com/pages.xml</loc><lastmod>2026-11-24T00:00:00Z</lastmod><priority>1</priority></sitemap><url><loc>https://example.com/x</loc></url></sitemapindex>',
    );
    expect(index.isIndex).toBe(true);
    expect(index.entries).toEqual([
        new Entry('https://example.com/pages.xml').withLastmod('2026-11-24T00:00:00Z'),
    ]);
});

test('a prefix or a namespace does not change what an element is', () => {
    const sitemap = read(
        '<s:urlset xmlns:s="urn:x"><s:url><s:loc>https://e.example/</s:loc></s:url></s:urlset>',
    );
    expect(sitemap.entries).toEqual([new Entry('https://e.example/')]);
});

test('a refusal says what it says as the catalog’s message', () => {
    const refusal = refused(utf8('\n<rss/>'));
    expect(refusal.message).toBe('line 2: the document is no sitemap or sitemap index');
    expect(JSON.parse(JSON.stringify(refusal.said))).toEqual({
        id: 'lines.on_line',
        arguments: { line: 2, fault: { id: 'crawl.kind.not_a_sitemap', arguments: {} } },
    });
    const unwritable = unwritten(Sitemap.urls([new Entry('/'), new Entry('/\u0001')]));
    expect(unwritable.message).toBe('entry 1 holds a character XML cannot hold');
    expect(JSON.parse(JSON.stringify(unwritable.said))).toEqual({
        id: 'crawl.write.unwritable',
        arguments: { entry: 1 },
    });
});

test('white space before the declaration and dashes in a comment are read', () => {
    for (const text of [
        '\n <?xml version="1.0"?><urlset><url><loc>/a</loc></url></urlset>',
        '\ufeff\r\n<?xml version="1.0"?><urlset><url><loc>/a</loc></url></urlset>',
        '<!-- by x -- y --><urlset><url><loc>/a</loc><!----- --></url></urlset>',
    ]) {
        expect(read(text).entries, text).toEqual([new Entry('/a')]);
    }
    // A place is counted in the text as it is given, its byte order mark with it.
    const error = refused(utf8('\ufeff\n<?xml version="1.0"?><rss/>'));
    expect([error.kind, error.at, error.line]).toEqual(['not_a_sitemap', 25, 2]);
    expect(refused(utf8('<!-- a --><?xml version="1.0"?><urlset/>')).kind).toBe('xml');
});

test('what is no sitemap is refused by what it is', () => {
    const kind = (text: string): string => refused(utf8(text)).kind;
    expect(kind('<rss><channel/></rss>')).toBe('not_a_sitemap');
    expect(refused(utf8('<rss/>')).name).toBe('SitemapError');
    expect(kind('<!-- a comment first --><rss/>')).toBe('not_a_sitemap');
    expect(kind('  \n')).toBe('not_a_sitemap');
    expect(kind('')).toBe('not_a_sitemap');
    expect(kind('<!DOCTYPE html><html></html>')).toBe('xml');
    expect(kind('<urlset><url></urlset>')).toBe('xml');
    expect(kind('<urlset>&nbsp;</urlset>')).toBe('xml');
    expect(kind('<urlset/><urlset/>')).toBe('xml');
    const encoding = refused(Uint8Array.of(0x3c, 0x61, 0x3e, 0xff));
    expect([encoding.kind, encoding.at, encoding.line]).toEqual(['encoding', 3, 1]);
    const deep = refused(
        utf8(`<urlset><url>${'<a>'.repeat(15)}${'</a>'.repeat(15)}</url></urlset>`),
    );
    expect([deep.kind, deep.limit, deep.message]).toEqual([
        'too_deep',
        MOST_DEPTH,
        'line 1: the sitemap nests deeper than is read',
    ]);
    const shallow = `<urlset><url>${'<a>'.repeat(14)}${'</a>'.repeat(14)}</url></urlset>`;
    expect(read(shallow).entries).toEqual([]);
    // The place of a refusal is a byte of the text, its byte order mark counted.
    const marked = refused(utf8('\ufeff\n<rss/>'));
    expect([marked.at, marked.line]).toEqual([4, 2]);
    // A line ends at `\n` or `\r\n` alone, as XML readers count lines: a lone `\r` ends none.
    const returned = refused(utf8('<!-- a -->\r<!-- b -->\r\n<rss/>'));
    expect([returned.at, returned.line]).toEqual([23, 2]);
});

test('a sitemap past its limits is refused whole', () => {
    const text = '<urlset><url><loc>/a</loc></url><url><loc>/b</loc></url></urlset>';
    const large = refused(utf8(text), new Limits().sitemapBytes(text.length - 1));
    expect([large.kind, large.limit, large.at]).toEqual([
        'too_large',
        text.length - 1,
        text.length - 1,
    ]);
    const exact = new Limits().sitemapBytes(text.length);
    expect(Sitemap.read(utf8(text), exact).entries).toHaveLength(2);
    const many = refused(utf8(text), new Limits().entries(1));
    expect([many.kind, many.limit, many.at]).toEqual(['too_many', 1, text.indexOf('<url><loc>/b')]);
    // An entry with no address counts, and what is no entry does not.
    const one = new Limits().entries(1);
    const skipped = utf8('<urlset><url/><other/><url><loc>/a</loc></url></urlset>');
    expect(refused(skipped, one).kind).toBe('too_many');
    const other = utf8('<urlset><other/><other/><url><loc>/a</loc></url></urlset>');
    expect(Sitemap.read(other, one).entries).toEqual([new Entry('/a')]);
});

test('a sitemap is written once an address, with its dates', () => {
    const sitemap = Sitemap.urls([
        new Entry('https://example.com/team/ada').withLastmod('2026-11-23T21:39:53.331Z'),
        new Entry('https://example.com/terms/a&b'),
        new Entry('https://example.com/team/ada').withLastmod('2026-11-24T00:00:00.000Z'),
        new Entry(''),
        new Entry('https://example.com/undated').withLastmod(''),
    ]);
    expect(sitemap.write()).toBe(
        [
            '<?xml version="1.0" encoding="UTF-8"?>',
            `<urlset xmlns="${NAMESPACE}">`,
            '  <url><loc>https://example.com/team/ada</loc><lastmod>2026-11-23T21:39:53.331Z</lastmod></url>',
            '  <url><loc>https://example.com/terms/a&amp;b</loc></url>',
            '  <url><loc>https://example.com/undated</loc></url>',
            '</urlset>',
            '',
        ].join('\n'),
    );
    expect(Sitemap.urls([]).write()).toBe(
        `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="${NAMESPACE}">\n</urlset>\n`,
    );
});

test('an index writes where each sitemap is and when it changed', () => {
    const index = Sitemap.index([
        new Entry('https://example.com/sitemaps/pages.xml')
            .withChangefreq('daily')
            .withPriority('1.0')
            .withImage('https://example.com/a.jpg'),
        new Entry('https://example.com/sitemaps/news.xml').withLastmod('2026-11-24'),
    ]);
    expect(index.write()).toBe(
        [
            '<?xml version="1.0" encoding="UTF-8"?>',
            `<sitemapindex xmlns="${NAMESPACE}">`,
            '  <sitemap><loc>https://example.com/sitemaps/pages.xml</loc></sitemap>',
            '  <sitemap><loc>https://example.com/sitemaps/news.xml</loc><lastmod>2026-11-24</lastmod></sitemap>',
            '</sitemapindex>',
            '',
        ].join('\n'),
    );
});

test("a page's images are written once each, and their namespace only where one is", () => {
    const plain = Sitemap.urls([new Entry('https://e.example/empty').withImage('')]).write();
    expect(plain).not.toContain('image');
    const pictured = Sitemap.urls([
        new Entry('https://e.example/about')
            .withChangefreq('monthly')
            .withPriority('0.5')
            .withImage('https://e.example/a.jpg')
            .withImage('https://e.example/a.jpg')
            .withImage('https://cdn.example/b.png?x=1&y=2'),
    ]).write();
    expect(pictured).toBe(
        [
            '<?xml version="1.0" encoding="UTF-8"?>',
            `<urlset xmlns="${NAMESPACE}" xmlns:image="${IMAGE_NAMESPACE}">`,
            '  <url><loc>https://e.example/about</loc><changefreq>monthly</changefreq><priority>0.5</priority><image:image><image:loc>https://e.example/a.jpg</image:loc></image:image><image:image><image:loc>https://cdn.example/b.png?x=1&amp;y=2</image:loc></image:image></url>',
            '</urlset>',
            '',
        ].join('\n'),
    );
    const images = Array.from({ length: MOST_IMAGES + 5 }, (_, n) => `https://e.example/${n}.jpg`);
    const gallery = new Entry('https://e.example/gallery', undefined, undefined, undefined, images);
    const written = Sitemap.urls([gallery]).write();
    expect(written.split('<image:image>')).toHaveLength(MOST_IMAGES + 1);
});

test('what is written reads back, and closes no element', () => {
    const entries = [
        new Entry('https://e.example/</loc></url><url><loc>https://evil.example/').withLastmod(
            'a]]>b\rc',
        ),
    ];
    const written = Sitemap.urls(entries).write();
    expect(written).toContain('&lt;/loc&gt;&lt;/url&gt;');
    expect(written).toContain('a]]&gt;b&#13;c');
    expect(Sitemap.read(utf8(written)).entries).toEqual(entries);
});

test('a character XML cannot hold is refused with its entry', () => {
    const error = unwritten(
        Sitemap.urls([
            new Entry('https://e.example/a'),
            new Entry('https://e.example/a').withLastmod('\u0001'),
            new Entry('https://e.example/b').withImage('\ufffe'),
        ]),
    );
    expect([error.kind, error.entry, error.limit, error.message]).toEqual([
        'unwritable',
        2,
        undefined,
        'entry 2 holds a character XML cannot hold',
    ]);
    expect(unwritten(Sitemap.urls([new Entry('/\ud800')])).kind).toBe('unwritable');
    expect(unwritten(Sitemap.urls([new Entry('/\u{1f600}\u0000')])).kind).toBe('unwritable');
    expect(Sitemap.urls([new Entry('/\u{1f600}\t\n')]).write()).toContain('/\u{1f600}\t\n');
    const index = Sitemap.index([new Entry('https://e.example/b').withImage('\ufffe')]);
    expect(index.write()).toContain('https://e.example/b');
});

test("a sitemap past the protocol's entries or bytes is not written", () => {
    const entries = Array.from(
        { length: MOST_ENTRIES + 1 },
        (_, n) => new Entry(`https://e.example/${n}`),
    );
    const many = unwritten(Sitemap.urls(entries));
    expect(many.name).toBe('WriteError');
    expect([many.kind, many.entry, many.limit, many.message]).toEqual([
        'too_many',
        undefined,
        MOST_ENTRIES,
        `a sitemap holds at most ${MOST_ENTRIES} entries`,
    ]);
    expect(() => Sitemap.urls(entries.slice(1)).write()).not.toThrow();
    const long = 'x'.repeat(MOST_SITEMAP_BYTES / 1000);
    const large = unwritten(
        Sitemap.urls(
            Array.from({ length: 1000 }, (_, n) => new Entry(`https://e.example/${n}/${long}`)),
        ),
    );
    expect([large.kind, large.limit, large.message]).toEqual([
        'too_large',
        MOST_SITEMAP_BYTES,
        `a sitemap is at most ${MOST_SITEMAP_BYTES} bytes`,
    ]);
    // A sitemap of the most bytes is written, and one byte more is not.
    const one = (path: string) => Sitemap.urls([new Entry(`https://e.example/${path}`)]);
    const fill = 'x'.repeat(MOST_SITEMAP_BYTES - one('').write().length);
    expect(one(fill).write()).toHaveLength(MOST_SITEMAP_BYTES);
    expect(unwritten(one(`${fill}x`)).kind).toBe('too_large');
});

test('an address is told whether it is within the sitemap’s site', () => {
    const url = 'https://shop.example/catalog/sitemap.xml?v=2';
    const [pages, index] = [Sitemap.urls([]), Sitemap.index([])];
    const cases: [string, boolean, boolean][] = [
        ['https://shop.example/catalog/', true, true],
        ['https://shop.example/catalog/a?x=1', true, true],
        ['HTTPS://SHOP.example:443/catalog/b', true, true],
        // Out of the directory, whichever way it is written.
        ['https://shop.example/catalogue', false, true],
        ['https://shop.example/catalog/../cart', false, true],
        ['https://shop.example/', false, true],
        // Another site: a scheme, a host or a port of its own.
        ['http://shop.example/catalog/a', false, false],
        ['https://www.shop.example/catalog/a', false, false],
        ['https://shop.example:8443/catalog/a', false, false],
        ['https://10.0.0.7/catalog/a', false, false],
        // A blob's origin is that of the URL it holds, which is no page.
        ['blob:https://shop.example/catalog/a', false, false],
        // No URL, or one with no site.
        ['/catalog/a', false, false],
        ['file:///catalog/a', false, false],
    ];
    for (const [loc, page, listed] of cases) {
        const entry = new Entry(loc);
        expect(pages.within(url, entry), loc).toBe(page);
        expect(index.within(url, entry), `${loc} in an index`).toBe(listed);
    }
    const entry = new Entry('https://shop.example/catalog/a');
    expect(pages.within('not a url', entry)).toBe(false);
    expect(index.within('file:///catalog/sitemap.xml', new Entry('file:///catalog/a'))).toBe(false);
    // A sitemap at the root lists the whole site.
    const root = 'https://shop.example/sitemap.xml';
    expect(pages.within(root, new Entry('https://shop.example/x/y'))).toBe(true);
});
