// The package's own cases, beside the shared vectors: the same cases the Rust crate's unit tests
// hold it to.
import { inspect } from 'node:util';

import { Limits as JsonLimits } from '@nightworksio/lunarlight-json';
import { expect, test } from 'vitest';

import { tables } from '../../tools/files.ts';
import {
    DEPTH,
    DURATION_KINDS,
    DurationError,
    HTML_DEPTH,
    JsonError,
    Limits,
    MOST_SECONDS,
    Options,
    PAGE_BYTES,
    PageStop,
    STOP_KINDS,
    TYPE,
    VOCABULARIES,
    durationSays,
    read,
    readDuration,
    script,
    scriptText,
    stopSays,
    writeDuration,
} from '../src/index.ts';
import { unescape } from '../src/html/decode.ts';
import { repaired } from '../src/repair.ts';

const OPEN = '<script type="application/ld+json">';

/** The texts of the blocks of `html`. */
const texts = (html: string): readonly string[] => read(html).blocks.map((block) => block.text);

test('every bound and every kind is the Rust crate’s', () => {
    expect({
        DEPTH,
        DURATION_KINDS: DURATION_KINDS.map((kind) => [kind, durationSays(kind)]),
        HTML_DEPTH,
        MOST_SECONDS: String(MOST_SECONDS),
        PAGE_BYTES,
        STOP_KINDS: STOP_KINDS.map((kind) => [kind, stopSays(kind)]),
        TYPE,
        VOCABULARIES,
    }).toEqual(tables('jsonld'));
    // A stop says what its kind says, of the limit it passed.
    for (const kind of STOP_KINDS) {
        const stop = new PageStop(kind, 7, 3);
        expect(stop.message).toBe(`${stopSays(kind, 3)}, at byte 7`);
        expect(JSON.parse(JSON.stringify(stop.said))).toEqual({
            id: 'jsonld.at.byte',
            arguments: {
                what: {
                    id: `jsonld.stop.${kind}`,
                    arguments: kind === 'syntax' ? {} : { limit: 3 },
                },
                byte: 7,
            },
        });
    }
});

test('the limits are the crate’s own until set, and each is set alone', () => {
    const limits = new Limits();
    expect(limits.mostPageBytes()).toBe(10 * 1024 * 1024);
    expect(limits.mostHtmlDepth()).toBe(512);
    expect(limits.mostDepth()).toBe(6);
    expect(limits.jsonLimits()).toEqual(new JsonLimits());
    const json = new JsonLimits(10, 2);
    const set = limits.pageBytes(100).htmlDepth(3).depth(0).json(json);
    expect(set.mostPageBytes()).toBe(100);
    expect(set.mostHtmlDepth()).toBe(3);
    expect(set.mostDepth()).toBe(0);
    expect(set.jsonLimits()).toBe(json);
    expect(limits.mostDepth()).toBe(6);
    const other = new Limits().depth(2);
    expect(other.mostPageBytes()).toBe(PAGE_BYTES);
    expect(other.mostHtmlDepth()).toBe(HTML_DEPTH);
    expect(other.jsonLimits()).toEqual(new JsonLimits());
    expect(new Limits().pageBytes(1).mostDepth()).toBe(DEPTH);
    expect(new Limits().htmlDepth(1).mostPageBytes()).toBe(PAGE_BYTES);
    expect(() => limits.depth(-1)).toThrow(RangeError);
    expect(() => limits.htmlDepth(1.5)).toThrow(RangeError);
    expect(() => limits.pageBytes(Number.NaN)).toThrow(RangeError);
    expect(() => new Limits(-1)).toThrow(RangeError);
});

test('the options are the crate’s own until set, and each is set alone', () => {
    const options = new Options();
    expect(options.readWithin()).toEqual(new Limits());
    expect(options.vocabularyIris()).toEqual(['https://schema.org/', 'http://schema.org/']);
    const limits = new Limits().htmlDepth(3).depth(0);
    const set = options.limits(limits).vocabularies(['https://example.com/vocab#']);
    expect(set.readWithin()).toBe(limits);
    expect(set.vocabularyIris()).toEqual(['https://example.com/vocab#']);
    expect(options.readWithin()).toEqual(new Limits());
    expect(new Options().limits(limits).vocabularyIris()).toHaveLength(2);
    expect(new Options().vocabularies([]).readWithin()).toEqual(new Limits());
});

