// The HTML reader held to the rest of a page and to each rule of the `xml` crate's HTML reader where
// it is told apart, written as the steps it gives as `html.test.ts` writes them.
import { utf8 } from '@nightworksio/lunarlight-shared';
import { describe, expect, test } from 'vitest';

import { XmlError } from '../src/error.ts';
import { HtmlReader } from '../src/tree.ts';
import { events, refused, steps } from './html.ts';

describe('the rest of a page', () => {
    test('a document type and comments are read as a browser reads them', () => {
        expect(steps('<!DOCTYPE html>\n<!-- a -->\n<html></html>')).toEqual([
            '-<!DOCTYPE html>',
            't\n',
            '-<!-- a -->',
            't\n',
            '<<html>',
            '></html>',
            'eof',
        ]);
        for (const html of [
            '<!doctype HTML>',
            '<!DOCTYPEhtml>',
            '<!DOCTYPE html',
            '<!---->',
            '<!-->',
            '<!--->',
            '<!--a--!>',
            '<!--a--->',
            '<!--a--!-->',
            '<!---a-->',
            '<!--a',
            '<!--a-',
            '<!--a--',
            '<!--a--!',
            '<!--a-!',
            '<!--',
            '<?php echo 1 ?>',
            '<?xml version="1.0"?>',
            '<!x>',
            '</ x>',
            '</1>',
            '<![CDATA[x]]>',
            '<!',
            '<?',
            '<!x',
        ]) {
            expect(steps(html), html).toEqual([`-${html}`, 'eof']);
        }
    });

    test('a less-than sign that starts no markup is text', () => {
        for (const html of ['a < b', 'a <1 c', 'a<', 'a</', '<', '</', 'x <= y && y >= z', '<>']) {
            expect(steps(html), html).toEqual([`t${html}`, 'eof']);
        }
        expect(steps('</>')).toEqual(['-</>', 'eof']);
        expect(steps('a</>b')).toEqual(['ta', '-</>', 'tb', 'eof']);
    });

    test('template syntax is text, and keeps its bytes in a tag', () => {
        for (const html of [
            "<p>{{ __('x') }}</p>",
            '<p>{!! $html !!}</p>',
            '<p>{{-- a note --}}</p>',
            '<p>@if($count < 2) one @else many @endif</p>',
            '<p>{% if a %}{{ a|e }}{% endif %}{# note #}</p>',
            '<p>{{ $a->b }} &amp; {{ $c >= 1 }}</p>',
        ]) {
            const read = steps(html);
            expect(read, html).toHaveLength(4);
            expect(read[1], html).toBe(`t${html.slice(3, -4)}`);
        }
        for (const html of [
            '<div {{ $attributes }}>x</div>',
            '<input value={{ $v }}>',
            '<p @if($a) class="a" @endif>x</p>',
            "<td {{ $attributes->merge(['class' => 'x']) }}>x</td>",
            '<p>{% if a<b %}x{% endif %}</p>',
        ]) {
            expect(events(html)[0]?.kind, html).toBe('start');
        }
    });

    test('a tag the page ends in stops it, and nothing else does', () => {
        for (const [html, at] of [
            ['<p>a<b class="x', 4],
            ['<a', 0],
            ['</a', 0],
            ['\n</a b', 1],
            ['<a b', 0],
            ['<a b=', 0],
            ["<a b='x", 0],
            ['<a /', 0],
            ['<a b=c', 0],
            ['<a b ', 0],
        ] as const) {
            expect(refused(html), html).toEqual(['syntax', at]);
        }
        const reader = new HtmlReader(utf8('<p>a<b'), 128);
        expect(reader.next().kind).toBe('start');
        expect(reader.next().kind).toBe('text');
        expect(() => reader.next()).toThrow(XmlError);
        // What XML refuses, HTML reads.
        for (const html of ['<a><b></a>', '\u0001x', '&#0;', 'a]]>b', '<a b=1 b=2>', 'x<p>y']) {
            expect(() => events(html), html).not.toThrow();
        }
    });

    test('the depth is held to its bound', () => {
        expect(refused('<div><div><div>', 2)).toEqual(['too_deep', 10]);
        expect(refused('<div><div><br>', 2)).toEqual(['too_deep', 10]);
        // An end HTML implies frees the depth it took.
        expect(() => events('<p>a<p>b<p>c<p>d', 1)).not.toThrow();
        expect(() => events('<p>a<p>b<p>c<p>d', 0)).toThrow(XmlError);
    });

    test('a byte order mark is passed over and counted', () => {
        const html = '\ufeff<p>&amp;</p>';
        expect(steps(html)).toEqual(['<<p>', 't&amp;', '></p>', 'eof']);
        expect(events(html)[2]).toEqual({ kind: 'end', start: 11, end: 15 });
    });

    test('an attribute whose value is empty may end its tag at the `>`', () => {
        expect(steps('<div a=>x</div>')).toEqual(['<<div a=>', 'tx', '></div>', 'eof']);
        const [start] = events('<div a=>x</div>');
        expect(start?.kind === 'start' && start.tag.attributes).toEqual([{ name: 'a', value: '' }]);
    });

    test('a template end tag with no template open is no part of the elements', () => {
        expect(steps('<div></template></div>')).toEqual([
            '<<div>',
            '-</template>',
            '></div>',
            'eof',
        ]);
    });

    test('a table tag clears what the table holds that is no part of it', () => {
        expect(steps('<table><b><tr><td>x</table>')).toEqual([
            '<<table>',
            '<<b>',
            '>@10',
            '<<tr>',
            '<<td>',
            'tx',
            '>@19',
            '>@19',
            '></table>',
            'eof',
        ]);
    });

    test('reading on after the end gives the end', () => {
        const reader = new HtmlReader(utf8('<p>'), 128);
        expect(reader.next().kind).toBe('start');
        expect(reader.next()).toEqual({ kind: 'end', start: 3, end: 3 });
        expect(reader.next()).toEqual({ kind: 'eof' });
        expect(reader.next()).toEqual({ kind: 'eof' });
    });
});

