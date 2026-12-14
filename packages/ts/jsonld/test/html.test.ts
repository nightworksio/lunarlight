// The HTML reader held to the cases the `xml` crate's HTML reader is held to, each written as the
// steps it gives: `<` and a start tag, `>` and an end tag or `>@n` for an end implied at byte `n`,
// `t` and a text as written, `-` and a comment, a document type, a CDATA section or a tag that is
// no part of the elements, and `eof`.
import { utf8 } from '@nightworksio/lunarlight-bytes';
import { describe, expect, test } from 'vitest';

import { HtmlReader } from '../src/html/tree.ts';
import { PageStop } from '../src/stop.ts';
import { events, outerOf, refused, steps } from './html.ts';

describe('where an element ends', () => {
    test('a paragraph ends where a block starts', () => {
        expect(steps('<p>a<p>b<div>c</div>d')).toEqual([
            '<<p>',
            'ta',
            '>@4',
            '<<p>',
            'tb',
            '>@8',
            '<<div>',
            'tc',
            '></div>',
            'td',
            'eof',
        ]);
        for (const block of [
            'address',
            'article',
            'aside',
            'blockquote',
            'center',
            'details',
            'dialog',
            'dir',
            'div',
            'dl',
            'fieldset',
            'figcaption',
            'figure',
            'footer',
            'form',
            'header',
            'hgroup',
            'hr',
            'listing',
            'main',
            'menu',
            'nav',
            'ol',
            'p',
            'plaintext',
            'pre',
            'search',
            'section',
            'summary',
            'table',
            'ul',
            'xmp',
            'h1',
            'h2',
            'h3',
            'h4',
            'h5',
            'h6',
            'H1',
        ]) {
            expect(outerOf(`<!DOCTYPE html><p>a<${block}>`, 'p', 0), block).toBe('<p>a');
        }
        for (const inline of ['span', 'b', 'a', 'img', 'br', 'input', 'em', 'strong', 'font']) {
            const html = `<p>a<${inline}>b</p>`;
            expect(outerOf(html, 'p', 0), inline).toBe(html);
        }
        expect(outerOf('<p>a<button>b</p>', 'p', 0)).toBe('<p>a<button>b</p>');
    });

    test('a table ends a paragraph only outside quirks mode', () => {
        const quirks = '<p>a<table></table></p>';
        expect(outerOf(quirks, 'p', 0)).toBe(quirks);
        for (const doctype of [
            '<!DOCTYPE html>',
            '<!DOCTYPE html PUBLIC "-//W3C//DTD XHTML 1.0 Transitional//EN" ' +
                '"http://www.w3.org/TR/xhtml1/DTD/xhtml1-transitional.dtd">',
        ]) {
            expect(outerOf(`${doctype}<p>a<table></table></p>`, 'p', 0), doctype).toBe('<p>a');
        }
        const old =
            '<!DOCTYPE HTML PUBLIC "-//W3C//DTD HTML 4.01 Transitional//EN">' +
            '<p>a<table></table></p>';
        expect(outerOf(old, 'p', 0)).toBe('<p>a<table></table></p>');
        // Only the first thing read decides: a document type after an element is too late.
        const late = '<b></b><!DOCTYPE html><p>a<table></table></p>';
        expect(outerOf(late, 'p', 0)).toBe('<p>a<table></table></p>');
        expect(outerOf(' <!-- x --> <!DOCTYPE html><p>a<table>', 'p', 0)).toBe('<p>a');
    });

    test('an end tag closes what is open inside its element', () => {
        expect(steps('<p><span>a</p>')).toEqual(['<<p>', '<<span>', 'ta', '>@10', '></p>', 'eof']);
        expect(steps('<div><span><b>x</div>')).toEqual([
            '<<div>',
            '<<span>',
            '<<b>',
            'tx',
            '>@15',
            '>@15',
            '></div>',
            'eof',
        ]);
        expect(steps('<html><body><p>a</body></html>')).toEqual([
            '<<html>',
            '<<body>',
            '<<p>',
            'ta',
            '>@16',
            '></body>',
            '></html>',
            'eof',
        ]);
        expect(steps('<html><body><p>a')).toEqual([
            '<<html>',
            '<<body>',
            '<<p>',
            'ta',
            '>@16',
            '>@16',
            '>@16',
            'eof',
        ]);
        // A paragraph in a button is out of a block's reach.
        expect(steps('<p><button><div>')).toEqual([
            '<<p>',
            '<<button>',
            '<<div>',
            '>@16',
            '>@16',
            '>@16',
            'eof',
        ]);
    });

    test('an end tag with nothing to close is no part of the elements', () => {
        expect(steps('<div></p></div>')).toEqual(['<<div>', '-</p>', '></div>', 'eof']);
        expect(steps('<p>a</br>b</p>')).toEqual(['<<p>', 'ta', '-</br>', 'tb', '></p>', 'eof']);
        expect(steps('<span><div></span></div>')).toEqual([
            '<<span>',
            '<<div>',
            '-</span>',
            '></div>',
            '>@24',
            'eof',
        ]);
        expect(steps('<b><i>x</b>y</i>')).toEqual([
            '<<b>',
            '<<i>',
            'tx',
            '>@7',
            '></b>',
            'ty',
            '-</i>',
            'eof',
        ]);
        // An element in a cell is out of reach of an end tag outside it.
        const celled = '<div><table><tr><td></div>x</table></div>';
        expect(outerOf(celled, 'div', 0)).toBe(celled);
    });

    test('a list item ends at the next', () => {
        expect(steps('<ul><li>a<li>b</ul>')).toEqual([
            '<<ul>',
            '<<li>',
            'ta',
            '>@9',
            '<<li>',
            'tb',
            '>@14',
            '></ul>',
            'eof',
        ]);
        const nested = '<li>a<ul><li>b</ul><li>c';
        expect(outerOf(nested, 'li', 0)).toBe('<li>a<ul><li>b</ul>');
        expect(outerOf(nested, 'li', 1)).toBe('<li>b');
        expect(outerOf(nested, 'li', 2)).toBe('<li>c');
        expect(steps('<li><div><li>')).toEqual([
            '<<li>',
            '<<div>',
            '>@9',
            '>@9',
            '<<li>',
            '>@13',
            'eof',
        ]);
        // `</li>` looks no further than a list.
        expect(steps('<li><ul></li></ul>')).toEqual([
            '<<li>',
            '<<ul>',
            '-</li>',
            '></ul>',
            '>@18',
            'eof',
        ]);
        const terms = '<dl><dt>a<dd>b<dt>c<dd>d</dl>';
        expect(outerOf(terms, 'dt', 0)).toBe('<dt>a');
        expect(outerOf(terms, 'dd', 0)).toBe('<dd>b');
        expect(outerOf(terms, 'dt', 1)).toBe('<dt>c');
        expect(outerOf(terms, 'dd', 1)).toBe('<dd>d');
        expect(outerOf('<dt><section><dd>', 'dt', 0)).toBe('<dt><section><dd>');
    });

    test('a heading ends at another and at any heading end tag', () => {
        expect(steps('<h1>a<h2>b</h1>')).toEqual([
            '<<h1>',
            'ta',
            '>@5',
            '<<h2>',
            'tb',
            '></h1>',
            'eof',
        ]);
        expect(steps('<h1><span><h2>')).toEqual([
            '<<h1>',
            '<<span>',
            '<<h2>',
            '>@14',
            '>@14',
            '>@14',
            'eof',
        ]);
    });

    test('an option ends at the next option, group or rule', () => {
        expect(steps('<select><optgroup><option>a<option>b<optgroup><option>c</select>')).toEqual([
            '<<select>',
            '<<optgroup>',
            '<<option>',
            'ta',
            '>@27',
            '<<option>',
            'tb',
            '>@36',
            '>@36',
            '<<optgroup>',
            '<<option>',
            'tc',
            '>@55',
            '>@55',
            '></select>',
            'eof',
        ]);
        const ruled = '<select><option>a<hr><option>b</select>';
        expect(outerOf(ruled, 'option', 0)).toBe('<option>a');
        expect(outerOf(ruled, 'hr', 0)).toBe('<hr>');
        const listed = '<datalist><option>a<option>b</datalist>';
        expect(outerOf(listed, 'option', 0)).toBe('<option>a');
        expect(outerOf(listed, 'option', 1)).toBe('<option>b');
        // A select in a select ends the first, and is passed over.
        expect(steps('<select><option>a<select>b')).toEqual([
            '<<select>',
            '<<option>',
            'ta',
            '>@17',
            '>@17',
            '-<select>',
            'tb',
            'eof',
        ]);
        expect(outerOf('<select><option>a<input></select>', 'select', 0)).toBe('<select><option>a');
        expect(outerOf('<table><tr><td><select><table>', 'select', 0)).toBe('<select>');
    });

    test('table parts end where the next part starts', () => {
        expect(steps('<table><tr><td>a<td>b<tr><td>c</table>')).toEqual([
            '<<table>',
            '<<tr>',
            '<<td>',
            'ta',
            '>@16',
            '<<td>',
            'tb',
            '>@21',
            '>@21',
            '<<tr>',
            '<<td>',
            'tc',
            '>@30',
            '>@30',
            '></table>',
            'eof',
        ]);
        const sections = '<table><thead><tr><th>h<tbody><tr><td>d<tfoot><tr><td>f</table>';
        expect(outerOf(sections, 'thead', 0)).toBe('<thead><tr><th>h');
        expect(outerOf(sections, 'tbody', 0)).toBe('<tbody><tr><td>d');
        expect(outerOf(sections, 'tfoot', 0)).toBe('<tfoot><tr><td>f');
        expect(outerOf(sections, 'th', 0)).toBe('<th>h');
        const rows = '<table><tbody><tr><td>a<tr><td>b</tbody></table>';
        expect(outerOf(rows, 'tr', 0)).toBe('<tr><td>a');
        expect(outerOf(rows, 'td', 1)).toBe('<td>b');
        expect(outerOf('<table><tbody><td>a<th>b</table>', 'td', 0)).toBe('<td>a');
        const captioned = '<table><caption>c<colgroup><col><col><tr><td>x</table>';
        expect(outerOf(captioned, 'caption', 0)).toBe('<caption>c');
        expect(outerOf(captioned, 'colgroup', 0)).toBe('<colgroup><col><col>');
        expect(steps('<table><colgroup> x</table>')).toEqual([
            '<<table>',
            '<<colgroup>',
            't ',
            '>@18',
            'tx',
            '></table>',
            'eof',
        ]);
        expect(steps('<table><colgroup></colgroup></table>')).toEqual([
            '<<table>',
            '<<colgroup>',
            '></colgroup>',
            '></table>',
            'eof',
        ]);
        const nested = '<table><tr><td><table><tr><td>i</table>o</table>';
        expect(outerOf(nested, 'td', 0)).toBe('<td><table><tr><td>i</table>o');
        expect(steps('<table><table>')).toEqual(['<<table>', '>@7', '<<table>', '>@14', 'eof']);
        expect(steps('<table><form><tr><td>a</table>')).toEqual([
            '<<table>',
            '<<form>',
            '>@13',
            '<<tr>',
            '<<td>',
            'ta',
            '>@22',
            '>@22',
            '></table>',
            'eof',
        ]);
        const selected = '<table><tr><td><select><option>a<td>b</table>';
        expect(outerOf(selected, 'select', 0)).toBe('<select><option>a');
        expect(outerOf(selected, 'td', 1)).toBe('<td>b');
        expect(outerOf('<table><caption><td>x</table>', 'caption', 0)).toBe('<caption>');
        // A caption or the columns end the row and the section they are written in.
        for (const [part, end] of [
            ['caption', 21],
            ['col', 16],
            ['colgroup', 21],
        ] as const) {
            const row = `<table><tr><${part}>${part === 'caption' ? 'x' : ''}</table>`;
            expect(outerOf(row, 'tr', 0), row).toBe('<tr>');
            expect(steps(row).at(-3), row).toBe(`>@${String(end)}`);
            const section = `<table><tbody><${part}></table>`;
            expect(outerOf(section, 'tbody', 0), section).toBe('<tbody>');
            expect(outerOf(section, part, 0), section).toBe(`<${part}>`);
        }
        // Any other tag in a caption, a row, a section or a table is an element of it.
        for (const within of ['<caption>', '<tr>', '<tbody>', '', '<select>']) {
            const html = `<table>${within}<b>x</b></table>`;
            expect(outerOf(html, 'b', 0), html).toBe('<b>x</b>');
        }
        // Table parts in a template that a table includes are elements.
        const part = '<tr><td>a<td>b</tr>';
        expect(outerOf(part, 'td', 0)).toBe('<td>a');
        expect(outerOf(part, 'tr', 0)).toBe(part);
    });

    test('a table tag out of place is no part of the elements', () => {
        expect(steps('<table><tr><td>a</td></td></tr></tbody></table>')).toEqual([
            '<<table>',
            '<<tr>',
            '<<td>',
            'ta',
            '></td>',
            '-</td>',
            '></tr>',
            '-</tbody>',
            '></table>',
            'eof',
        ]);
        // A table in a row a template holds, with no table open, is passed over.
        expect(steps('<template><tr><table></template>')).toEqual([
            '<<template>',
            '<<tr>',
            '-<table>',
            '>@21',
            '></template>',
            'eof',
        ]);
        expect(steps('<table></caption></table>')).toEqual([
            '<<table>',
            '-</caption>',
            '></table>',
            'eof',
        ]);
        expect(steps('<div><td></div>')).toEqual([
            '<<div>',
            '<<td>',
            '-</div>',
            '>@15',
            '>@15',
            'eof',
        ]);
    });

    test('the head ends where the body begins', () => {
        const html = '<html><head><title>T</title><meta charset=utf-8><body><p>x</body></html>';
        expect(outerOf(html, 'head', 0)).toBe('<head><title>T</title><meta charset=utf-8>');
        expect(steps('<head><title>T</title>\n  Hello')).toEqual([
            '<<head>',
            '<<title>',
            'tT',
            '></title>',
            't\n  ',
            '>@25',
            'tHello',
            'eof',
        ]);
        expect(steps('<head>Hi')).toEqual(['<<head>', '>@6', 'tHi', 'eof']);
        expect(steps('<head><div>')).toEqual(['<<head>', '>@6', '<<div>', '>@11', 'eof']);
        expect(steps('<head><style>a</style><link rel=x></head>')).toEqual([
            '<<head>',
            '<<style>',
            'ta',
            '></style>',
            '<<link rel=x>',
            '>@34',
            '></head>',
            'eof',
        ]);
        expect(steps('<head><template><p>x</template></head>')).toEqual([
            '<<head>',
            '<<template>',
            '<<p>',
            'tx',
            '>@20',
            '></template>',
            '></head>',
            'eof',
        ]);
    });

    test('ruby annotations end at the next', () => {
        const html = '<ruby>a<rb>b<rt>c<rp>(<rt>d</ruby>';
        expect(outerOf(html, 'rb', 0)).toBe('<rb>b');
        expect(outerOf(html, 'rt', 0)).toBe('<rt>c');
        expect(outerOf(html, 'rp', 0)).toBe('<rp>(');
        expect(outerOf(html, 'rt', 1)).toBe('<rt>d');
        const container = '<ruby><rtc><rt>a<rtc>b</ruby>';
        expect(outerOf(container, 'rtc', 0)).toBe('<rtc><rt>a');
        expect(outerOf(container, 'rt', 0)).toBe('<rt>a');
        // Outside a ruby nothing ends them.
        expect(outerOf('<rt>a<rp>b', 'rt', 0)).toBe('<rt>a<rp>b');
    });

    test('a button, a link or a nobr ends at the next of its kind', () => {
        for (const name of ['button', 'a', 'nobr']) {
            expect(outerOf(`<${name}>x<${name}>y`, name, 0), name).toBe(`<${name}>x`);
        }
        expect(steps('<form><form></form>')).toEqual(['<<form>', '-<form>', '></form>', 'eof']);
        expect(steps('<form><table><form></table></form>')).toEqual([
            '<<form>',
            '<<table>',
            '-<form>',
            '></table>',
            '></form>',
            'eof',
        ]);
        const templated = '<form><template><form></form></template></form>';
        expect(outerOf(templated, 'form', 1)).toBe('<form></form>');
    });

    test('a void element ends at its own tag, with a slash or without', () => {
        expect(steps('<p>a<br>b<br/>c<img src=x.png>d</p>')).toEqual([
            '<<p>',
            'ta',
            '<<br>',
            '>@8',
            'tb',
            '<<br/>',
            '>@14',
            'tc',
            '<<img src=x.png>',
            '>@30',
            'td',
            '></p>',
            'eof',
        ]);
        for (const name of [
            'area',
            'base',
            'br',
            'col',
            'embed',
            'hr',
            'img',
            'input',
            'link',
            'meta',
            'source',
            'track',
            'wbr',
            'BR',
            'Img',
        ]) {
            const tag = 5 + name.length + 2;
            expect(steps(`<div><${name}></div>`), name).toEqual([
                '<<div>',
                `<<${name}>`,
                `>@${String(tag)}`,
                '></div>',
                'eof',
            ]);
        }
        // An end tag of a void element closes nothing.
        expect(steps('<div></img></div>')).toEqual(['<<div>', '-</img>', '></div>', 'eof']);
    });

    test('a tag that belongs nowhere is no part of the elements', () => {
        expect(steps('<div></span></div></div>')).toEqual([
            '<<div>',
            '-</span>',
            '></div>',
            '-</div>',
            'eof',
        ]);
        expect(steps('<html><head></head><body><html><head><body></body></html>')).toEqual([
            '<<html>',
            '<<head>',
            '></head>',
            '<<body>',
            '-<html>',
            '-<head>',
            '-<body>',
            '></body>',
            '></html>',
            'eof',
        ]);
        expect(steps('<div></head></div>')).toEqual(['<<div>', '-</head>', '></div>', 'eof']);
        expect(steps('<div><head></div>')).toEqual(['<<div>', '-<head>', '></div>', 'eof']);
        expect(steps('<html><head>')).toEqual(['<<html>', '<<head>', '>@12', '>@12', 'eof']);
        const list = '<ul><li>One<li>Two<br></ul>';
        expect(outerOf(list, 'li', 0)).toBe('<li>One');
        expect(outerOf(list, 'ul', 0)).toBe(list);
    });

    test('names are compared without case and kept as written', () => {
        expect(steps('<DIV Class=x><P>a</p><o:p>b</o:p></Div>')).toEqual([
            '<<DIV Class=x>',
            '<<P>',
            'ta',
            '></p>',
            '<<o:p>',
            'tb',
            '></o:p>',
            '></Div>',
            'eof',
        ]);
    });
});