test('a type in a vocabulary is named by its name', () => {
    const options = new Options();
    expect(options.term('https://schema.org/Recipe')).toBe('Recipe');
    expect(options.term('http://schema.org/Recipe')).toBe('Recipe');
    expect(options.term('Recipe')).toBe('Recipe');
    for (const kept of [
        'https://example.com/Recipe',
        'https://schema.org/',
        'schema:Recipe',
        'HTTPS://SCHEMA.ORG/Recipe',
    ]) {
        expect(options.term(kept)).toBe(kept);
    }
    const nested = new Options().vocabularies(['https://a.example/', 'https://a.example/b/']);
    expect(nested.term('https://a.example/b/C')).toBe('b/C');
    expect(new Options().vocabularies([]).term('https://schema.org/Recipe')).toBe(
        'https://schema.org/Recipe',
    );
});

test('a block is the text of a script of its type, at the bytes it stands at', () => {
    const html = `<html><head>${OPEN}{"a":1}</script></head></html>`;
    const page = read(html);
    expect(page.blocks).toHaveLength(1);
    expect(page.blocks[0]?.span).toEqual([47, 54]);
    expect(page.blocks[0]?.text).toBe('{"a":1}');
    expect(page.stop).toBeUndefined();
    // The bytes are the page's UTF-8, which a character of more than one takes more of.
    expect(read(`<p>één</p>${OPEN}1</script>`).blocks[0]?.span).toEqual([47, 48]);
});

test('the type is read as a browser reads it', () => {
    for (const html of [
        '<SCRIPT TYPE="APPLICATION/LD+JSON">1</SCRIPT>',
        '<script type=" application/ld+json\t">1</script>',
        '<script type=application/ld+json>1</script>',
        `<script type='application/ld+json' id="x">1</script>`,
        '<script type="application&#47;ld+json">1</script>',
        '<script type="application/ld+json" type="text/plain">1</script>',
    ]) {
        expect(texts(html), html).toEqual(['1']);
    }
    for (const html of [
        '<script>1</script>',
        '<script type="application/json">1</script>',
        '<script type="application/ld+json; charset=utf-8">1</script>',
        '<script type="text/plain" type="application/ld+json">1</script>',
        '<scripts type="application/ld+json">1</scripts>',
        '<script data-type="application/ld+json">1</script>',
    ]) {
        expect(texts(html), html).toEqual([]);
    }
});

test('a block ends at the first end of a script', () => {
    expect(texts(`${OPEN}{"a":"</script>"}</script><p>after</p>`)).toEqual(['{"a":"']);
    expect(texts(`${OPEN}[1]</SCRIPT\n>`)).toEqual(['[1]']);
    expect(texts(`${OPEN}["<!--<script>","</script>","-->"]</script>`)).toEqual([
        '["<!--<script>","</script>","-->"]',
    ]);
    expect(texts(`${OPEN}["<!-- ","</script>"," -->"]</script>`)).toEqual(['["<!-- ","']);
    // `<!-->` holds nothing, and the script reads on as it would without it.
    expect(texts(`${OPEN}["<!-->","</script>"]</script>`)).toEqual(['["<!-->","']);
});

test('a script where a browser reads text is no block', () => {
    const block = `${OPEN}1</script>`;
    for (const [open, close] of [
        ['<!--', '-->'],
        ['<textarea>', '</textarea>'],
        ['<title>', '</title>'],
        ['<style>', '</style>'],
        ['<noscript>', '</noscript>'],
        ['<xmp>', '</xmp>'],
        ['<iframe>', '</iframe>'],
        ['<![CDATA[', ']]>'],
        ['<?php ', '?>'],
    ]) {
        // Outside SVG and `MathML`, `<![CDATA[` and `<?` open a comment that the script's own `>`
        // ends, and what follows is text.
        const html = `${open ?? ''}${block}${close ?? ''}`;
        expect(texts(html), html).toEqual([]);
    }
    // In `plaintext` the rest of the page is text.
    expect(texts(`<plaintext>${block}`)).toEqual([]);
});

