// The parts the HTML reader is built of, each held to what WHATWG writes: the tokens a page is cut
// into, the document types that put a page in quirks mode, the sets of element names the tree
// builder reads, and the character references a text holds.
import { createHash } from 'node:crypto';

import { utf8 } from '@nightworksio/lunarlight-shared';
import { describe, expect, test } from 'vitest';

import { firstSaid, unescape } from '../src/decode.ts';
import { isReferenceName, legacyAt, namedCharacters, names } from '../src/entities.ts';
import { XmlError } from '../src/error.ts';
import { isSpace, rawEnd, token } from '../src/lex.ts';
import {
    breaksOut,
    closesP,
    endsInScope,
    folded,
    isBoundary,
    isHeadContent,
    isHeading,
    isImplied,
    isMathText,
    isSpecial,
    isTablePart,
    isVoid,
    type Raw,
    rawOf,
} from '../src/names.ts';
import { quirky } from '../src/quirks.ts';

describe('tokens', () => {
    /** The bytes a part holds, from the first to past the last. */
    const held = ([start, end]: readonly [number, number]): string =>
        `${String(start)}..${String(end)}`;

    /** The token at `at` of `html`, as what it is, where it ends and what it holds. */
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
                return `doctype ..${String(read.end)} ${held(read.holds)} ${read.inner}`;
            case 'comment':
            case 'cdata':
                return `${read.kind} ..${String(read.end)} ${held(read.holds)}`;
            case 'stray':
                return `stray ..${String(read.end)}`;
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
            ['<!--a-->', 0, 'comment ..8 4..5'],
            ['<!--a>b-->', 0, 'comment ..10 4..7'],
            ['<!-->', 0, 'comment ..5 4..4'],
            ['<!--->', 0, 'comment ..6 4..4'],
            ['<!--a--', 0, 'comment ..7 4..5'],
            ['<!--a--!', 0, 'comment ..8 4..5'],
            ['<!--a-', 0, 'comment ..6 4..5'],
            ['<!--a', 0, 'comment ..5 4..5'],
            ['<!--', 0, 'comment ..4 4..4'],
            ['<!---', 0, 'comment ..5 4..4'],
            ['<?a>b', 0, 'comment ..4 1..3'],
            ['</ a>b', 0, 'comment ..5 2..4'],
            ['<!a', 0, 'comment ..3 2..3'],
            ['<!DocType  html >', 0, 'doctype ..17 11..16 html '],
            ['<!doctype', 0, 'doctype ..9 9..9 '],
            ['<![CDATA[a]]>', 0, 'cdata ..13 9..10'],
            ['<![CDATA[a', 0, 'cdata ..10 9..10'],
            ['<![CDATA[a]]>', 1, 'text 1..13'],
            ['<![CDATA[]]>', 0, 'cdata ..12 9..9'],
            ['<![CDATA[a]b]]]>c', 0, 'cdata ..16 9..13'],
            ['<!-- a > b -->c', 0, 'comment ..14 4..11'],
            ['<!-- a --!> b -->', 0, 'comment ..11 4..7'],
            ['<!-- a - b -- c -->d', 0, 'comment ..19 4..16'],
            ['<!-->x-->', 0, 'comment ..5 4..4'],
            ['<!--->x-->', 0, 'comment ..6 4..4'],
            ['ab<!--x-->yz', 2, 'comment ..10 6..7'],
            ['<!-xy>a-->', 0, 'comment ..6 2..5'],
            ['<!x-y>-->', 0, 'comment ..6 2..5'],
            ['a></1>', 2, 'comment ..6 4..5'],
            ['<A>', 0, 'start A 0..3 false'],
            ['<Z>', 0, 'start Z 0..3 false'],
            ['<z>', 0, 'start z 0..3 false'],
            ['</Z>', 0, 'end Z 0..4 false'],
            ['<@>', 0, 'text 0..3'],
            ['<[>', 0, 'text 0..3'],
            ['<`>', 0, 'text 0..3'],
            ['<{>', 0, 'text 0..3'],
            ['<a\tb\rc\fd\ne>', 0, 'start a 0..11 false'],
        ] as const) {
            const cdata = html.includes('CDATA') && at === 0;
            expect(kind(html, at, cdata), html).toBe(said);
        }
        expect(kind('<![CDATA[a]]>', 0, false)).toBe('comment ..13 2..12');
        expect(kind('<!x>y]]>', 0, true)).toBe('comment ..4 2..3');
        // A section's end is looked for past its own start, never before it.
        expect(kind('xxxxx]]>x<![CDATA[c]]>', 9, true)).toBe('cdata ..22 18..19');
        expect([0x09, 0x0a, 0x0c, 0x0d, 0x20].every(isSpace)).toBe(true);
        expect([0x0b, 0x00, 0xa0, undefined].some(isSpace)).toBe(false);
    });

    test('a tag the page ends in is refused at its start', () => {
        for (const html of [
            '<a',
            '<a ',
            '<a b',
            '<a b=',
            '<a b="',
            "<a b='c",
            '<a b=c',
            '<a b = ',
            '<a/',
            '<a /',
            'x<a',
        ]) {
            const at = html.indexOf('<');
            expect(() => token(utf8(html), at, false), html).toThrow(XmlError);
            try {
                token(utf8(html), at, false);
            } catch (error) {
                expect([(error as XmlError).kind, (error as XmlError).at], html).toEqual([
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
        expect(end('<!--></script>', 'script', 'script')).toBe(5);
        expect(end('a/style>b</style>', 'text', 'style')).toBe(9);
        expect(end('a</TEXTAREA>', 'escapable', 'textarea')).toBe(1);
        expect(end('a<xscript>b</script>', 'script', 'script')).toBe(11);
        expect(end('a<script>b</script>c</script>', 'script', 'script')).toBe(10);
        expect(end('<!--<script>->a</script>b</script>', 'script', 'script')).toBe(25);
        expect(end('<!--<script></title>-->x</title>', 'escapable', 'title')).toBe(12);
        expect(end('<!--<script></style>-->x</style>', 'text', 'style')).toBe(12);
        expect(end('<!--<script></script>--></script>', 'script', 'script')).toBe(24);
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
            'html\f',
            'html\r',
            'html PUBLIC ""',
            'html \t\n\f\r PUBLIC  \t\n\f\r"-//W3C//DTD HTML 4.01//EN"',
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
            'html OTHERS "x"',
            'html PUBLIC "-//W3O//DTD W3 HTML Strict 3.0//EN//"',
            'html PUBLIC"-//W3C//DTD HTML 4.0 Transitional//EN"',
            'html\fPUBLIC\f"-//W3C//DTD HTML 4.0 Transitional//EN"',
            'html\rPUBLIC\r"-//W3C//DTD HTML 4.0 Transitional//EN"',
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
        expect(breaksOut('h6', false) && breaksOut('var', false)).toBe(true);
        expect(breaksOut('font', true) && !breaksOut('font', false)).toBe(true);
        expect(breaksOut('g', true)).toBe(false);
    });
});

describe('every set', () => {
    /** Each name of `names`, a space between each. */
    const list = (names: string): readonly string[] => names.split(' ');
    const HEADINGS = list('h1 h2 h3 h4 h5 h6');
    const VOID = list(
        'area base basefont bgsound br col embed frame hr image img input keygen link meta param ' +
            'source track wbr',
    );
    const SPECIAL = list(
        'address applet area article aside base basefont bgsound blockquote body br button ' +
            'caption center col colgroup dd details dir div dl dt embed fieldset figcaption ' +
            'figure footer form frame frameset h1 h2 h3 h4 h5 h6 head header hgroup hr html ' +
            'iframe img input keygen li link listing main marquee menu meta nav noembed noframes ' +
            'noscript object ol p param plaintext pre script search section select source style ' +
            'summary table tbody td template textarea tfoot th thead title tr track ul wbr xmp',
    );
    const HTML_BOUNDARY = list('applet caption html table td th marquee object template');
    const MATH_TEXT = list('mi mo mn ms mtext');
    const MATH_BOUNDARY = [...MATH_TEXT, 'annotation-xml'];
    const SVG_BOUNDARY = list('foreignobject desc title');
    const CLOSES_P = [
        ...HEADINGS,
        ...list(
            'address article aside blockquote center details dialog dir div dl fieldset ' +
                'figcaption figure footer header hgroup listing main menu nav ol p pre search ' +
                'section summary ul',
        ),
    ];
    const IN_SCOPE = [
        ...list('applet body button dd dialog dt form html marquee object select'),
        ...CLOSES_P.filter((name) => !HEADINGS.includes(name) && name !== 'p'),
    ];
    const IMPLIED = list('dd dt li optgroup option p rb rp rt rtc');
    const HEAD_CONTENT = list(
        'base basefont bgsound link meta noframes noscript script style template title html head',
    );
    const TABLE_PART = list('caption col colgroup tbody td tfoot th thead tr');
    const BREAKS_OUT = [
        ...HEADINGS,
        ...list(
            'b big blockquote body br center code dd div dl dt em embed head hr i img li listing ' +
                'menu meta nobr ol p pre ruby s small span strong strike sub sup table tt u ul var',
        ),
    ];
    /** Every name above, and some no set holds. */
    const ALL = [
        ...new Set([
            ...SPECIAL,
            ...VOID,
            ...MATH_BOUNDARY,
            ...SVG_BOUNDARY,
            ...CLOSES_P,
            ...IN_SCOPE,
            ...IMPLIED,
            ...HEAD_CONTENT,
            ...BREAKS_OUT,
            ...list('font g svg math mglyph malignmark span x'),
            '',
        ]),
    ];

    test.each([
        ['isVoid', isVoid, VOID],
        ['isSpecial in HTML', (name: string) => isSpecial(name, 'html'), SPECIAL],
        ['isSpecial in MathML', (name: string) => isSpecial(name, 'math'), MATH_BOUNDARY],
        ['isSpecial in SVG', (name: string) => isSpecial(name, 'svg'), SVG_BOUNDARY],
        ['isBoundary in HTML', (name: string) => isBoundary(name, 'html'), HTML_BOUNDARY],
        ['isBoundary in MathML', (name: string) => isBoundary(name, 'math'), MATH_BOUNDARY],
        ['isBoundary in SVG', (name: string) => isBoundary(name, 'svg'), SVG_BOUNDARY],
        ['isMathText', isMathText, MATH_TEXT],
        ['closesP', closesP, CLOSES_P],
        ['endsInScope', endsInScope, IN_SCOPE],
        ['isHeading', isHeading, HEADINGS],
        ['isImplied', isImplied, IMPLIED],
        ['isHeadContent', isHeadContent, HEAD_CONTENT],
        ['isTablePart', isTablePart, TABLE_PART],
        ['breaksOut', (name: string) => breaksOut(name, false), BREAKS_OUT],
        [
            'breaksOut where a font is styled',
            (name: string) => breaksOut(name, true),
            [...BREAKS_OUT, 'font'],
        ],
    ] as const)('%s holds what WHATWG lists and nothing else', (_, holds, names) => {
        expect(ALL.filter((name) => holds(name))).toEqual(
            ALL.filter((name) => (names as readonly string[]).includes(name)),
        );
    });

    test('each raw text is read as WHATWG says', () => {
        const raw = (names: string, kind: Raw) => list(names).map((name) => [name, kind] as const);
        const kinds = new Map<string, Raw>([
            ...raw('style xmp iframe noembed noframes noscript', 'text'),
            ...raw('title textarea', 'escapable'),
            ...raw('script', 'script'),
            ...raw('plaintext', 'plain'),
        ]);
        expect(ALL.map(rawOf)).toEqual(ALL.map((name) => kinds.get(name)));
    });
});

describe('references', () => {
    test('a name HTML gives a character is told from one it does not', () => {
        for (const name of ['amp', 'AMP', 'copy', 'nbsp', 'lt', 'notin']) {
            expect(namedCharacters(name), name).toBeDefined();
            expect(isReferenceName(name), name).toBe(true);
        }
        expect(namedCharacters('CounterClockwiseContourIntegral')).toBe('\u2233');
        for (const name of ['', 'Amp', 'mystery', 'amp;', '&amp', 'copyx', '#38', 'x26']) {
            expect(namedCharacters(name), name).toBeUndefined();
            expect(isReferenceName(name), name).toBe(false);
        }
        expect([legacyAt('amp'), legacyAt('copy;'), legacyAt('notin'), legacyAt('hellip')]).toEqual(
            [['amp', '&'], ['copy', '\u00a9'], ['not', '\u00ac'], undefined],
        );
    });

    test('every name is the one WHATWG lists, standing for what it lists', () => {
        // The digests of WHATWG's list, each name and what it stands for on a line of its own, and
        // of the names that may be written without their `;`, one to a line, each in the order of
        // the names' bytes.
        const digest = (lines: string[]): string =>
            createHash('sha256').update(lines.join('\n')).digest('hex');
        const all = [...names()];
        expect(all).toHaveLength(2125);
        expect(digest(all.map(([name, said]) => `${name}~${said}`))).toBe(
            'ef5fd03cbeac0a2dcef89035ed5d2820782439f8007583e21adda73bffb8d25e',
        );
        const legacy = all.flatMap(([name]) => (legacyAt(name)?.[0] === name ? [name] : []));
        expect(legacy).toHaveLength(106);
        expect(digest(legacy)).toBe(
            'a0ff6f42f9edb1f2879a377ce8a0e51f4cb15b100bde9f63a385749aa976f196',
        );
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
            ['&frac13;', false, 8, '\u2153'],
            ['&Alpha;', false, 7, '\u0391'],
            ['&zz amp;', false, undefined, ''],
            ['&copyX', true, undefined, ''],
            ['&#xD7FF;', false, 8, '\ud7ff'],
            ['&#xDFFF;', false, 8, '\ufffd'],
            ['&#xE000;', false, 8, '\ue000'],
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
        const windows = '€\u0081‚ƒ„…†‡ˆ‰Š‹Œ\u008DŽ\u008F\u0090‘’“”•–—˜™š›œ\u009DžŸ';
        Array.from(windows).forEach((char, index) => {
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

    test('the first character a text says that is not space is where its reference is', () => {
        for (const [raw, at] of [
            ['x', 0],
            ['  &x', 2],
            ['&nbsp;', 0],
            ['\t&NewLine;x', 10],
            ['&#32x', 4],
            ['&#x20;&Tab;\f\r\n&#13;&amp;', 19],
            ['\u00a0', 0],
        ] as const) {
            expect(firstSaid(raw), raw).toBe(at);
        }
        for (const raw of ['', ' ', ' &#32;&Tab;\r\n&#9;&#12;&#10;']) {
            expect(firstSaid(raw), raw).toBeUndefined();
        }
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
});
