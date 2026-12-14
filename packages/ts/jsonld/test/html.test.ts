// The HTML reader held to the cases the `xml` crate's HTML reader is held to, each written as the
// steps it gives: `<` and a start tag, `>` and an end tag or `>@n` for an end implied at byte `n`,
// `t` and a text as written, `-` and a comment, a document type, a CDATA section or a tag that is
// no part of the elements, and `eof`.
import { lossy, utf8 } from '@nightworksio/lunarlight-bytes';
import { describe, expect, test } from 'vitest';

import { unescape } from '../src/html/decode.ts';
import { isLegacy, namedCharacters } from '../src/html/entities.ts';
import { isSpace, rawEnd, token } from '../src/html/lex.ts';
import {
    breaksOut,
    closesP,
    endsInScope,
    folded,
    isBoundary,
    isHeadContent,
    isImplied,
    isSection,
    isSpecial,
    isTablePart,
    isVoid,
    type Raw,
    rawOf,
} from '../src/html/names.ts';
import { quirky } from '../src/html/quirks.ts';
import { type Event, HtmlReader } from '../src/html/tree.ts';
import { PageStop } from '../src/stop.ts';

/** Where an event stands in the page, where it stands anywhere. */
function span(event: Event): readonly [number, number] | undefined {
    switch (event.kind) {
        case 'start':
            return [event.tag.start, event.tag.end];
        case 'end':
        case 'text':
        case 'other':
            return [event.start, event.end];
        case 'eof':
            return undefined;
    }
}

/**
 * Every event of `html`, each starting where the one before it ended, the last ending where the
 * page does, and every element ended.
 */
function events(html: string, depth = 128): Event[] {
    const bytes = utf8(html);
    const reader = new HtmlReader(bytes, depth);
    const found: Event[] = [];
    let at = html.startsWith('\ufeff') ? 3 : 0;
    let open = 0;
    for (;;) {
        const event = reader.next();
        found.push(event);
        const range = span(event);
        // An end implied by what follows stands where that starts, which is where the last event
        // ended.
        if (range !== undefined) {
            expect(range[0], `${html}: ${event.kind} follows on`).toBe(at);
            at = range[1];
        }
        if (event.kind === 'start') {
            open += 1;
        } else if (event.kind === 'end') {
            open -= 1;
        } else if (event.kind === 'eof') {
            expect(at, `${html}: the events reach the end`).toBe(bytes.length);
            expect(open, `${html}: every element ends`).toBe(0);
            return found;
        }
    }
}

/** Each event of `html` as the step it is. */
function steps(html: string): string[] {
    const bytes = utf8(html);
    const said = (start: number, end: number): string => lossy(bytes.subarray(start, end));
    return events(html).map((event) => {
        switch (event.kind) {
            case 'start':
                return `<${said(event.tag.start, event.tag.end)}`;
            case 'end':
                return event.start === event.end
                    ? `>@${String(event.start)}`
                    : `>${said(event.start, event.end)}`;
            case 'text':
                return `t${said(event.start, event.end)}`;
            case 'other':
                return `-${said(event.start, event.end)}`;
            case 'eof':
                return 'eof';
        }
    });
}

/** The elements of `html` in the order they start, each as its name and its bytes. */
function outers(html: string): (readonly [string, string])[] {
    const bytes = utf8(html);
    const found: [string, string][] = [];
    const open: { readonly name: string; readonly start: number; readonly index: number }[] = [];
    for (const event of events(html)) {
        if (event.kind === 'start') {
            open.push({ name: event.tag.name, start: event.tag.start, index: found.length });
            found.push([event.tag.name, '']);
        } else if (event.kind === 'end') {
            const element = open.pop();
            if (element !== undefined) {
                found[element.index] = [
                    element.name,
                    lossy(bytes.subarray(element.start, event.end)),
                ];
            }
        }
    }
    return found;
}

/** The bytes the element named `name`, the `nth` of that name, stands in. */
function outerOf(html: string, name: string, nth: number): string | undefined {
    return outers(html).filter(([found]) => found.toLowerCase() === name.toLowerCase())[nth]?.[1];
}

/** Where reading `html` within `depth` stops, and why. */
function refused(html: string, depth = 128): readonly [string, number] {
    try {
        events(html, depth);
    } catch (error) {
        if (error instanceof PageStop) {
            return [error.kind, error.at];
        }
        throw error;
    }
    throw new Error(`${html} is read`);
}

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
        expect(outerOf('<select><option>a<input></select>', 'select', 0)).toBe(
            '<select><option>a',
        );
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

    test('reading on after the end gives the end', () => {
        const reader = new HtmlReader(utf8('<p>'), 128);
        expect(reader.next().kind).toBe('start');
        expect(reader.next()).toEqual({ kind: 'end', start: 3, end: 3 });
        expect(reader.next()).toEqual({ kind: 'eof' });
        expect(reader.next()).toEqual({ kind: 'eof' });
    });
});