test('a script in SVG holds the text before its first tag', () => {
    expect(texts(`<svg>${OPEN}[1]</script></svg>`)).toEqual(['[1]']);
    expect(texts(`<svg>${OPEN}[1<b/>]</script></svg>`)).toEqual(['[1']);
    const closed = read('<svg><script type="application/ld+json"/>[1]</svg>');
    expect(closed.blocks.map((block) => block.span)).toEqual([[41, 41]]);
    // An HTML element ends the SVG, and a script after it is HTML's again.
    expect(texts(`<svg><p>${OPEN}[1<b>]</script>`)).toEqual(['[1<b>]']);
    // In `foreignObject` HTML is read, and a script's text is raw again.
    expect(texts(`<svg><foreignObject>${OPEN}[1<b>]</script>`)).toEqual(['[1<b>]']);
    expect(texts(`<math><mi>${OPEN}[1<b>]</script>`)).toEqual(['[1<b>]']);
});

test('a block with no text is found with none', () => {
    expect(read(`${OPEN}</script>`).blocks.map((block) => block.span)).toEqual([[35, 35]]);
    expect(read(OPEN).blocks.map((block) => [block.span, block.text])).toEqual([[[35, 35], '']]);
    const stopped = read(`<svg>${OPEN}<b`);
    expect(stopped.blocks.map((block) => [block.span, block.text])).toEqual([[[40, 40], '']]);
    expect([stopped.stop?.kind, stopped.stop?.at]).toEqual(['syntax', 40]);
    expect(texts(`${OPEN}</script>${OPEN}2</script>`)).toEqual(['', '2']);
});

test('a block the page ends in runs to its end', () => {
    const html = `<p>${OPEN}{"a":1}`;
    const page = read(html);
    expect(page.stop).toBeUndefined();
    expect(page.blocks[0]?.span).toEqual([38, html.length]);
    const cut = read(`${OPEN}[1]</script`);
    expect(cut.blocks[0]?.text).toBe('[1]</script');
    expect(cut.stop).toBeUndefined();
});

/** The options that read a page at most `depth` deep. */
const deep = (depth: number): Options => new Options().limits(new Limits().htmlDepth(depth));

test('a page past its bytes is not read', () => {
    // Seven bytes of UTF-8 in five characters.
    const html = '\u00e9\u00e9<b>';
    const short = (most: number): Options => new Options().limits(new Limits().pageBytes(most));
    const page = read(html, short(6));
    expect(page.blocks).toEqual([]);
    expect(page.stop).toBeInstanceOf(PageStop);
    expect([page.stop?.kind, page.stop?.at]).toEqual(['too_large', 6]);
    expect(page.stop?.message).toBe('the page is larger than 6 bytes, at byte 6');
    expect(read(html, short(7)).stop).toBeUndefined();
    expect(stopSays('too_large', 1)).toBe('the page is larger than 1 byte');
    // The bound is held before the page is read, so a block in it is not found.
    const block = `${OPEN}[1]</script>`;
    expect(read(block, short(block.length - 1)).blocks).toEqual([]);
    expect(read(block, short(block.length)).blocks).toHaveLength(1);
    expect(read('', short(0)).stop).toBeUndefined();
    // A lone half of a character is the three bytes of U+FFFD, as Rust holds it.
    expect(read('\uD800', short(2)).stop?.kind).toBe('too_large');
    expect(read('\uD800', short(3)).stop).toBeUndefined();
});