describe('raw text', () => {
    test('a script is one run of text up to its end tag', () => {
        expect(steps("<script>if (a<b && c>d) { x = '</div>'; }</script><p>")).toEqual([
            '<<script>',
            "tif (a<b && c>d) { x = '</div>'; }",
            '></script>',
            '<<p>',
            '>@53',
            'eof',
        ]);
        expect(steps('<SCRIPT>a</script >')).toEqual(['<<SCRIPT>', 'ta', '></script >', 'eof']);
        expect(steps('<script>a</SCRIPT/>')).toEqual(['<<script>', 'ta', '></SCRIPT/>', 'eof']);
        expect(steps('<script>a</scripty>b</script>')).toEqual([
            '<<script>',
            'ta</scripty>b',
            '></script>',
            'eof',
        ]);
        expect(steps('<script>a</script')).toEqual(['<<script>', 'ta</script', '>@17', 'eof']);
        expect(steps('<script></script>')).toEqual(['<<script>', '></script>', 'eof']);
        expect(steps('<script>abc')).toEqual(['<<script>', 'tabc', '>@11', 'eof']);
    });

    test('a script end tag in a comment after a script tag does not end it', () => {
        for (const [html, held] of [
            ['<script><!--<script>x</script>y--></script>', '<!--<script>x</script>y-->'],
            ['<script><!--x</script>', '<!--x'],
            ['<script><!-- <script> --></script>', '<!-- <script> -->'],
            ['<script><!-->x</script>', '<!-->x'],
            ['<script><!--->x</script>', '<!--->x'],
            [
                '<script><!-- <script> -- > </script> --></script>',
                '<!-- <script> -- > </script> -->',
            ],
            ['<script><!-- <scripts> </script>', '<!-- <scripts> '],
            ['<script><!-- <SCRIPT/> </script> </script>', '<!-- <SCRIPT/> </script> '],
        ] as const) {
            const read = steps(html);
            expect(read[1], html).toBe(`t${held}`);
            expect(read[2]?.startsWith('>'), html).toBe(true);
        }
        expect(steps('<script><!-- <script> </script>')).toEqual([
            '<<script>',
            't<!-- <script> </script>',
            '>@31',
            'eof',
        ]);
    });

    test('raw text is read as it is written', () => {
        for (const name of ['style', 'xmp', 'iframe', 'noembed', 'noframes', 'noscript']) {
            expect(steps(`<${name}>p > a { content: '&amp;' }<b></${name}>`), name).toEqual([
                `<<${name}>`,
                "tp > a { content: '&amp;' }<b>",
                `></${name}>`,
                'eof',
            ]);
        }
        expect(steps('<style>a\r\nb\rc</style>')).toEqual([
            '<<style>',
            'ta\r\nb\rc',
            '></style>',
            'eof',
        ]);
    });

    test('a title or a textarea holds no markup', () => {
        for (const name of ['title', 'textarea', 'TITLE']) {
            expect(steps(`<${name}>A &amp; B <b>x</b></${name}>`), name).toEqual([
                `<<${name}>`,
                'tA &amp; B <b>x</b>',
                `></${name}>`,
                'eof',
            ]);
        }
    });

    test('plaintext runs to the end of the page', () => {
        expect(steps('<plaintext>a</plaintext><p>')).toEqual([
            '<<plaintext>',
            'ta</plaintext><p>',
            '>@27',
            'eof',
        ]);
        expect(steps('<plaintext>')).toEqual(['<<plaintext>', '>@11', 'eof']);
    });
});