describe('each rule, where it is told apart', () => {
    test.each([
        [
            "an end tag of a cell passes over an SVG element of the name of a table's bound",
            '<table><tr><td><svg><template></td>x',
            [
                '<<table>',
                '<<tr>',
                '<<td>',
                '<<svg>',
                '<<template>',
                '>@30',
                '>@30',
                '></td>',
                'tx',
                '>@36',
                '>@36',
                'eof',
            ],
        ],
        [
            "a MathML element named as SVG's points of HTML holds no HTML",
            '<math><desc><g/>x',
            ['<<math>', '<<desc>', '<<g/>', '>@16', 'tx', '>@17', '>@17', 'eof'],
        ],
        [
            'an SVG desc holds HTML',
            '<svg><desc><g/>x',
            ['<<svg>', '<<desc>', '<<g/>', 'tx', '>@16', '>@16', '>@16', 'eof'],
        ],
        [
            'a body in a table sets the mode of the body',
            '<table><body><tr>x',
            ['<<table>', '<<body>', '<<tr>', 'tx', '>@18', '>@18', '>@18', 'eof'],
        ],
        [
            'an end tag of a cell does not reach past a template',
            '<table><tr><td><template></td>x',
            [
                '<<table>',
                '<<tr>',
                '<<td>',
                '<<template>',
                '-</td>',
                'tx',
                '>@31',
                '>@31',
                '>@31',
                '>@31',
                'eof',
            ],
        ],
        [
            'text before any document type puts the page in quirks mode',
            'x<p>a<table>',
            ['tx', '<<p>', 'ta', '<<table>', '>@12', '>@12', 'eof'],
        ],
        [
            'a document type after text changes no mode',
            'x<!DOCTYPE html><p>a<table>',
            ['tx', '-<!DOCTYPE html>', '<<p>', 'ta', '<<table>', '>@27', '>@27', 'eof'],
        ],
        [
            'a document type after a start tag changes no mode',
            '<p><!DOCTYPE html>a<table>',
            ['<<p>', '-<!DOCTYPE html>', 'ta', '<<table>', '>@26', '>@26', 'eof'],
        ],
        [
            'a document type after an end tag changes no mode',
            '</x><!DOCTYPE html><p>a<table>',
            ['-</x>', '-<!DOCTYPE html>', '<<p>', 'ta', '<<table>', '>@30', '>@30', 'eof'],
        ],
        [
            'an end tag before any document type puts the page in quirks mode',
            '</x><p>a<table>',
            ['-</x>', '<<p>', 'ta', '<<table>', '>@15', '>@15', 'eof'],
        ],
        [
            'a document type of HTML first leaves quirks mode off',
            '<!DOCTYPE html><p>a<table>',
            ['-<!DOCTYPE html>', '<<p>', 'ta', '>@19', '<<table>', '>@26', 'eof'],
        ],
        [
            'an SVG annotation-xml holds no HTML, whatever its encoding',
            '<svg><annotation-xml encoding="text/html"><g/>x',
            [
                '<<svg>',
                '<<annotation-xml encoding="text/html">',
                '<<g/>',
                '>@46',
                'tx',
                '>@47',
                '>@47',
                'eof',
            ],
        ],
        [
            'only a MathML annotation-xml holds HTML by its encoding',
            '<math><mrow encoding="text/html"><g/>x',
            [
                '<<math>',
                '<<mrow encoding="text/html">',
                '<<g/>',
                '>@37',
                'tx',
                '>@38',
                '>@38',
                'eof',
            ],
        ],
        [
            'only the encoding attribute makes an annotation-xml hold HTML',
            '<math><annotation-xml foo="text/html"><g/>x',
            [
                '<<math>',
                '<<annotation-xml foo="text/html">',
                '<<g/>',
                '>@42',
                'tx',
                '>@43',
                '>@43',
                'eof',
            ],
        ],
        [
            'an annotation-xml of another encoding holds no HTML',
            '<math><annotation-xml encoding="x"><g/>x',
            [
                '<<math>',
                '<<annotation-xml encoding="x">',
                '<<g/>',
                '>@39',
                'tx',
                '>@40',
                '>@40',
                'eof',
            ],
        ],
        [
            'an annotation-xml of XHTML holds HTML',
            '<math><annotation-xml encoding="application/xhtml+xml"><g/>x',
            [
                '<<math>',
                '<<annotation-xml encoding="application/xhtml+xml">',
                '<<g/>',
                'tx',
                '>@60',
                '>@60',
                '>@60',
                'eof',
            ],
        ],
        [
            'an annotation-xml of HTML holds HTML',
            '<math><annotation-xml encoding="text/html"><g/>x',
            [
                '<<math>',
                '<<annotation-xml encoding="text/html">',
                '<<g/>',
                'tx',
                '>@48',
                '>@48',
                '>@48',
                'eof',
            ],
        ],
        [
            'a form in a table is closed by its own tag',
            '<table><form>x',
            ['<<table>', '<<form>', '>@13', 'tx', '>@14', 'eof'],
        ],
        [
            'an SVG element named as a void one of HTML stays open',
            '<svg><source>x',
            ['<<svg>', '<<source>', 'tx', '>@14', '>@14', 'eof'],
        ],
        [
            'a font with a colour ends the SVG',
            '<svg><font color="red">x',
            ['<<svg>', '>@5', '<<font color="red">', 'tx', '>@24', 'eof'],
        ],
        [
            'a font with a face ends the SVG',
            '<svg><font face="a">x',
            ['<<svg>', '>@5', '<<font face="a">', 'tx', '>@21', 'eof'],
        ],
        [
            'a font with a size ends the SVG',
            '<svg><font size="1">x',
            ['<<svg>', '>@5', '<<font size="1">', 'tx', '>@21', 'eof'],
        ],
        [
            'a font with no style stays in the SVG',
            '<svg><font>x',
            ['<<svg>', '<<font>', 'tx', '>@12', '>@12', 'eof'],
        ],
        [
            'a template stays in a column group',
            '<table><colgroup><template>x',
            ['<<table>', '<<colgroup>', '<<template>', 'tx', '>@28', '>@28', '>@28', 'eof'],
        ],
        [
            'a cell ends a header cell',
            '<table><tr><th><td>x',
            ['<<table>', '<<tr>', '<<th>', '>@15', '<<td>', 'tx', '>@20', '>@20', '>@20', 'eof'],
        ],
        [
            "an SVG element named as MathML's text holds SVG",
            '<svg><mi><g/>x',
            ['<<svg>', '<<mi>', '<<g/>', '>@13', 'tx', '>@14', '>@14', 'eof'],
        ],
        [
            "a malignmark in MathML's text is MathML",
            '<math><mi><malignmark/>x',
            ['<<math>', '<<mi>', '<<malignmark/>', '>@23', 'tx', '>@24', '>@24', 'eof'],
        ],
        [
            "an mglyph in MathML's text is MathML",
            '<math><mi><mglyph/>x',
            ['<<math>', '<<mi>', '<<mglyph/>', '>@19', 'tx', '>@20', '>@20', 'eof'],
        ],
        [
            'an svg in an annotation-xml is SVG',
            '<math><annotation-xml><svg><foreignObject><g/>x',
            [
                '<<math>',
                '<<annotation-xml>',
                '<<svg>',
                '<<foreignObject>',
                '<<g/>',
                'tx',
                '>@47',
                '>@47',
                '>@47',
                '>@47',
                '>@47',
                'eof',
            ],
        ],
        [
            'an svg in other MathML is MathML',
            '<math><mrow><svg><foreignObject><g/>x',
            [
                '<<math>',
                '<<mrow>',
                '<<svg>',
                '<<foreignObject>',
                '<<g/>',
                '>@36',
                'tx',
                '>@37',
                '>@37',
                '>@37',
                '>@37',
                'eof',
            ],
        ],
        [
            "an SVG element named as MathML's text does not hold back an HTML element",
            '<svg><mi><p>x',
            ['<<svg>', '<<mi>', '>@9', '>@9', '<<p>', 'tx', '>@13', 'eof'],
        ],
        [
            "MathML's text holds back the end of a paragraph in SVG",
            '<math><mi><svg><g></p>x',
            [
                '<<math>',
                '<<mi>',
                '<<svg>',
                '<<g>',
                '>@18',
                '>@18',
                '-</p>',
                'tx',
                '>@23',
                '>@23',
                'eof',
            ],
        ],
        [
            'an SVG element named as a part of a table sets no mode',
            '<svg><caption><foreignObject><td>x',
            [
                '<<svg>',
                '<<caption>',
                '<<foreignObject>',
                '<<td>',
                'tx',
                '>@34',
                '>@34',
                '>@34',
                '>@34',
                'eof',
            ],
        ],
        [
            'a cell clears a row to the row',
            '<table><tr><b><td>x',
            ['<<table>', '<<tr>', '<<b>', '>@14', '<<td>', 'tx', '>@19', '>@19', '>@19', 'eof'],
        ],
        [
            'a row clears a section to the section',
            '<table><tbody><b><tr>x',
            ['<<table>', '<<tbody>', '<<b>', '>@17', '<<tr>', 'tx', '>@22', '>@22', '>@22', 'eof'],
        ],
        [
            'a caption ends a row',
            '<body><tr><caption>x',
            ['<<body>', '<<tr>', '>@10', '<<caption>', 'tx', '>@20', '>@20', 'eof'],
        ],
        [
            'a column ends a row',
            '<body><tr><col>x',
            ['<<body>', '<<tr>', '>@10', '<<col>', '>@15', 'tx', '>@16', 'eof'],
        ],
        [
            'a column group ends a row',
            '<body><tr><colgroup>x',
            ['<<body>', '<<tr>', '>@10', '<<colgroup>', '>@20', 'tx', '>@21', 'eof'],
        ],
        [
            'a body section ends a row',
            '<body><tr><tbody>x',
            ['<<body>', '<<tr>', '>@10', '<<tbody>', 'tx', '>@18', '>@18', 'eof'],
        ],
        [
            'a foot section ends a row',
            '<body><tr><tfoot>x',
            ['<<body>', '<<tr>', '>@10', '<<tfoot>', 'tx', '>@18', '>@18', 'eof'],
        ],
        [
            'a head section ends a row',
            '<body><tr><thead>x',
            ['<<body>', '<<tr>', '>@10', '<<thead>', 'tx', '>@18', '>@18', 'eof'],
        ],
        [
            'a caption ends a section',
            '<body><tbody><caption>x',
            ['<<body>', '<<tbody>', '>@13', '<<caption>', 'tx', '>@23', '>@23', 'eof'],
        ],
        [
            'a column ends a section',
            '<body><tbody><col>x',
            ['<<body>', '<<tbody>', '>@13', '<<col>', '>@18', 'tx', '>@19', 'eof'],
        ],
        [
            'a column group ends a section',
            '<body><tbody><colgroup>x',
            ['<<body>', '<<tbody>', '>@13', '<<colgroup>', '>@23', 'tx', '>@24', 'eof'],
        ],
        [
            'a body section ends a section',
            '<body><tbody><tbody>x',
            ['<<body>', '<<tbody>', '>@13', '<<tbody>', 'tx', '>@21', '>@21', 'eof'],
        ],
        [
            'a foot section ends a section',
            '<body><tbody><tfoot>x',
            ['<<body>', '<<tbody>', '>@13', '<<tfoot>', 'tx', '>@21', '>@21', 'eof'],
        ],
        [
            'a head section ends a section',
            '<body><tbody><thead>x',
            ['<<body>', '<<tbody>', '>@13', '<<thead>', 'tx', '>@21', '>@21', 'eof'],
        ],
        [
            'a cell stays in a section',
            '<table><tbody><td>x',
            ['<<table>', '<<tbody>', '<<td>', 'tx', '>@19', '>@19', '>@19', 'eof'],
        ],
        [
            'a header cell stays in a section',
            '<table><tbody><th>x',
            ['<<table>', '<<tbody>', '<<th>', 'tx', '>@19', '>@19', '>@19', 'eof'],
        ],
        [
            'an input ends a select',
            '<select><input>x',
            ['<<select>', '>@8', '<<input>', '>@15', 'tx', 'eof'],
        ],
        [
            'a keygen ends a select',
            '<select><keygen>x',
            ['<<select>', '>@8', '<<keygen>', '>@16', 'tx', 'eof'],
        ],
        [
            'a textarea ends a select',
            '<select><textarea>x',
            ['<<select>', '>@8', '<<textarea>', 'tx', '>@19', 'eof'],
        ],
        [
            'a second head is no part of the elements',
            '<head></head><head>x',
            ['<<head>', '></head>', '-<head>', 'tx', 'eof'],
        ],
        [
            'a plaintext ends a paragraph',
            '<p>a<plaintext>b',
            ['<<p>', 'ta', '>@4', '<<plaintext>', 'tb', '>@16', 'eof'],
        ],
        [
            'a plaintext stays in a list item',
            '<li>a<plaintext>b',
            ['<<li>', 'ta', '<<plaintext>', 'tb', '>@17', '>@17', 'eof'],
        ],
        [
            'a list item ends a paragraph',
            '<p>a<li>b',
            ['<<p>', 'ta', '>@4', '<<li>', 'tb', '>@9', 'eof'],
        ],
        [
            'a description ends a paragraph',
            '<p>a<dd>b',
            ['<<p>', 'ta', '>@4', '<<dd>', 'tb', '>@9', 'eof'],
        ],
        [
            'an option group ends an option',
            '<option>a<optgroup>b',
            ['<<option>', 'ta', '>@9', '<<optgroup>', 'tb', '>@20', 'eof'],
        ],
        [
            'a ruby base ends an annotation',
            '<ruby><rt>a<rb>b',
            ['<<ruby>', '<<rt>', 'ta', '>@11', '<<rb>', 'tb', '>@16', '>@16', 'eof'],
        ],
        [
            'an annotation stays in its container',
            '<ruby><rtc>a<rt>b',
            ['<<ruby>', '<<rtc>', 'ta', '<<rt>', 'tb', '>@17', '>@17', '>@17', 'eof'],
        ],
        [
            'a list item looks past an address',
            '<li>a<address>b<li>c',
            ['<<li>', 'ta', '<<address>', 'tb', '>@15', '>@15', '<<li>', 'tc', '>@20', 'eof'],
        ],
        [
            'a list item looks past a paragraph',
            '<li>a<p>b<li>c',
            ['<<li>', 'ta', '<<p>', 'tb', '>@9', '>@9', '<<li>', 'tc', '>@14', 'eof'],
        ],
        [
            'an end tag of a cell passes over an SVG element of its name',
            '<table><tr><td><svg><td><foreignObject><b></td>x',
            [
                '<<table>',
                '<<tr>',
                '<<td>',
                '<<svg>',
                '<<td>',
                '<<foreignObject>',
                '<<b>',
                '>@42',
                '>@42',
                '>@42',
                '>@42',
                '></td>',
                'tx',
                '>@48',
                '>@48',
                'eof',
            ],
        ],
        [
            'an end tag of a row does not reach past a table',
            '<tr><td><table></tr>x',
            ['<<tr>', '<<td>', '<<table>', '-</tr>', 'tx', '>@21', '>@21', '>@21', 'eof'],
        ],
        [
            'an end tag of a list item does not reach past an unordered list',
            '<li><ul>a</li>x',
            ['<<li>', '<<ul>', 'ta', '-</li>', 'tx', '>@15', '>@15', 'eof'],
        ],
        [
            'an end tag of a list item does not reach past an ordered list',
            '<li><ol>a</li>x',
            ['<<li>', '<<ol>', 'ta', '-</li>', 'tx', '>@15', '>@15', 'eof'],
        ],
        [
            'an end tag of a paragraph does not reach past a button',
            '<p><button></p>x',
            ['<<p>', '<<button>', '-</p>', 'tx', '>@16', '>@16', 'eof'],
        ],
        [
            'an end tag in SVG looks no further than the nearest HTML element',
            '<svg><a><foreignObject><div><svg><g></a>x',
            [
                '<<svg>',
                '<<a>',
                '<<foreignObject>',
                '<<div>',
                '<<svg>',
                '<<g>',
                '-</a>',
                'tx',
                '>@41',
                '>@41',
                '>@41',
                '>@41',
                '>@41',
                '>@41',
                'eof',
            ],
        ],
        [
            'an end tag of a paragraph reaches past a select',
            '<p><select></p>x',
            ['<<p>', '<<select>', '>@11', '></p>', 'tx', 'eof'],
        ],
        [
            'an end tag of a list item reaches past a select',
            '<li><select></li>x',
            ['<<li>', '<<select>', '>@12', '></li>', 'tx', 'eof'],
        ],
        [
            'SVG holds CDATA',
            '<svg><![CDATA[a>b]]>x',
            ['<<svg>', '-<![CDATA[a>b]]>', 'tx', '>@21', 'eof'],
        ],
        [
            'HTML holds no CDATA',
            '<p><![CDATA[a>b]]>x',
            ['<<p>', '-<![CDATA[a>', 'tb]]>x', '>@19', 'eof'],
        ],
        [
            'a page holds no CDATA outside any element',
            '<![CDATA[a>b]]>x',
            ['-<![CDATA[a>', 'tb]]>x', 'eof'],
        ],
        [
            'a part of a table ends a row up to the html element',
            '<html><tr><caption>x',
            ['<<html>', '<<tr>', '>@10', '<<caption>', 'tx', '>@20', '>@20', 'eof'],
        ],
        [
            'a part of a table ends a row up to a template',
            '<table><template><tr><caption>x',
            [
                '<<table>',
                '<<template>',
                '<<tr>',
                '>@21',
                '<<caption>',
                'tx',
                '>@31',
                '>@31',
                '>@31',
                'eof',
            ],
        ],
        [
            'a tag a select has no rule for stays in it',
            '<select><b>x',
            ['<<select>', '<<b>', 'tx', '>@12', '>@12', 'eof'],
        ],
        [
            'a parenthesis stays in its container',
            '<ruby><rtc>a<rp>b',
            ['<<ruby>', '<<rtc>', 'ta', '<<rp>', 'tb', '>@17', '>@17', '>@17', 'eof'],
        ],
        [
            'an end tag looks past a list',
            '<div><ul>a</div>x',
            ['<<div>', '<<ul>', 'ta', '>@10', '></div>', 'tx', 'eof'],
        ],
        [
            'an end tag looks past a button',
            '<div><button>a</div>x',
            ['<<div>', '<<button>', 'ta', '>@14', '></div>', 'tx', 'eof'],
        ],
        [
            'an end tag in SVG looks past an HTML point that holds SVG',
            '<svg><g><foreignObject><svg><circle></g>x',
            [
                '<<svg>',
                '<<g>',
                '<<foreignObject>',
                '<<svg>',
                '<<circle>',
                '>@36',
                '>@36',
                '>@36',
                '></g>',
                'tx',
                '>@41',
                'eof',
            ],
        ],
        [
            'a table opens in a header cell',
            '<table><tr><th><table>x',
            ['<<table>', '<<tr>', '<<th>', '<<table>', 'tx', '>@23', '>@23', '>@23', '>@23', 'eof'],
        ],
        [
            'a table opens in a caption',
            '<table><caption><table>x',
            ['<<table>', '<<caption>', '<<table>', 'tx', '>@24', '>@24', '>@24', 'eof'],
        ],
    ] as const)('%s', (_, html, said) => {
        expect(steps(html)).toEqual(said);
    });

    test('only the whole byte order mark is passed over', () => {
        for (const bytes of [
            [0x61, 0xbb, 0xbf],
            [0xef, 0x61, 0xbf],
            [0xef, 0xbb, 0x61],
        ]) {
            const reader = new HtmlReader(Uint8Array.from(bytes), 128);
            expect(reader.next()).toEqual({ kind: 'text', start: 0, end: 3, raw: false });
        }
    });

    test('what a tag gives is given before the page is read on', () => {
        const reader = new HtmlReader(utf8('<p><div><a'), 128);
        const given: string[] = [];
        expect(() => {
            for (;;) {
                given.push(reader.next().kind);
            }
        }).toThrow(XmlError);
        expect(given).toEqual(['start', 'end', 'start']);
    });
});

test('a part that is no element says what it is and the bytes of what it holds', () => {
    const page = '<!doctype html><!--a--><svg><![CDATA[b]]></svg></p><?c><b><html></>';
    const others = events(page).flatMap((event) =>
        event.kind === 'other' ? [[event.part, event.start, event.end, event.holds]] : [],
    );
    expect(others).toEqual([
        ['doctype', 0, 15, [10, 14]],
        ['comment', 15, 23, [19, 20]],
        ['cdata', 28, 41, [37, 38]],
        ['stray', 47, 51, [51, 51]],
        ['comment', 51, 55, [52, 54]],
        ['stray', 58, 64, [64, 64]],
        ['stray', 64, 67, [67, 67]],
    ]);
    const texts = events('<title>a</title><p>b').flatMap((event) =>
        event.kind === 'text' ? [event.raw] : [],
    );
    expect(texts).toEqual([true, false]);
});