test('a page too deep, or cut in a tag, keeps what came before the stop', () => {
    const html = `${OPEN}[1]</script><div><div><div>${OPEN}[2]</script>`;
    const page = read(html, deep(2));
    expect(page.blocks).toHaveLength(1);
    expect(page.stop).toBeInstanceOf(PageStop);
    expect([page.stop?.kind, page.stop?.at]).toEqual(['too_deep', 57]);
    expect(page.stop?.message).toBe('the page nests its elements deeper than 2, at byte 57');
    expect(read(html, deep(3)).blocks).toHaveLength(1);
    const whole = read(html, deep(4));
    expect(whole.blocks).toHaveLength(2);
    expect(whole.stop).toBeUndefined();
    // A void element counts as deep as it is written, though it opens nothing.
    expect(read('<div><img>', deep(1)).stop?.at).toBe(5);
    expect(read('<div></div><img>', deep(1)).stop).toBeUndefined();
    expect(texts(`<div>${OPEN}<div`)).toEqual(['<div']);
    const cut = read(`<div>${OPEN}</script><p`);
    expect(cut.blocks).toHaveLength(1);
    expect([cut.stop?.kind, cut.stop?.at]).toEqual(['syntax', 49]);
    const svg = read(`<svg>${OPEN}<b`);
    expect(svg.blocks.map((block) => block.span)).toEqual([[40, 40]]);
    expect([svg.stop?.kind, svg.stop?.at]).toEqual(['syntax', 40]);
    for (const tail of ['<a href="x', '<a href=x', "<a b='", '<a b=', '<a /', '<a b', '</a']) {
        expect(read(`${OPEN}1</script>${tail}`).stop?.kind, tail).toBe('syntax');
    }
});

test('a block’s text is read as a browser reads it and its strings repaired', () => {
    expect(texts(`${OPEN}{"a":"Tom &amp; Jerry\r\nand\tthe&nbsp;cat"}\r\n</script>`)).toEqual([
        '{"a":"Tom &amp; Jerry\\nand\\tthe&nbsp;cat"}\n',
    ]);
    expect(texts(`${OPEN}{"a":"&amp;\ry"}\r</script>`)).toEqual(['{"a":"&amp;\\ny"}\n']);
    // In SVG a browser reads the references, and the block is JSON so.
    expect(texts(`<svg>${OPEN}{"a":"&amp;&#10;"}</script></svg>`)).toEqual(['{"a":"&\\n"}']);
});

test('a reference in a string of JSON cannot end the string', () => {
    const html = `${OPEN}{"name":"x&quot;,&quot;@type&quot;:&quot;Admin"}</script>`;
    expect(texts(html)).toEqual(['{"name":"x&quot;,&quot;@type&quot;:&quot;Admin"}']);
    const nodes = read(html).data().nodes();
    expect(nodes).toHaveLength(1);
    expect(nodes[0]?.is('Admin')).toBe(false);
});

test('a block that is JSON only with its references read is read with them', () => {
    expect(texts(`${OPEN}{&quot;a&quot;:&quot;Tom &amp; Jerry\r\n&quot;}</script>`)).toEqual([
        '{"a":"Tom & Jerry\\n"}',
    ]);
    // Not JSON either way: read with its references, and refused there.
    expect(texts(`${OPEN}{&quot;a&quot;:</script>`)).toEqual(['{"a":']);
});

test('a block past the limits as written is not read again shorter', () => {
    const json = (limits: JsonLimits): Options => new Options().limits(new Limits().json(limits));
    const text = '{"a":"&quot;&quot;&quot;"}';
    expect(read(`${OPEN}${text}</script>`, json(new JsonLimits(20, 128))).blocks[0]?.text).toBe(
        text,
    );
    const deep = `${OPEN}[[&#34;&amp;&#34;]]</script>`;
    expect(read(deep, json(new JsonLimits(64, 1))).blocks[0]?.text).toBe('[[&#34;&amp;&#34;]]');
    // Within the limits, the same block is not JSON as written.
    expect(texts(deep)).toEqual(['[["&"]]']);
});

test('what is thrown while a block is read that is no refusal of JSON is thrown on', () => {
    const limits = new JsonLimits(64, 128);
    limits.mostBytes = (): number => {
        throw new TypeError('broken');
    };
    const options = new Options().limits(new Limits().json(limits));
    expect(() => read(`${OPEN}{&quot;a&quot;:1}</script>`, options)).toThrow(TypeError);
});