describe('SVG and MathML', () => {
    test('an SVG element may close itself and holds CDATA', () => {
        expect(steps('<svg><path d="M0 0"/><circle r=1></circle><![CDATA[a<b]]></svg>')).toEqual([
            '<<svg>',
            '<<path d="M0 0"/>',
            '>@21',
            '<<circle r=1>',
            '></circle>',
            '-<![CDATA[a<b]]>',
            '></svg>',
            'eof',
        ]);
        expect(steps('<SVG/>')).toEqual(['<<SVG/>', '>@6', 'eof']);
        expect(steps('<math/>x')).toEqual(['<<math/>', '>@7', 'tx', 'eof']);
        // In HTML a slash closes nothing, and `<![CDATA[` starts a comment.
        expect(steps('<div/>a</div><p><![CDATA[x]]></p>')).toEqual([
            '<<div/>',
            'ta',
            '></div>',
            '<<p>',
            '-<![CDATA[x]]>',
            '></p>',
            'eof',
        ]);
        expect(steps('<svg><![CDATA[a')).toEqual(['<<svg>', '-<![CDATA[a', '>@15', 'eof']);
    });

    test('an HTML element in SVG ends the SVG', () => {
        expect(steps('<svg><g><p>x</svg>')).toEqual([
            '<<svg>',
            '<<g>',
            '>@8',
            '>@8',
            '<<p>',
            'tx',
            '-</svg>',
            '>@18',
            'eof',
        ]);
        expect(steps('<svg></br></svg>')).toEqual(['<<svg>', '>@5', '-</br>', '-</svg>', 'eof']);
        expect(steps('<svg><g></p>')).toEqual(['<<svg>', '<<g>', '>@8', '>@8', '-</p>', 'eof']);
        // `font` breaks out only when it is styled.
        expect(steps('<svg><font>x</font></svg>')).toEqual([
            '<<svg>',
            '<<font>',
            'tx',
            '></font>',
            '></svg>',
            'eof',
        ]);
        expect(steps('<svg><font color=red>x</font></svg>')).toEqual([
            '<<svg>',
            '>@5',
            '<<font color=red>',
            'tx',
            '></font>',
            '-</svg>',
            'eof',
        ]);
    });

    test('HTML is read where SVG and MathML hold it', () => {
        expect(steps('<svg><foreignObject><p>b</p></FOREIGNOBJECT></svg>')).toEqual([
            '<<svg>',
            '<<foreignObject>',
            '<<p>',
            'tb',
            '></p>',
            '></FOREIGNOBJECT>',
            '></svg>',
            'eof',
        ]);
        // An SVG title is no title of HTML: what it holds is markup.
        expect(steps('<svg><title><b>x</b></title></svg>')).toEqual([
            '<<svg>',
            '<<title>',
            '<<b>',
            'tx',
            '></b>',
            '></title>',
            '></svg>',
            'eof',
        ]);
        expect(steps('<svg><style>&amp;</style></svg>')).toEqual([
            '<<svg>',
            '<<style>',
            't&amp;',
            '></style>',
            '></svg>',
            'eof',
        ]);
        expect(steps('<math><mi><b>x</b><mglyph/></mi></math>')).toEqual([
            '<<math>',
            '<<mi>',
            '<<b>',
            'tx',
            '></b>',
            '<<mglyph/>',
            '>@27',
            '></mi>',
            '></math>',
            'eof',
        ]);
        const annotated =
            '<math><annotation-xml encoding="Text/HTML"><div>x</div></annotation-xml></math>';
        expect(steps(annotated)).toEqual([
            '<<math>',
            '<<annotation-xml encoding="Text/HTML">',
            '<<div>',
            'tx',
            '></div>',
            '></annotation-xml>',
            '></math>',
            'eof',
        ]);
        expect(steps('<math><annotation-xml><div>x</div></annotation-xml></math>')).toEqual([
            '<<math>',
            '<<annotation-xml>',
            '>@22',
            '>@22',
            '<<div>',
            'tx',
            '></div>',
            '-</annotation-xml>',
            '-</math>',
            'eof',
        ]);
        expect(steps('<math><annotation-xml><svg><rect/></svg></annotation-xml></math>')).toEqual([
            '<<math>',
            '<<annotation-xml>',
            '<<svg>',
            '<<rect/>',
            '>@34',
            '></svg>',
            '></annotation-xml>',
            '></math>',
            'eof',
        ]);
    });

    test('an HTML element in SVG within an HTML element ends the SVG there', () => {
        expect(steps('<div><svg><p>x</p></div>')).toEqual([
            '<<div>',
            '<<svg>',
            '>@10',
            '<<p>',
            'tx',
            '></p>',
            '></div>',
            'eof',
        ]);
        const annotated =
            '<math><annotation-xml encoding="application/xhtml+xml"><p>x</p></annotation-xml></math>';
        expect(outerOf(annotated, 'p', 0)).toBe('<p>x</p>');
    });

    test('an end tag in SVG closes the nearest of its name', () => {
        expect(steps('<div><svg><g><a></G></div>')).toEqual([
            '<<div>',
            '<<svg>',
            '<<g>',
            '<<a>',
            '>@16',
            '></G>',
            '>@20',
            '></div>',
            'eof',
        ]);
        expect(steps('<svg><g></x></svg>')).toEqual([
            '<<svg>',
            '<<g>',
            '-</x>',
            '>@12',
            '></svg>',
            'eof',
        ]);
        expect(steps('<div><svg></x></div>')).toEqual([
            '<<div>',
            '<<svg>',
            '-</x>',
            '>@14',
            '></div>',
            'eof',
        ]);
    });
});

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
        expect(() => reader.next()).toThrow(PageStop);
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
        expect(() => events('<p>a<p>b<p>c<p>d', 0)).toThrow(PageStop);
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
            expect(reader.next()).toEqual({ kind: 'text', start: 0, end: 3 });
        }
    });

    test('what a tag gives is given before the page is read on', () => {
        const reader = new HtmlReader(utf8('<p><div><a'), 128);
        const given: string[] = [];
        expect(() => {
            for (;;) {
                given.push(reader.next().kind);
            }
        }).toThrow(PageStop);
        expect(given).toEqual(['start', 'end', 'start']);
    });
});