describe('tokens', () => {
    /** The token at `at` of `html`, as what it is and where it ends. */
    function kind(html: string, at: number, cdata: boolean): string {
        const read = token(utf8(html), at, cdata);
        switch (read.kind) {
            case 'text':
                return `text ${String(read.start)}..${String(read.end)}`;
            case 'start':
            case 'end': {
                const { name, start, end, slash } = read.tag;
                return `${read.kind} ${name} ${String(start)}..${String(end)} ${String(slash)}`;
            }
            case 'doctype':
                return `doctype ..${String(read.end)} ${read.inner}`;
            case 'comment':
            case 'cdata':
            case 'stray':
                return `${read.kind} ..${String(read.end)}`;
            case 'eof':
                return 'eof';
        }
    }

    test('each token says where it ends', () => {
        for (const [html, at, said] of [
            ['a<b>', 0, 'text 0..1'],
            ['a<b>', 1, 'start b 1..4 false'],
            ['a<b>', 4, 'eof'],
            ['a < b <', 0, 'text 0..7'],
            ['<br/>', 0, 'start br 0..5 true'],
            ['<br / >', 0, 'start br 0..7 false'],
            ['</p >', 0, 'end p 0..5 false'],
            ["</p a='>'>", 0, 'end p 0..10 false'],
            ['</>x', 0, 'stray ..3'],
            ['<!--a-->', 0, 'comment ..8'],
            ['<!-->', 0, 'comment ..5'],
            ['<!--->', 0, 'comment ..6'],
            ['<!--a--', 0, 'comment ..7'],
            ['<?a>b', 0, 'comment ..4'],
            ['</ a>b', 0, 'comment ..5'],
            ['<!a', 0, 'comment ..3'],
            ['<!DocType  html >', 0, 'doctype ..17 html '],
            ['<!doctype', 0, 'doctype ..9 '],
            ['<![CDATA[a]]>', 0, 'cdata ..13'],
            ['<![CDATA[a', 0, 'cdata ..10'],
            ['<![CDATA[a]]>', 1, 'text 1..13'],
        ] as const) {
            const cdata = html.includes('CDATA') && at === 0;
            expect(kind(html, at, cdata), html).toBe(said);
        }
        expect(kind('<![CDATA[a]]>', 0, false)).toBe('comment ..13');
    });

    test('a tag the page ends in is refused at its start', () => {
        for (const html of ['<a', '<a ', '<a b', '<a b=', '<a b="', '<a b=c', '<a/', 'x<a']) {
            const at = html.indexOf('<');
            expect(() => token(utf8(html), at, false), html).toThrow(PageStop);
            try {
                token(utf8(html), at, false);
            } catch (error) {
                expect([(error as PageStop).kind, (error as PageStop).at], html).toEqual([
                    'syntax',
                    at,
                ]);
            }
        }
    });

    test('an attribute is read as a browser reads it', () => {
        const read = token(utf8('<a b c=d e = \'f\' =g h="i"j k="&amp;&copy=1">'), 0, false);
        expect(read.kind === 'start' ? read.tag.attributes : []).toEqual([
            { name: 'b', value: '' },
            { name: 'c', value: 'd' },
            { name: 'e', value: 'f' },
            { name: '=g', value: '' },
            { name: 'h', value: 'i' },
            { name: 'j', value: '' },
            { name: 'k', value: '&&copy=1' },
        ]);
        const unquoted = token(utf8('<input value={{ $v }}>'), 0, false);
        expect(
            unquoted.kind === 'start' ? unquoted.tag.attributes.map(({ name }) => name) : [],
        ).toEqual(['value', '$v', '}}']);
    });

    test('raw text ends at the end tag of its element', () => {
        const end = (html: string, raw: Raw, name: string): number =>
            rawEnd(utf8(html), 0, raw, name);
        expect(end('a</sty></style x>', 'text', 'style')).toBe(7);
        expect(end('a</STYLE>', 'escapable', 'style')).toBe(1);
        expect(end('a</style', 'text', 'style')).toBe(8);
        expect(end('a</stylex>', 'text', 'style')).toBe(10);
        expect(end('a</style>', 'plain', 'plaintext')).toBe(9);
        expect(end('<!--</script>', 'script', 'script')).toBe(4);
        expect(end('<!--<script></script>-->x</script>', 'script', 'script')).toBe(25);
        expect(end('x<!--', 'script', 'script')).toBe(5);
        expect(isSpace(0x0c) && !isSpace(0x78)).toBe(true);
    });
});