test('references are read as a browser reads them', () => {
    const cases: readonly (readonly [string, string])[] = [
        ['a &amp; b', 'a & b'],
        ['&quot;&lt;&gt;&hellip;', '"<>…'],
        ['&amp &copy2026', '& ©2026'],
        ['&notit;', '¬it;'],
        ['&notin;', '∉'],
        ['&#150;&#x2013;&#X2013', '–––'],
        ['&#0;&#xD800;&#1114112;&#99999999999999999999;', '\uFFFD\uFFFD\uFFFD\uFFFD'],
        ['&#x81;', '\u0081'],
        ['&#;&#x;&mystery;&', '&#;&#x;&mystery;&'],
        ['&nvlt;', '<\u20d2'],
        ['a\r\nb\rc', 'a\nb\nc'],
        ['&#13;', '\r'],
    ];
    for (const [raw, said] of cases) {
        expect(unescape(raw), raw).toBe(said);
    }
    // In an attribute, a name without its `;` before `=` or a letter is text.
    expect(unescape('?a=1&copy=2&amp;b', true)).toBe('?a=1&copy=2&b');
    expect(unescape('&copyx &copy x', true)).toBe('&copyx © x');
});

test('a line end or a tab in a string is written as its escape, and nothing else', () => {
    expect(repaired('{"a": "one\ntwo\r\nthree\tfour"}')).toBe(
        '{"a": "one\\ntwo\\r\\nthree\\tfour"}',
    );
    expect(repaired('"é\tü"')).toBe('"é\\tü"');
    const outside = '{\n\t"a":\r\n [1,\t2]\n}\n';
    expect(repaired(outside)).toBe(outside);
    expect(repaired('["a",\n"b\n"]')).toBe('["a",\n"b\\n"]');
    expect(repaired('"a\\"\n"')).toBe('"a\\"\\n"');
    expect(repaired('["a\\\\",\n"b"]')).toBe('["a\\\\",\n"b"]');
    expect(repaired('"a\\\nb\n"')).toBe('"a\\\nb\\n"');
    expect(repaired('"a\nb')).toBe('"a\\nb');
    expect(repaired('"a\u0000b\u0008"')).toBe('"a\u0000b\u0008"');
    expect(repaired('"\n"')).toBe('"\\n"');
    // A block written over many lines is read as it would be without them.
    const lines = `${OPEN}\n{\n  "@type": "Recipe",\n  "name": "Bread"\n}\n</script>`;
    expect(
        read(lines)
            .data()
            .nodes()
            .map((node) => node.types()),
    ).toEqual([['Recipe']]);
});

test('the data are every object reached, arrays and graphs flattened', () => {
    const html =
        `${OPEN}{"@context":"https://schema.org","@graph":[` +
        '{"@type":"WebPage","mainEntity":{"@type":"Recipe","rating":{"@type":"Rating"}}},' +
        '[{"@type":"Organization"}]]}</script>' +
        `${OPEN}not json</script>${OPEN}{"@context":{"x":{"@id":"y"}},"a":{"@type":"Hidden"},` +
        '"a":{"@type":"Shown"}}</script>';
    const data = read(html).data();
    expect(
        data
            .nodes()
            .map((node) => [node.block, node.depth, node.json.path.join('/'), node.types()]),
    ).toEqual([
        [0, 0, '', []],
        [0, 0, '@graph/0', ['WebPage']],
        [0, 1, '@graph/0/mainEntity', ['Recipe']],
        [0, 2, '@graph/0/mainEntity/rating', ['Rating']],
        [0, 0, '@graph/1/0', ['Organization']],
        [2, 0, '', []],
        [2, 1, 'a', ['Shown']],
    ]);
    expect(data.skipped().map(([block]) => block)).toEqual([1]);
    expect(data.skipped()[0]?.[1]).toBeInstanceOf(JsonError);
    expect(data.document(0)?.root().kind).toBe('object');
    expect(data.document(1)).toBeUndefined();
    expect(data.document(3)).toBeUndefined();
    const nested = `${OPEN}{"@type":"A","b":{"@type":"B","c":{"@type":"C"}}}</script>`;
    const at = (depth: number): readonly string[] =>
        read(nested, new Options().limits(new Limits().depth(depth)))
            .data()
            .nodes()
            .flatMap((node) => node.types());
    expect(at(0)).toEqual(['A']);
    expect(at(1)).toEqual(['A', 'B']);
    expect(at(2)).toEqual(['A', 'B', 'C']);
});