describe('document types', () => {
    test('a document type of HTML is not quirky', () => {
        for (const inner of [
            'html',
            'HTML',
            'html SYSTEM "about:legacy-compat"',
            'html PUBLIC "-//W3C//DTD XHTML 1.0 Transitional//EN" ' +
                '"http://www.w3.org/TR/xhtml1/DTD/xhtml1-transitional.dtd"',
            'html PUBLIC "-//W3C//DTD XHTML 1.0 Strict//EN" "x.dtd"',
            'html PUBLIC "-//W3C//DTD HTML 4.01 Transitional//EN" ' +
                '"http://www.w3.org/TR/html4/loose.dtd"',
            'html PUBLIC "-//W3C//DTD HTML 4.01//EN"',
            "html PUBLIC '-//W3C//DTD HTML 4.01//EN' 'x' trailing",
            'html PUBLIC"x""y"',
            "html\tsystem\n'b'",
        ]) {
            expect(quirky(inner), inner).toBe(false);
        }
    });

    test('an old or odd document type is quirky', () => {
        for (const inner of [
            '',
            'svg',
            'html PUBLIC "-//W3C//DTD HTML 4.01 Transitional//EN"',
            'html PUBLIC "-//W3C//DTD HTML 4.01 Frameset//EN"',
            'html PUBLIC "-//W3C//DTD HTML 3.2 Final//EN"',
            'html PUBLIC "-//IETF//DTD HTML//EN" "x"',
            'html PUBLIC "HTML"',
            'html PUBLIC "-/W3C/DTD HTML 4.0 Transitional/EN"',
            'html SYSTEM "http://www.ibm.com/data/dtd/v11/ibmxhtml1-transitional.dtd"',
            'html PUBLIC',
            'html PUBLIC x',
            'html PUBLIC "x',
            'html PUBLIC "x" y',
            'html SYSTEM',
            'html SYSTEM x',
            'html other',
            'html éxtras',
        ]) {
            expect(quirky(inner), inner).toBe(true);
        }
    });
});

describe('names', () => {
    test('a name is folded to lower case, and one too long to be treated apart is empty', () => {
        expect(folded('TaBlE', 5)).toBe('table');
        expect(folded('annotation-XML', 14)).toBe('annotation-xml');
        expect(folded('éT', 3)).toBe('ét');
        expect(folded('abcdefghijklmnop', 16)).toBe('abcdefghijklmnop');
        expect(folded('abcdefghijklmnopq', 17)).toBe('');
        expect(isSpecial(folded('my-long-custom-element', 22), 'html')).toBe(false);
    });

    test('the sets hold what WHATWG lists', () => {
        expect(isVoid('br') && isVoid('image') && !isVoid('p')).toBe(true);
        expect(['noscript', 'title', 'script', 'plaintext', 'div'].map(rawOf)).toEqual([
            'text',
            'escapable',
            'script',
            'plain',
            undefined,
        ]);
        expect(isSpecial('div', 'html') && !isSpecial('span', 'html')).toBe(true);
        expect(isSpecial('mi', 'math') && !isSpecial('mi', 'svg')).toBe(true);
        expect(isSpecial('foreignobject', 'svg')).toBe(true);
        expect(isBoundary('annotation-xml', 'math') && !isBoundary('div', 'html')).toBe(true);
        expect(closesP('h3') && closesP('ul') && !closesP('table')).toBe(true);
        expect(endsInScope('div') && endsInScope('select')).toBe(true);
        expect(endsInScope('p') || endsInScope('h1') || endsInScope('b')).toBe(false);
        expect(isImplied('rtc') && !isImplied('td')).toBe(true);
        expect(isHeadContent('meta') && !isHeadContent('div')).toBe(true);
        expect(isTablePart('col') && !isTablePart('table')).toBe(true);
        expect(isSection('thead') && !isSection('tr')).toBe(true);
        expect(breaksOut('h6', false) && breaksOut('var', false)).toBe(true);
        expect(breaksOut('font', true) && !breaksOut('font', false)).toBe(true);
        expect(breaksOut('g', true)).toBe(false);
    });
});