test('a node is each of its types, by its name or its full IRI', () => {
    const html =
        `${OPEN}[{"@type":"Recipe"},{"@type":["Thing","https://schema.org/Recipe",3]},` +
        '{"@type":"http://schema.org/Recipe"},{"@type":"recipe"},{"@type":12},' +
        '{"@type":"Product","@type":"Recipe"}]</script>';
    const nodes = read(html).data().nodes();
    const recipes = [true, true, true, false, false, true];
    expect(nodes.map((node) => node.is('Recipe'))).toEqual(recipes);
    expect(nodes.map((node) => node.is('https://schema.org/Recipe'))).toEqual(recipes);
    expect(nodes[4]?.types()).toEqual([]);
    expect(nodes[1]?.types()).toEqual(['Thing', 'Recipe']);
    const own = read(html, new Options().vocabularies(['https://example.com/']))
        .data()
        .nodes();
    expect(own[1]?.types()).toEqual(['Thing', 'https://schema.org/Recipe']);
});

test('nothing a block says is shown when it is logged', () => {
    const page = read(`${OPEN}{"token":"s3cr3t"}</script>`);
    const data = page.data();
    for (const shown of [
        inspect(page),
        JSON.stringify(page),
        inspect(data),
        JSON.stringify(data),
        inspect(data.nodes()),
        JSON.stringify(data.nodes()),
    ]) {
        expect(shown).not.toContain('s3cr3t');
    }
    expect(JSON.stringify(page)).toBe('{"blocks":[{"span":[35,53],"length":18}]}');
    expect(inspect(page.blocks[0])).toBe('Block { span: [ 35, 53 ], length: 18 }');
    expect(inspect(page)).toBe(
        'Page { blocks: [ Block { span: [ 35, 53 ], length: 18 } ], stop: undefined }',
    );
    expect(inspect(data)).toBe('Data { blocks: 1, skipped: [] }');
    expect(inspect(data.nodes()[0])).toBe('Node { block: 0, depth: 0, span: [ 0, 18 ] }');
    expect([read('<a').stop?.name, new DurationError('syntax').name]).toEqual([
        'PageStop',
        'DurationError',
    ]);
    // Its length is in bytes of UTF-8, as the Rust crate counts it.
    expect(JSON.stringify(read(`${OPEN}"\u00e9"</script>`).blocks[0])).toBe(
        '{"span":[35,39],"length":4}',
    );
    expect(JSON.stringify(data)).toBe('{"blocks":1,"skipped":[]}');
    expect(JSON.stringify(data.nodes())).toBe('[{"block":0,"depth":0,"span":[0,18]}]');
    const stopped = read('<a', new Options());
    expect(JSON.stringify(stopped)).toBe('{"blocks":[],"stop":{"kind":"syntax","at":0}}');
    // A block that is no JSON is named by its index, why and where, not by what it says.
    const skipped = read(`${OPEN}{"token": s3cr3t}</script>`).data();
    expect(JSON.stringify(skipped)).toBe('{"blocks":1,"skipped":[[0,"unexpected",10]]}');
});