describe('references', () => {
    test('a name HTML gives a character is told from one it does not', () => {
        for (const name of ['amp', 'AMP', 'copy', 'nbsp', 'lt', 'notin']) {
            expect(namedCharacters(name), name).toBeDefined();
        }
        expect(namedCharacters('CounterClockwiseContourIntegral')).toBe('\u2233');
        for (const name of ['', 'Amp', 'mystery', 'amp;', '&amp', 'copyx', '#38', 'x26']) {
            expect(namedCharacters(name), name).toBeUndefined();
        }
        expect(isLegacy('amp') && isLegacy('copy') && !isLegacy('hellip')).toBe(true);
    });

    test('a reference is read with its semicolon, or as one of the few without', () => {
        // Each text, whether in a value, and how much of it the reference is and what it says;
        // nothing where the `&` is only itself.
        const cases: readonly (readonly [string, boolean, number | undefined, string])[] = [
            ['&amp;', false, 5, '&'],
            ['&amp', false, 4, '&'],
            ['&nbsp;x', false, 6, '\u00a0'],
            ['&hellip;', false, 8, '\u2026'],
            ['&hellip', false, undefined, ''],
            ['&notit;', false, 4, '\u00ac'],
            ['&notin;', false, 7, '\u2209'],
            ['&AMP;', false, 5, '&'],
            ['&Amp;', false, undefined, ''],
            ['&CounterClockwiseContourIntegral;', false, 33, '\u2233'],
            ['&CounterClockwiseContourIntegralX;', false, undefined, ''],
            [`&amp${'x'.repeat(40)};`, false, 4, '&'],
            [`&amp${'x'.repeat(40)};`, true, undefined, ''],
            ['&bne;', false, 5, '=\u20e5'],
            ['&copy=2', true, undefined, ''],
            ['&copyx', true, undefined, ''],
            ['&copy9', true, undefined, ''],
            ['&copy 2', true, 5, '\u00a9'],
            ['&copy', true, 5, '\u00a9'],
            ['&copy;=2', true, 6, '\u00a9'],
            ['&copy=2', false, 5, '\u00a9'],
            ['&#65;', false, 5, 'A'],
            ['&#65', false, 4, 'A'],
            ['&#x41;', false, 6, 'A'],
            ['&#X41', false, 5, 'A'],
            ['&#xfF;', false, 6, '\u00ff'],
            ['&#0;', false, 4, '\ufffd'],
            ['&#xD800;', false, 8, '\ufffd'],
            ['&#x10FFFF;', false, 10, '\u{10FFFF}'],
            ['&#x110000;', false, 10, '\ufffd'],
            ['&#99999999999999999999;', false, 23, '\ufffd'],
            ['&#128;', false, 6, '\u20ac'],
            ['&#x9F;', false, 6, '\u0178'],
            ['&#x81;', false, 6, '\u0081'],
            ['&#13;', false, 5, '\r'],
            ['&#1a', false, 3, '\u0001'],
        ];
        for (const [text, attribute, length, said] of cases) {
            const read = length === undefined ? text : said + text.slice(length);
            expect(unescape(text, attribute), text).toBe(read);
        }
        for (const text of ['&', '&;', '& x', '&foo;', '&#', '&#;', '&#x', '&#x;', '&#xg', '&é;']) {
            expect(unescape(text), text).toBe(text);
        }
    });

    test('a number from 128 to 159 is the character Windows-1252 gives it', () => {
        const windows =
            '€\u0081‚ƒ„…†‡ˆ‰Š‹Œ\u008DŽ\u008F\u0090‘’“”•–—˜™š›œ\u009DžŸ';
        [...windows].forEach((char, index) => {
            expect(unescape(`&#${String(0x80 + index)};`), String(0x80 + index)).toBe(char);
        });
        expect(unescape('&#127;&#160;')).toBe('\u007f\u00a0');
    });

    test('a text says what HTML reads between tags', () => {
        for (const [raw, said] of [
            ['Tom &amp; Jerry', 'Tom & Jerry'],
            ['&quot;a&quot;', '"a"'],
            ['&lt;b&gt;', '<b>'],
            ['&amp &copy2026', '& \u00a92026'],
            ['&#38;&#x26;&#X26;', '&&&'],
            ['&#150;', '\u2013'],
            ['&mystery; & &#; &#x;', '&mystery; & &#; &#x;'],
            ['a\r\nb\rc\nd', 'a\nb\nc\nd'],
            ['a&#13;b', 'a\rb'],
            ['', ''],
            [
                '&nbsp;&copy;&amp;&lt; &notit; &notin; &copy 2024 &foo; & &#169;&#xA9;&#Xa9 ' +
                    '&#x; &#; &#0; &#128; &#129; &#xD800; &#1114112; &#99999999999; ' +
                    '&NotEqualTilde;',
                '\u00a0\u00a9&< \u00acit; \u2209 \u00a9 2024 &foo; & \u00a9\u00a9\u00a9 &#x; &#; ' +
                    '\ufffd \u20ac \u0081 \ufffd \ufffd \ufffd \u2242\u0338',
            ],
        ] as const) {
            expect(unescape(raw), raw).toBe(said);
        }
    });
});