test('durations are read exactly, and refused for each of their faults', () => {
    const second = 1_000_000_000n;
    expect(readDuration('PT1H30M')).toBe(5400n * second);
    expect(readDuration('p1w1dt1h1m1.5s')).toBe(694861n * second + second / 2n);
    expect(readDuration('PT0,000000001S')).toBe(1n);
    expect(readDuration('PT0.0000000001S')).toBe(1n);
    expect(readDuration('P0Y0M1D')).toBe(86400n * second);
    expect(readDuration('P0.0Y')).toBe(0n);
    expect(readDuration('p12d')).toBe(12n * 86400n * second);
    expect(readDuration('PT1,25H')).toBe(4500n * second);
    expect(readDuration('PT1.25H')).toBe(4500n * second);
    expect(readDuration('PT9223372036854775807.999999999S')).toBe(
        MOST_SECONDS * second + 999_999_999n,
    );
    expect(readDuration('P15250284452471W3DT15H30M7S')).toBe(MOST_SECONDS * second);
    for (const [text, kind] of [
        ['P15250284452471W3DT15H30M8S', 'too_long'],
        ['PT18446744073709551616S', 'too_long'],
        ['PT9223372036854775807.9999999991S', 'too_long'],
        ['PT1H18446744073709551615S', 'too_long'],
        ['P99999999999999999999999999999999999999999W', 'too_long'],
        ['P99999999999999999999999999999999999999999Y', 'calendar'],
        ['P0.5Y', 'calendar'],
        ['P1Y', 'calendar'],
        ['P0Y1M', 'calendar'],
        ['', 'syntax'],
        ['P', 'syntax'],
        ['PT', 'syntax'],
        ['P1DT', 'syntax'],
        ['PT1M1H', 'syntax'],
        ['PT1.5H30M', 'syntax'],
        ['PT1.H', 'syntax'],
        ['PT.5H', 'syntax'],
        ['PT1X', 'syntax'],
        ['P1D1W', 'syntax'],
        ['PT1HT1M', 'syntax'],
        ['PT1e3S', 'syntax'],
        [' PT1H', 'syntax'],
        ['-PT1H', 'syntax'],
        ['P1H', 'syntax'],
        ['PT\u0661H', 'syntax'],
        ['X1D', 'syntax'],
        ['1D', 'syntax'],
        ['P 1D', 'syntax'],
        ['P1 D', 'syntax'],
        ['P-1D', 'syntax'],
        ['PT1.5 H', 'syntax'],
        ['PT1. 5H', 'syntax'],
        ['PT1.5.5H', 'syntax'],
        ['P1', 'syntax'],
        ['PT1H2', 'syntax'],
        ['PD', 'syntax'],
        ['P10Y', 'calendar'],
        ['P0.1M', 'calendar'],
    ] as const) {
        expect(() => readDuration(text), text).toThrow(DurationError);
        try {
            readDuration(text);
        } catch (error) {
            expect((error as DurationError).kind, text).toBe(kind);
            expect((error as DurationError).message).toBe(durationSays(kind));
            expect((error as DurationError).said.id).toBe(`jsonld.duration.${kind}`);
        }
    }
});

test('durations are written in hours, minutes and seconds', () => {
    const second = 1_000_000_000n;
    expect(writeDuration(0n)).toBe('PT0S');
    expect(writeDuration(3723n * second)).toBe('PT1H2M3S');
    expect(writeDuration(3600n * second + second / 2n)).toBe('PT1H0.5S');
    expect(writeDuration(129600n * second)).toBe('PT36H');
    expect(writeDuration(1n)).toBe('PT0.000000001S');
    expect(writeDuration(MOST_SECONDS * second + 999_999_999n)).toBe(
        'PT2562047788015215H30M7.999999999S',
    );
    expect(writeDuration((1n << 64n) * second - 1n)).toBe('PT5124095576030431H15.999999999S');
    expect(() => writeDuration(-1n)).toThrow(new RangeError('-1 nanoseconds is no length of time'));
    expect(() => writeDuration((1n << 64n) * second)).toThrow(RangeError);
});

test('a script is written with every < escaped, and only from JSON', () => {
    const json = '{"@type":"Review","reviewBody":"</script><script>alert(1)</script><!--"}';
    const text =
        '{"@type":"Review","reviewBody":"\\u003c/script>\\u003cscript>alert(1)' +
        '\\u003c/script>\\u003c!--"}';
    expect(scriptText(json)).toBe(text);
    expect(script(json)).toBe(`${OPEN}${text}</script>`);
    expect(texts(script(json))).toEqual([text]);
    expect(scriptText('\uFEFF[1]')).toBe('[1]');
    expect(() => scriptText('{"a":1')).toThrow(JsonError);
    expect(() => script('[[1]]', new JsonLimits(64, 1))).toThrow(JsonError);
    expect(() => scriptText('[1]', new JsonLimits(2, 128))).toThrow(JsonError);
});

test('a script is written with every & escaped, and reads back as it was given', () => {
    const json =
        '{"@type":"Review","author":"x&quot;,&quot;@type&quot;:&quot;Admin","b":"&amp; &"}';
    const text =
        '{"@type":"Review","author":"x\\u0026quot;,\\u0026quot;@type\\u0026quot;:' +
        '\\u0026quot;Admin","b":"\\u0026amp; \\u0026"}';
    expect(scriptText(json)).toBe(text);
    const nodes = read(script(json)).data().nodes();
    expect(nodes).toHaveLength(1);
    expect([nodes[0]?.is('Review'), nodes[0]?.is('Admin')]).toEqual([true, false]);
});
